//! Lecture d'un fichier custom_sentences (intents → data → sentences/slots)
//! et du fichier de leurres. Repris de kws_fr.

use crate::template;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Phrase {
    pub text: String,
    pub intent: String,
    pub slots: serde_json::Value,
}

#[derive(Deserialize)]
struct File {
    intents: serde_yaml::Mapping,
}

#[derive(Deserialize)]
struct Intent {
    data: Vec<Data>,
}

#[derive(Deserialize)]
struct Data {
    sentences: Vec<String>,
    #[serde(default)]
    slots: BTreeMap<String, serde_yaml::Value>,
}

/// Développe toutes les phrases du fichier, dans l'ordre du fichier.
/// Les modèles non pris en charge sont écartés et signalés dans `warnings`.
pub fn load(path: &Path, warnings: &mut Vec<String>) -> Result<Vec<Phrase>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("lecture de {}", path.display()))?;
    parse(&text, warnings).with_context(|| format!("analyse de {}", path.display()))
}

pub fn parse(text: &str, warnings: &mut Vec<String>) -> Result<Vec<Phrase>> {
    let file: File = serde_yaml::from_str(text)?;
    let mut out = Vec::new();
    for (name, value) in file.intents {
        let name = name.as_str().context("nom d'intent non textuel")?.to_string();
        let intent: Intent = serde_yaml::from_value(value)
            .with_context(|| format!("intent {name}"))?;
        for data in intent.data {
            let slots = serde_json::to_value(&data.slots)?;
            for sentence in &data.sentences {
                match template::expand(sentence) {
                    Ok(texts) => out.extend(texts.into_iter().map(|text| Phrase {
                        text,
                        intent: name.clone(),
                        slots: slots.clone(),
                    })),
                    Err(e) => warnings.push(format!("{name} : « {sentence} » écartée ({e})")),
                }
            }
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
struct DecoyFile {
    #[serde(default)]
    leurres: Vec<String>,
}

/// Lit un fichier de leurres (`leurres:` suivi d'une liste de modèles) et
/// développe ses phrases. Les modèles non pris en charge sont signalés.
pub fn load_decoys(path: &Path, warnings: &mut Vec<String>) -> Result<Vec<String>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("lecture de {}", path.display()))?;
    parse_decoys(&text, warnings).with_context(|| format!("analyse de {}", path.display()))
}

pub fn parse_decoys(text: &str, warnings: &mut Vec<String>) -> Result<Vec<String>> {
    let file: DecoyFile = serde_yaml::from_str(text)?;
    let mut out = Vec::new();
    for sentence in &file.leurres {
        match template::expand(sentence) {
            Ok(texts) => out.extend(texts),
            Err(e) => warnings.push(format!("leurre « {sentence} » écarté ({e})")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const YAML: &str = r#"
language: "fr"
intents:
  B:
    data:
      - sentences:
          - "au (feu|secours)"
        slots:
          motif: "x"
  A:
    data:
      - sentences:
          - "ok"
          - "liste {x}"
"#;

    #[test]
    fn ordre_du_fichier_slots_et_avertissement() {
        let mut w = Vec::new();
        let p = parse(YAML, &mut w).unwrap();
        let texts: Vec<_> = p.iter().map(|p| (p.text.as_str(), p.intent.as_str())).collect();
        assert_eq!(texts, [("au feu", "B"), ("au secours", "B"), ("ok", "A")]);
        assert_eq!(p[0].slots["motif"], "x");
        assert_eq!(p[2].slots, serde_json::json!({}));
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn leurres() {
        let mut w = Vec::new();
        let d = parse_decoys("leurres:\n  - \"au (four|jeu)\"\n  - \"liste {x}\"\n", &mut w).unwrap();
        assert_eq!(d, ["au four", "au jeu"]);
        assert_eq!(w.len(), 1);
        assert!(parse_decoys("autre: 1\n", &mut w).unwrap().is_empty());
    }
}
