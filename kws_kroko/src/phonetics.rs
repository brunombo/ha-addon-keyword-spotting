//! Phonétisation française avec libespeak-ng (speak_lib.h, version 1.51).

use anyhow::{bail, Result};
use std::ffi::{c_char, c_int, c_void, CStr, CString};

const AUDIO_OUTPUT_RETRIEVAL: c_int = 1;
const CHARS_UTF8: c_int = 1;
const PHONEMES_IPA: c_int = 0x02;

#[link(name = "espeak-ng")]
extern "C" {
    fn espeak_Initialize(output: c_int, buflength: c_int, path: *const c_char, options: c_int) -> c_int;
    fn espeak_SetVoiceByName(name: *const c_char) -> c_int;
    fn espeak_TextToPhonemes(textptr: *mut *const c_void, textmode: c_int, phonememode: c_int) -> *const c_char;
}

/// espeak-ng garde un état global : une seule instance, dans un seul fil.
pub struct Phonetizer {
    _not_send: std::marker::PhantomData<*const ()>,
}

impl Phonetizer {
    pub fn new() -> Result<Self> {
        if unsafe { espeak_Initialize(AUDIO_OUTPUT_RETRIEVAL, 0, std::ptr::null(), 0) } < 0 {
            bail!("initialisation d'espeak-ng impossible (données absentes ?)");
        }
        if unsafe { espeak_SetVoiceByName(c"fr".as_ptr()) } != 0 {
            bail!("voix française d'espeak-ng introuvable");
        }
        Ok(Self { _not_send: std::marker::PhantomData })
    }

    /// Phonèmes du texte (alphabet phonétique international), sans accent tonique ni espace.
    pub fn phonemes(&self, text: &str) -> Vec<char> {
        let Ok(c) = CString::new(text.replace('’', "'").to_lowercase()) else {
            return Vec::new();
        };
        let mut ptr: *const c_void = c.as_ptr().cast();
        let mut ipa = String::new();
        // Chaque appel traite une proposition ; ptr devient nul à la fin du texte.
        while !ptr.is_null() {
            let out = unsafe { espeak_TextToPhonemes(&mut ptr, CHARS_UTF8, PHONEMES_IPA) };
            if out.is_null() {
                break;
            }
            ipa.push_str(&unsafe { CStr::from_ptr(out) }.to_string_lossy());
        }
        strip(&ipa)
    }
}

/// Retire accents toniques, longueurs, espaces et marques de langue « (en) ».
fn strip(ipa: &str) -> Vec<char> {
    let mut in_mark = false;
    ipa.chars()
        .filter(|&c| {
            match c {
                '(' => in_mark = true,
                ')' => {
                    in_mark = false;
                    return false;
                }
                _ => {}
            }
            !in_mark && !c.is_whitespace() && !matches!(c, 'ˈ' | 'ˌ' | 'ː' | ':' | '-')
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nettoyage() {
        assert_eq!(strip("(en)wˈiː(fr) a-b").iter().collect::<String>(), "wiab");
    }

    #[test]
    fn homophones_et_propositions() {
        let p = Phonetizer::new().unwrap();
        assert_eq!(p.phonemes("appelez les secours"), p.phonemes("Appeler les secours"));
        assert_eq!(p.phonemes("je suis tombé"), p.phonemes("je suis tombée"));
        assert!(p.phonemes("oui. au secours").len() > p.phonemes("oui").len());
        assert!(p.phonemes("").is_empty());
    }
}
