//! Liaison minimale avec l'API C de Vosk (vosk_api.h, version 0.3.45).

use anyhow::{bail, Result};
use std::ffi::{c_char, c_float, c_int, CStr, CString};
use std::path::Path;

#[repr(C)]
struct VoskModel {
    _private: [u8; 0],
}
#[repr(C)]
struct VoskRecognizer {
    _private: [u8; 0],
}

#[link(name = "vosk")]
extern "C" {
    fn vosk_set_log_level(log_level: c_int);
    fn vosk_model_new(model_path: *const c_char) -> *mut VoskModel;
    fn vosk_model_free(model: *mut VoskModel);
    fn vosk_model_find_word(model: *mut VoskModel, word: *const c_char) -> c_int;
    fn vosk_recognizer_new_grm(
        model: *mut VoskModel,
        sample_rate: c_float,
        grammar: *const c_char,
    ) -> *mut VoskRecognizer;
    fn vosk_recognizer_set_words(recognizer: *mut VoskRecognizer, words: c_int);
    fn vosk_recognizer_accept_waveform(
        recognizer: *mut VoskRecognizer,
        data: *const c_char,
        length: c_int,
    ) -> c_int;
    fn vosk_recognizer_result(recognizer: *mut VoskRecognizer) -> *const c_char;
    fn vosk_recognizer_final_result(recognizer: *mut VoskRecognizer) -> *const c_char;
    fn vosk_recognizer_free(recognizer: *mut VoskRecognizer);
}

/// 0 : informations Kaldi ; négatif : silencieux.
pub fn set_log_level(level: i32) {
    unsafe { vosk_set_log_level(level) }
}

pub struct Model(*mut VoskModel);

impl Model {
    pub fn new(path: &Path) -> Result<Self> {
        let c = CString::new(path.to_string_lossy().as_bytes())?;
        let ptr = unsafe { vosk_model_new(c.as_ptr()) };
        if ptr.is_null() {
            bail!("modèle Vosk introuvable ou illisible : {}", path.display());
        }
        Ok(Self(ptr))
    }

    /// Vrai si le mot figure dans le lexique du modèle (le symbole 0 est <eps>).
    pub fn knows(&self, word: &str) -> bool {
        match CString::new(word) {
            Ok(c) => (unsafe { vosk_model_find_word(self.0, c.as_ptr()) }) > 0,
            Err(_) => false,
        }
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        // Vosk compte les références : le modèle survit tant qu'un recognizer l'utilise.
        unsafe { vosk_model_free(self.0) }
    }
}

pub struct Recognizer(*mut VoskRecognizer);

impl Recognizer {
    /// `grammar` : tableau JSON de phrases, par exemple `["au secours", "[unk]"]`.
    pub fn with_grammar(model: &Model, sample_rate: f32, grammar: &str) -> Result<Self> {
        let c = CString::new(grammar)?;
        let ptr = unsafe { vosk_recognizer_new_grm(model.0, sample_rate, c.as_ptr()) };
        if ptr.is_null() {
            bail!("création du recognizer à grammaire impossible");
        }
        unsafe { vosk_recognizer_set_words(ptr, 1) };
        Ok(Self(ptr))
    }

    /// PCM 16 bits mono little-endian. Vrai quand un énoncé est terminé.
    pub fn accept(&mut self, pcm: &[u8]) -> Result<bool> {
        let len = c_int::try_from(pcm.len())?;
        match unsafe { vosk_recognizer_accept_waveform(self.0, pcm.as_ptr().cast(), len) } {
            -1 => bail!("erreur de décodage Vosk"),
            r => Ok(r == 1),
        }
    }

    pub fn result(&mut self) -> String {
        Self::copy(unsafe { vosk_recognizer_result(self.0) })
    }

    pub fn final_result(&mut self) -> String {
        Self::copy(unsafe { vosk_recognizer_final_result(self.0) })
    }

    // La chaîne appartient au recognizer et n'est valable que jusqu'au prochain appel.
    fn copy(ptr: *const c_char) -> String {
        if ptr.is_null() {
            return String::new();
        }
        unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
    }
}

impl Drop for Recognizer {
    fn drop(&mut self) {
        unsafe { vosk_recognizer_free(self.0) }
    }
}
