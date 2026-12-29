//! kws-fr : lit du PCM 16 kHz mono 16 bits sur l'entrée standard, reconnaît
//! en continu les phrases d'un fichier custom_sentences avec Vosk en grammaire
//! fermée, et envoie chaque détection à un webhook Home Assistant.

mod matcher;
mod sentences;
mod template;
mod vosk;
mod webhook;

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::io::{ErrorKind, Read};
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const SAMPLE_RATE: f32 = 16_000.0;
const CHUNK_BYTES: usize = 3_200; // 100 ms
const RETRY_DELAYS_S: [u64; 3] = [0, 2, 5];
/// Intention réservée aux leurres : reconnus par Vosk, jamais envoyés.
const DECOY: &str = "leurre";
const USAGE: &str = "usage : kws-fr [--config FICHIER.json] [--check] [--dry-run]
  --config   options JSON (défaut : /data/options.json)
  --check    développe les phrases, contrôle le lexique, affiche le résultat et quitte
  --dry-run  écrit les détections en JSON sur la sortie standard au lieu d'appeler le webhook";

#[derive(Deserialize)]
struct Config {
    model_path: PathBuf,
    sentences_path: PathBuf,
    /// Fichier de leurres (facultatif) ; absent du disque : ignoré avec un avertissement.
    #[serde(default)]
    decoys_path: Option<PathBuf>,
    #[serde(default)]
    webhook_url: String,
    #[serde(default = "default_min_conf")]
    min_conf: f32,
    #[serde(default = "default_min_conf_single_word")]
    min_conf_single_word: f32,
    #[serde(default = "default_cooldown_s")]
    cooldown_s: u64,
    #[serde(default)]
    log_all: bool,
}

fn default_min_conf() -> f32 {
    0.85
}
fn default_min_conf_single_word() -> f32 {
    0.95
}
fn default_cooldown_s() -> u64 {
    10
}

#[derive(Deserialize)]
struct VoskResult {
    #[serde(default)]
    text: String,
    #[serde(default)]
    result: Vec<VoskWord>,
}

