//! Recherche des phrases-clés dans la suite de mots reconnue par Vosk.
//! La phrase doit apparaître telle quelle, en mots contigus ; à une même
//! position, la phrase la plus longue l'emporte.

use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Word {
    pub word: String,
    pub conf: f32,
    pub start: f32,
}

#[derive(Debug, PartialEq)]
pub struct Match {
    /// Indice de la phrase dans la liste passée à `Matcher::new`.
    pub phrase: usize,
    /// Confiance minimale parmi les mots de la phrase.
    pub conf: f32,
    pub start: f32,
}

pub struct Matcher {
    tokens: Vec<Vec<String>>,
    by_first: HashMap<String, Vec<usize>>,
}

impl Matcher {
    pub fn new<S: AsRef<str>>(phrases: &[S]) -> Self {
        let tokens: Vec<Vec<String>> = phrases
            .iter()
            .map(|p| p.as_ref().split(' ').map(str::to_string).collect())
            .collect();
        let mut by_first: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, t) in tokens.iter().enumerate() {
            by_first.entry(t[0].clone()).or_default().push(i);
        }
        for ids in by_first.values_mut() {
            ids.sort_by_key(|&i| std::cmp::Reverse(tokens[i].len()));
        }
        Self { tokens, by_first }
    }

    pub fn len_of(&self, phrase: usize) -> usize {
        self.tokens[phrase].len()
    }

    pub fn find(&self, words: &[Word]) -> Vec<Match> {
        let mut found = Vec::new();
        let mut i = 0;
        while i < words.len() {
            let hit = self.by_first.get(&words[i].word).and_then(|ids| {
                ids.iter().copied().find(|&id| {
                    let t = &self.tokens[id];
                    words.len() - i >= t.len() && t.iter().zip(&words[i..]).all(|(a, w)| *a == w.word)
                })
            });
            match hit {
                Some(id) => {
                    let n = self.tokens[id].len();
                    let conf = words[i..i + n].iter().map(|w| w.conf).fold(f32::INFINITY, f32::min);
                    found.push(Match { phrase: id, conf, start: words[i].start });
                    i += n;
                }
                None => i += 1,
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str, conf: f32) -> Vec<Word> {
        s.split(' ')
            .enumerate()
            .map(|(i, w)| Word { word: w.into(), conf, start: i as f32 })
            .collect()
    }

    #[test]
    fn plus_longue_et_contigue() {
        let m = Matcher::new(&["j'ai mal", "j'ai mal à la poitrine", "au secours"]);
        let got = m.find(&words("[unk] j'ai mal à la poitrine au secours", 0.9));
        assert_eq!(
            got,
            [
                Match { phrase: 1, conf: 0.9, start: 1.0 },
                Match { phrase: 2, conf: 0.9, start: 6.0 }
            ]
        );
    }

    #[test]
    fn leurre_plus_long_que_l_alerte() {
        // « je suis tombé amoureux » (leurre, indice 1) l'emporte sur « je suis tombé ».
        let m = Matcher::new(&["je suis tombé", "je suis tombé amoureux"]);
        let got = m.find(&words("je suis tombé amoureux", 0.9));
        assert_eq!(got, [Match { phrase: 1, conf: 0.9, start: 0.0 }]);
    }

    #[test]
    fn confiance_minimale_et_absence() {
        let m = Matcher::new(&["au secours"]);
        let mut w = words("au secours", 1.0);
        w[1].conf = 0.4;
        assert_eq!(m.find(&w)[0].conf, 0.4);
        assert!(m.find(&words("au [unk] secours", 1.0)).is_empty());
        assert!(m.find(&words("au", 1.0)).is_empty());
    }
}
