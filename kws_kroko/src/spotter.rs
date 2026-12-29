//! Décision : quelles phrases signaler, et quand, à partir de la transcription
//! partielle. Tous les temps sont ceux de l'audio, pas de l'horloge : un
//! enregistrement rejoué donne le même résultat qu'en direct.

use crate::align::{self, Hit};
use std::collections::HashMap;

pub struct Key {
    pub phonemes: Vec<char>,
    /// Phrases d'une même intention : une seule est signalée par endroit du texte.
    pub intent: usize,
    /// Leurre : l'emporte s'il est meilleur, mais ne signale rien.
    pub decoy: bool,
}

pub struct Settings {
    pub min_score: f32,
    /// Attente avant de signaler, pour laisser arriver la suite
    /// (« je suis tombé… amoureux »).
    pub hold_s: f64,
    pub cooldown_s: f64,
}

#[derive(Debug, PartialEq)]
pub struct Detection {
    pub phrase: usize,
    pub score: f32,
}

pub struct Spotter {
    keys: Vec<Key>,
    set: Settings,
    /// Phrases vues dans l'énoncé en cours : (emplacement, première apparition).
    pending: Vec<(Hit, f64)>,
    /// Phrases déjà signalées dans l'énoncé en cours.
    fired: Vec<Hit>,
    last: HashMap<usize, f64>,
}

impl Spotter {
    pub fn new(keys: Vec<Key>, set: Settings) -> Self {
        Self { keys, set, pending: Vec::new(), fired: Vec::new(), last: HashMap::new() }
    }

    /// `text` : phonèmes de tout l'énoncé en cours, à l'instant `now`.
    /// `end` : l'énoncé est terminé, plus rien n'est à attendre.
    pub fn update(&mut self, text: &[char], now: f64, end: bool) -> Vec<Detection> {
        let hits = align::best(
            self.keys
                .iter()
                .enumerate()
                .flat_map(|(i, k)| align::search(i, &k.phonemes, text, self.set.min_score))
                .collect(),
        );
        let previous = std::mem::take(&mut self.pending);
        self.pending = hits
            .into_iter()
            .filter(|h| !self.keys[h.phrase].decoy)
            .map(|h| {
                let since = previous
                    .iter()
                    .find(|(p, _)| p.phrase == h.phrase && p.overlaps(&h))
                    .map_or(now, |(_, t)| *t);
                (h, since)
            })
            .collect();
        self.tick(now, end)
    }

    /// Signale les phrases dont l'attente est écoulée, sans nouveau texte.
    pub fn tick(&mut self, now: f64, end: bool) -> Vec<Detection> {
        let mut out = Vec::new();
        for (h, since) in &self.pending {
            let intent = self.keys[h.phrase].intent;
            if !end && now - since < self.set.hold_s {
                continue;
            }
            if self.fired.iter().any(|f| self.keys[f.phrase].intent == intent && f.overlaps(h)) {
                continue;
            }
            self.fired.push(h.clone());
            if self.last.get(&h.phrase).is_some_and(|t| now - t < self.set.cooldown_s) {
                continue;
            }
            self.last.insert(h.phrase, now);
            out.push(Detection { phrase: h.phrase, score: h.score });
        }
        if end {
            self.pending.clear();
            self.fired.clear();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spotter() -> Spotter {
        // 0 : alerte, 1 : leurre plus long qui la contient, 2 : autre alerte de même intention
        let k = |s: &str, decoy| Key { phonemes: s.chars().collect(), intent: 0, decoy };
        Spotter::new(
            vec![k("abcdef", false), k("abcdefghi", true), k("mnopqr", false)],
            Settings { min_score: 90.0, hold_s: 0.8, cooldown_s: 10.0 },
        )
    }

    fn ids(d: Vec<Detection>) -> Vec<usize> {
        d.into_iter().map(|d| d.phrase).collect()
    }

    fn v(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn attente_puis_une_seule_detection() {
        let mut s = spotter();
        assert!(s.update(&v("xxabcdef"), 1.0, false).is_empty());
        assert!(s.tick(1.5, false).is_empty());
        assert_eq!(ids(s.tick(1.9, false)), [0]);
        assert!(s.update(&v("xxabcdefzz"), 30.0, false).is_empty(), "même endroit du texte");
    }

    #[test]
    fn leurre_arrive_a_temps() {
        let mut s = spotter();
        assert!(s.update(&v("abcdef"), 1.0, false).is_empty());
        assert!(s.update(&v("abcdefghi"), 1.4, false).is_empty());
        assert!(s.tick(9.0, true).is_empty());
    }

    #[test]
    fn deux_phrases_de_meme_intention() {
        let mut s = spotter();
        s.update(&v("abcdef"), 1.0, false);
        assert_eq!(ids(s.update(&v("abcdefmno"), 1.9, false)), [0]);
        assert_eq!(ids(s.update(&v("abcdefmnopqr"), 2.2, true)), [2]);
    }

    #[test]
    fn delai_de_garde_entre_enonces() {
        let mut s = spotter();
        assert_eq!(ids(s.update(&v("abcdef"), 1.0, true)), [0]);
        assert!(s.update(&v("abcdef"), 5.0, true).is_empty());
        assert_eq!(ids(s.update(&v("abcdef"), 12.0, true)), [0]);
    }
}