#[derive(Deserialize)]
struct VoskWord {
    word: String,
    conf: f32,
    start: f32,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("kws-fr : erreur : {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut config_path = PathBuf::from("/data/options.json");
    let (mut check, mut dry_run) = (false, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" => config_path = args.next().context("--config attend un chemin")?.into(),
            "--check" => check = true,
            "--dry-run" => dry_run = true,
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
    let target = match check || dry_run {
        true => None,
        false => Some(
            webhook::Target::parse(&cfg.webhook_url)?
                .with_supervisor_token(std::env::var("SUPERVISOR_TOKEN").ok())?,
        ),
    };

    if !check {
        eprintln!("phrases : {} ; webhook : {}", cfg.sentences_path.display(), cfg.webhook_url);
    }
    let mut warnings = Vec::new();
    let mut phrases = sentences::load(&cfg.sentences_path, &mut warnings)?;
    match cfg.decoys_path.as_deref().filter(|p| !p.as_os_str().is_empty()) {
        Some(path) if path.exists() => {
            let decoys = sentences::load_decoys(path, &mut warnings)?;
            phrases.extend(decoys.into_iter().map(|text| sentences::Phrase {
                text,
                intent: DECOY.to_string(),
                slots: serde_json::json!({}),
            }));
        }
        Some(path) => warnings.push(format!("pas de leurres : {} introuvable", path.display())),
        None => {}
    }
    vosk::set_log_level(if cfg.log_all { 0 } else { -1 });
    let model = vosk::Model::new(&cfg.model_path)?;

    let mut entries: Vec<sentences::Phrase> = Vec::new();
    let mut excluded = Vec::new();
    for p in phrases {
        match sentences::fit_to_lexicon(&p.text, |w| model.knows(w)) {
            Ok(text) => match entries.iter().find(|e| e.text == text) {
                Some(prev) if prev.intent != p.intent => warnings.push(format!(
                    "« {text} » déjà attribuée à {}, ignorée pour {}",
                    prev.intent, p.intent
                )),
                Some(_) => {}
                None => entries.push(sentences::Phrase { text, ..p }),
            },
            Err(missing) => excluded.push((p, missing)),
        }
    }

    for w in &warnings {
        eprintln!("avertissement : {w}");
    }
    for (p, missing) in &excluded {
        eprintln!(
            "hors lexique : {} « {} » (mots inconnus : {})",
            p.intent,
            p.text,
            missing.join(", ")
        );
    }
    let n_decoys = entries.iter().filter(|e| e.intent == DECOY).count();
    eprintln!(
        "{} phrases retenues (dont {n_decoys} leurres), {} hors lexique",
        entries.len(),
        excluded.len()
    );
    if entries.len() == n_decoys {
        bail!("aucune phrase utilisable");
    }

    if check {
        let mut per_intent: BTreeMap<&str, usize> = BTreeMap::new();
        for e in &entries {
            *per_intent.entry(&e.intent).or_default() += 1;
            println!("{}\t{}", e.intent, e.text);
        }
        for (intent, n) in per_intent {
            eprintln!("  {intent} : {n}");
        }
        return Ok(());
    }

    let texts: Vec<&str> = entries.iter().map(|e| e.text.as_str()).collect();
    let mut grammar = texts.clone();
    grammar.push("[unk]");
    let mut rec = vosk::Recognizer::with_grammar(&model, SAMPLE_RATE, &serde_json::to_string(&grammar)?)?;
    let mut detector = Detector {
        matcher: matcher::Matcher::new(&texts),
        entries: &entries,
        cfg: &cfg,
        target,
        last: HashMap::new(),
        pending: Vec::new(),
    };
    eprintln!("écoute en cours");

    let mut stdin = std::io::stdin().lock();
    let mut buf = vec![0u8; CHUNK_BYTES];
    loop {
        let n = read_full(&mut stdin, &mut buf)?;
        if n >= 2 && rec.accept(&buf[..n & !1])? {
            detector.handle(&rec.result())?;
        }
        if n < CHUNK_BYTES {
            break;
        }
    }
    detector.handle(&rec.final_result())?;
    eprintln!("fin du flux audio");
    for h in detector.pending {
        let _ = h.join();
    }
    Ok(())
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

struct Detector<'a> {
    matcher: matcher::Matcher,
    entries: &'a [sentences::Phrase],
    cfg: &'a Config,
    /// None : mode --dry-run.
    target: Option<webhook::Target>,
    /// Dernier envoi de chaque phrase. Par phrase et non par intention : « au secours »
    /// ne doit pas bloquer « appelle la police », de même intention.
    last: HashMap<String, Instant>,
    pending: Vec<JoinHandle<()>>,
}

impl Detector<'_> {
    fn handle(&mut self, json: &str) -> Result<()> {
        let r: VoskResult = serde_json::from_str(json).context("résultat Vosk illisible")?;
        if self.cfg.log_all && !r.text.is_empty() {
            eprintln!("entendu : {}", r.text);
        }
        let words: Vec<matcher::Word> = r
            .result
            .into_iter()
            .map(|w| matcher::Word { word: w.word, conf: w.conf, start: w.start })
            .collect();
        for m in self.matcher.find(&words) {
            let e = &self.entries[m.phrase];
            if e.intent == DECOY {
                if self.cfg.log_all {
                    eprintln!("leurre ignoré : « {} » (conf {:.2})", e.text, m.conf);
                }
                continue;
            }
            let threshold = match self.matcher.len_of(m.phrase) {
                1 => self.cfg.min_conf_single_word,
                _ => self.cfg.min_conf,
            };
            if m.conf < threshold {
                if self.cfg.log_all {
                    eprintln!("sous le seuil : {} « {} » (conf {:.2})", e.intent, e.text, m.conf);
                }
                continue;
            }
            let now = Instant::now();
            let cooldown = Duration::from_secs(self.cfg.cooldown_s);
            if self.last.get(&e.text).is_some_and(|t| now.duration_since(*t) < cooldown) {
                continue;
            }
            self.last.insert(e.text.clone(), now);
            eprintln!("détection : {} « {} » (conf {:.2})", e.intent, e.text, m.conf);
            let payload = serde_json::json!({
                "intent": e.intent,
                "slots": e.slots,
                "phrase": e.text,
                "conf": (f64::from(m.conf) * 1000.0).round() / 1000.0,
                "heard": r.text,
                "audio_t": m.start,
            });
            match &self.target {
                None => println!("{payload}"),
                Some(t) => self.pending.push(send(t.clone(), payload.to_string())),
            }
        }
        self.pending.retain(|h| !h.is_finished());
        Ok(())
    }
}

/// Envoi en tâche de fond, pour ne pas bloquer la lecture audio.
fn send(target: webhook::Target, body: String) -> JoinHandle<()> {
    std::thread::spawn(move || {
        for (i, delay) in RETRY_DELAYS_S.iter().enumerate() {
            std::thread::sleep(Duration::from_secs(*delay));
            match target.post_json(&body) {
                Ok((code, resp)) if (200..300).contains(&code) => {
                    eprintln!("webhook : HTTP {code} {resp}");
                    return;
                }
                Ok((code, resp)) => eprintln!("webhook : HTTP {code} {resp} (essai {})", i + 1),
                Err(e) => eprintln!("webhook : {e:#} (essai {})", i + 1),
            }
        }
        eprintln!("webhook : abandon après {} essais", RETRY_DELAYS_S.len());
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delai_de_garde_par_phrase() {
        let entries: Vec<_> = ["au secours", "appelle la police"]
            .map(|t| sentences::Phrase {
                text: t.into(),
                intent: "AlerteSilencieuse".into(),
                slots: serde_json::json!({}),
            })
            .into();
        let cfg: Config = serde_json::from_str(r#"{"model_path":"","sentences_path":""}"#).unwrap();
        let mut d = Detector {
            matcher: matcher::Matcher::new(&["au secours", "appelle la police"]),
            entries: &entries,
            cfg: &cfg,
            target: None,
            last: HashMap::new(),
            pending: Vec::new(),
        };
        let heard = |s: &str| {
            let result: Vec<_> = s
                .split(' ')
                .map(|w| serde_json::json!({"word": w, "conf": 1.0, "start": 0.0}))
                .collect();
            serde_json::json!({"text": s, "result": result}).to_string()
        };
        d.handle(&heard("au secours")).unwrap();
        let first = d.last["au secours"];
        d.handle(&heard("appelle la police")).unwrap();
        d.handle(&heard("au secours")).unwrap();
        assert!(d.last.contains_key("appelle la police"));
        assert_eq!(d.last["au secours"], first, "la répétition reste filtrée");
    }
}
