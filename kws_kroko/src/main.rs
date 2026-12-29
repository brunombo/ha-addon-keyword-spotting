//! kws-kroko : lit du PCM 16 kHz mono 16 bits sur l'entrée standard, le
//! transcrit librement en continu (modèle Kroko français, sherpa-onnx) et
//! cherche les phrases d'alertes.yaml par ressemblance phonétique.
//!
//! Prototype d'observation : une ligne JSON par détection sur la sortie
//! standard, aucun appel à Home Assistant.

mod align;
mod phonetics;
mod sentences;
mod spotter;
mod template;

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use sherpa_onnx::{OnlineRecognizer, OnlineRecognizerConfig};
use std::io::{ErrorKind, Read};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const SAMPLE_RATE: i32 = 16_000;
const CHUNK_BYTES: usize = 3_200; // 100 ms
/// En dessous, une phrase se retrouve par hasard dans n'importe quelle conversation.
const MIN_PHONEMES: usize = 6;
const USAGE: &str = "usage : kws-kroko [--config FICHIER.json] [--check]
  --config   options JSON (défaut : /data/options.json)
  --check    affiche les phrases retenues et leurs phonèmes, puis quitte";

#[derive(Deserialize)]
struct Config {
    model_dir: PathBuf,
    sentences_path: PathBuf,
    #[serde(default)]
    decoys_path: Option<PathBuf>,
    #[serde(default = "default_min_score")]
    min_score: f32,
    #[serde(default = "default_hold_s")]
    hold_s: f64,
    #[serde(default = "default_cooldown_s")]
    cooldown_s: f64,
    #[serde(default)]
    log_all: bool,
}

fn default_min_score() -> f32 {
    84.0
}
fn default_hold_s() -> f64 {
    0.8
}
fn default_cooldown_s() -> f64 {
    10.0
}

struct Entry {
    text: String,
    intent: String,
    slots: serde_json::Value,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("kws-kroko : erreur : {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut config_path = PathBuf::from("/data/options.json");
    let mut check = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" => config_path = args.next().context("--config attend un chemin")?.into(),
            "--check" => check = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => bail!("argument inconnu : {other}\n{USAGE}"),
        }
    }
    let raw = std::fs::read_to_string(&config_path)
        .with_context(|| format!("lecture de {}", config_path.display()))?;
    let cfg: Config = serde_json::from_str(&raw).context("options invalides")?;

    let phonetizer = phonetics::Phonetizer::new()?;
    let (entries, keys) = load_phrases(&cfg, &phonetizer)?;
    if check {
        for (e, k) in entries.iter().zip(&keys) {
            let kind = if k.decoy { "leurre" } else { &e.intent };
            println!("{kind}\t{}\t{}", e.text, k.phonemes.iter().collect::<String>());
        }
        return Ok(());
    }

    let recognizer = load_model(&cfg)?;
    let stream = recognizer.create_stream();
    let settings = spotter::Settings {
        min_score: cfg.min_score,
        hold_s: cfg.hold_s,
        cooldown_s: cfg.cooldown_s,
    };
    let mut spotter = spotter::Spotter::new(keys, settings);
    eprintln!("écoute en cours (observation seule, aucune alerte envoyée)");

    let mut stdin = std::io::stdin().lock();
    let mut buf = vec![0u8; CHUNK_BYTES];
    let mut samples_read = 0usize;
    let mut text = String::new();
    loop {
        let n = read_full(&mut stdin, &mut buf)?;
        let eof = n < CHUNK_BYTES;
        let pcm: Vec<f32> = buf[..n & !1]
            .chunks_exact(2)
            .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0)
            .collect();
        stream.accept_waveform(SAMPLE_RATE, &pcm);
        samples_read += pcm.len();
        if eof {
            stream.input_finished();
        }
        while recognizer.is_ready(&stream) {
            recognizer.decode(&stream);
        }

        let now = samples_read as f64 / f64::from(SAMPLE_RATE);
        let end = eof || recognizer.is_endpoint(&stream);
        let current = recognizer.get_result(&stream).map(|r| r.text).unwrap_or_default();
        let found = if current != text {
            text = current;
            spotter.update(&phonetizer.phonemes(&text), now, end)
        } else {
            spotter.tick(now, end)
        };
        for d in found {
            let e = &entries[d.phrase];
            let line = serde_json::json!({
                "t": SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
                "audio_t": (now * 10.0).round() / 10.0,
                "intent": e.intent,
                "slots": e.slots,
                "phrase": e.text,
                "score": d.score.round(),
                "heard": text.trim(),
            });
            println!("{line}");
        }
        if end {
            if cfg.log_all && !text.trim().is_empty() {
                eprintln!("entendu : {}", text.trim());
            }
            recognizer.reset(&stream);
            text.clear();
        }
        if eof {
            eprintln!("fin du flux audio");
            return Ok(());
        }
    }
}

