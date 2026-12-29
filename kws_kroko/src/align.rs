//! Recherche approchée des phrases-clés dans la suite de phonèmes entendue.

/// Meilleur emplacement d'une phrase dans le texte.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// Indice de la phrase.
    pub phrase: usize,
    /// 100 × (1 − distance d'édition / longueur de la phrase).
    pub score: f32,
    pub start: usize,
    pub end: usize,
}

impl Hit {
    /// Vrai si les deux emplacements partagent plus de la moitié du plus court.
    pub fn overlaps(&self, o: &Hit) -> bool {
        let common = self.end.min(o.end).saturating_sub(self.start.max(o.start));
        2 * common > (self.end - self.start).min(o.end - o.start)
    }
}

/// Emplacements de `key` dans `text` dont le score atteint `min_score`
/// (algorithme de Sellers : début et fin libres dans le texte). À la suite de
/// fins voisines, seule la meilleure est gardée.
pub fn search(phrase: usize, key: &[char], text: &[char], min_score: f32) -> Vec<Hit> {
    let n = key.len();
    // (distance, début) pour chaque préfixe de la clé, à la colonne courante.
    let mut col: Vec<(usize, usize)> = (0..=n).map(|i| (i, 0)).collect();
    let mut hits: Vec<Hit> = Vec::new();
    for (j, c) in text.iter().enumerate() {
        let mut diag = col[0];
        col[0] = (0, j + 1);
        for i in 1..=n {
            let up = col[i];
            let sub = (diag.0 + usize::from(key[i - 1] != *c), diag.1);
            let del = (col[i - 1].0 + 1, col[i - 1].1);
            let ins = (up.0 + 1, up.1);
            diag = up;
            col[i] = [sub, del, ins].into_iter().min_by_key(|x| x.0).unwrap();
        }
        let (d, start) = col[n];
        let score = 100.0 * (1.0 - d as f32 / n as f32);
        if score < min_score || start > j {
            continue;
        }
        let hit = Hit { phrase, score, start, end: j + 1 };
        match hits.last_mut() {
            Some(last) if last.overlaps(&hit) => {
                if hit.score > last.score {
                    *last = hit;
                }
            }
            _ => hits.push(hit),
        }
    }
    hits
}

/// Garde, pour chaque endroit du texte, la phrase au meilleur score ; à égalité, la plus longue.
pub fn best(mut hits: Vec<Hit>) -> Vec<Hit> {
    hits.sort_by(|a, b| {
        b.score.total_cmp(&a.score).then((b.end - b.start).cmp(&(a.end - a.start)))
    });
    let mut kept: Vec<Hit> = Vec::new();
    for h in hits {
        if !kept.iter().any(|k| k.overlaps(&h)) {
            kept.push(h);
        }
    }
    kept.sort_by_key(|h| h.start);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(phrase: usize, key: &str, text: &str, min: f32) -> Vec<Hit> {
        let v = |t: &str| t.chars().collect::<Vec<_>>();
        search(phrase, &v(key), &v(text), min)
    }

    #[test]
    fn exact_approche_et_repetition() {
        assert_eq!(s(0, "bcd", "abcde", 100.0), [Hit { phrase: 0, score: 100.0, start: 1, end: 4 }]);
        let h = s(0, "abcdefghij", "zzabcdXfghijzz", 90.0);
        assert_eq!((h.len(), h[0].start, h[0].end), (1, 2, 12));
        assert!((h[0].score - 90.0).abs() < 0.01);
        assert_eq!(s(0, "abcd", "abcdzzzabcd", 100.0).len(), 2);
        assert!(s(0, "abcd", "xyz", 80.0).is_empty());
        assert!(s(0, "abcd", "", 80.0).is_empty());
    }

    #[test]
    fn la_plus_longue_l_emporte() {
        let mut h = s(0, "abc", "abcdef", 100.0);
        h.extend(s(1, "abcdef", "abcdef", 100.0));
        let b = best(h);
        assert_eq!((b.len(), b[0].phrase), (1, 1));
    }
}
