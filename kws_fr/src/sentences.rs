//! Lecture d'un fichier custom_sentences (intents → data → sentences/slots)
//! et adaptation des phrases au lexique du modèle.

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

/// Réécrit une phrase avec les mots du lexique. Un mot inconnu est tenté
/// découpé sur le trait d'union (« dix-huit » → « dix huit ») puis après
/// l'apostrophe (« l'aide » → « l' aide »). Renvoie les mots introuvables sinon.
pub fn fit_to_lexicon(text: &str, known: impl Fn(&str) -> bool) -> Result<String, Vec<String>> {
    let mut words = Vec::new();
    let mut missing = Vec::new();
    for w in text.split(' ') {
        if known(w) {
            words.push(w.to_string());
            continue;
        }
        let hyphen: Vec<&str> = w.split('-').filter(|p| !p.is_empty()).collect();
        let apostrophe = w
            .find('\'')
            .filter(|&i| i + 1 < w.len())
            .map(|i| vec![&w[..=i], &w[i + 1..]]);
        let split = [Some(hyphen), apostrophe]
            .into_iter()
            .flatten()
            .find(|parts| parts.len() > 1 && parts.iter().all(|p| known(p)));
        match split {
            Some(parts) => words.extend(parts.iter().map(|p| p.to_string())),
            None => missing.push(w.to_string()),
        }
    }
    if missing.is_empty() {
        Ok(words.join(" "))
    } else {
        Err(missing)
    }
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

    #[test]
    fn lexique() {
        let lex = ["appelle", "le", "dix", "huit", "à", "l'", "aide"];
        let known = |w: &str| lex.contains(&w);
        assert_eq!(fit_to_lexicon("appelle le dix-huit", known).unwrap(), "appelle le dix huit");
        assert_eq!(fit_to_lexicon("à l'aide", known).unwrap(), "à l' aide");
        assert_eq!(fit_to_lexicon("appelle le 18", known), Err(vec!["18".to_string()]));
    }
}