fn load_phrases(cfg: &Config, p: &phonetics::Phonetizer) -> Result<(Vec<Entry>, Vec<spotter::Key>)> {
    let mut warnings = Vec::new();
    let mut all: Vec<(Entry, bool)> = sentences::load(&cfg.sentences_path, &mut warnings)?
        .into_iter()
        .map(|s| (Entry { text: s.text, intent: s.intent, slots: s.slots }, false))
        .collect();
    match cfg.decoys_path.as_deref().filter(|d| !d.as_os_str().is_empty()) {
        Some(path) if path.exists() => {
            let decoys = sentences::load_decoys(path, &mut warnings)?;
            all.extend(decoys.into_iter().map(|text| {
                (Entry { text, intent: String::new(), slots: serde_json::Value::Null }, true)
            }));
        }
        Some(path) => warnings.push(format!("pas de leurres : {} introuvable", path.display())),
        None => {}
    }

    let (mut entries, mut keys): (Vec<Entry>, Vec<spotter::Key>) = (Vec::new(), Vec::new());
    let mut intents: Vec<String> = Vec::new();
    let mut too_short = Vec::new();
    for (e, decoy) in all {
        let phonemes = p.phonemes(&e.text);
        if phonemes.len() < MIN_PHONEMES {
            too_short.push(e.text);
            continue;
        }
        // Homophones : la première graphie du fichier suffit.
        if keys.iter().any(|k| k.phonemes == phonemes) {
            continue;
        }
        let intent = intents.iter().position(|i| *i == e.intent).unwrap_or_else(|| {
            intents.push(e.intent.clone());
            intents.len() - 1
        });
        keys.push(spotter::Key { phonemes, intent, decoy });
        entries.push(e);
    }
    for w in &warnings {
        eprintln!("avertissement : {w}");
    }
    if !too_short.is_empty() {
        eprintln!("trop courtes, ignorées : {}", too_short.join(", "));
    }
    let n_decoys = keys.iter().filter(|k| k.decoy).count();
    eprintln!("{} phrases retenues (dont {n_decoys} leurres)", keys.len());
    if keys.len() == n_decoys {
        bail!("aucune phrase utilisable");
    }
    Ok((entries, keys))
}

fn load_model(cfg: &Config) -> Result<OnlineRecognizer> {
    let file = |name: &str| -> Result<Option<String>> {
        let path = cfg.model_dir.join(name);
        if !path.is_file() {
            bail!("fichier du modèle absent : {}", path.display());
        }
        Ok(Some(path.to_string_lossy().into_owned()))
    };
    let mut c = OnlineRecognizerConfig::default();
    c.model_config.transducer.encoder = file("encoder.onnx")?;
    c.model_config.transducer.decoder = file("decoder.onnx")?;
    c.model_config.transducer.joiner = file("joiner.onnx")?;
    c.model_config.tokens = file("tokens.txt")?;
    c.decoding_method = Some("greedy_search".into());
    c.enable_endpoint = true;
    c.rule1_min_trailing_silence = 2.4;
    c.rule2_min_trailing_silence = 0.8;
    c.rule3_min_utterance_length = 30.0;
    OnlineRecognizer::create(&c).context("chargement du modèle Kroko impossible")
}

/// Remplit `buf` autant que possible ; renvoie moins que sa taille seulement en fin de flux.
fn read_full(r: &mut impl Read, buf: &mut [u8]) -> Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match r.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e).context("lecture de l'audio"),
        }
    }
    Ok(filled)
}
