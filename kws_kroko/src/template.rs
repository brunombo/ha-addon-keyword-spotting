//! Expansion des modèles de phrases au format hassil (custom_sentences de Home Assistant).
//!
//! Syntaxe prise en charge : `(a|b)` alternatives, `[a|b]` alternatives optionnelles,
//! imbrication comprise. Les listes `{...}` et règles `<...>` ne le sont pas.

use std::fmt;

const MAX_EXPANSIONS: usize = 10_000;

#[derive(Debug, PartialEq)]
pub enum TemplateError {
    Unsupported(char),
    Unbalanced,
    TooMany,
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(c) => write!(f, "syntaxe « {c} » non prise en charge"),
            Self::Unbalanced => write!(f, "parenthèses ou crochets non équilibrés"),
            Self::TooMany => write!(f, "plus de {MAX_EXPANSIONS} variantes"),
        }
    }
}

/// Développe un modèle en la liste de ses phrases, normalisées et sans doublon.
pub fn expand(template: &str) -> Result<Vec<String>, TemplateError> {
    let chars: Vec<char> = template.chars().collect();
    let mut pos = 0;
    let raw = alternatives(&chars, &mut pos, None)?;
    let mut out: Vec<String> = Vec::new();
    for s in raw {
        let n = normalize(&s);
        if !n.is_empty() && !out.contains(&n) {
            out.push(n);
        }
    }
    Ok(out)
}

/// Minuscules, apostrophe typographique → droite, ponctuation retirée, espaces réduits.
pub fn normalize(s: &str) -> String {
    let cleaned: String = s
        .to_lowercase()
        .chars()
        .map(|c| match c {
            '’' => '\'',
            ',' | '.' | '!' | '?' | ';' | ':' => ' ',
            c => c,
        })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn alternatives(
    chars: &[char],
    pos: &mut usize,
    close: Option<char>,
) -> Result<Vec<String>, TemplateError> {
    let mut done: Vec<String> = Vec::new();
    let mut cur = vec![String::new()];
    loop {
        match chars.get(*pos).copied() {
            None if close.is_none() => {
                done.extend(cur);
                return Ok(done);
            }
            None => return Err(TemplateError::Unbalanced),
            Some(c) if Some(c) == close => {
                *pos += 1;
                done.extend(cur);
                return Ok(done);
            }
            Some('|') => {
                *pos += 1;
                done.extend(std::mem::replace(&mut cur, vec![String::new()]));
            }
            Some(open @ ('(' | '[')) => {
                *pos += 1;
                let closing = if open == '(' { ')' } else { ']' };
                let mut inner = alternatives(chars, pos, Some(closing))?;
                if open == '[' {
                    inner.push(String::new());
                }
                cur = product(&cur, &inner)?;
            }
            Some(')' | ']') => return Err(TemplateError::Unbalanced),
            Some(c @ ('{' | '<')) => return Err(TemplateError::Unsupported(c)),
            Some(c) => {
                *pos += 1;
                for s in &mut cur {
                    s.push(c);
                }
            }
        }
    }
}

fn product(left: &[String], right: &[String]) -> Result<Vec<String>, TemplateError> {
    if left.len() * right.len() > MAX_EXPANSIONS {
        return Err(TemplateError::TooMany);
    }
    Ok(left
        .iter()
        .flat_map(|a| right.iter().map(move |b| format!("{a}{b}")))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternatives_et_optionnel() {
        let got = expand("je suis (tombé|tombée) [par terre]").unwrap();
        assert_eq!(
            got,
            [
                "je suis tombé par terre",
                "je suis tombé",
                "je suis tombée par terre",
                "je suis tombée"
            ]
        );
    }

    #[test]
    fn optionnel_avec_alternatives_et_imbrication() {
        let got = expand("[oh] (a|b [c|d])").unwrap();
        assert_eq!(got.len(), 2 * 4);
        assert!(got.contains(&"oh b d".to_string()));
        assert!(got.contains(&"a".to_string()));
    }

    #[test]
    fn normalisation() {
        assert_eq!(normalize("  J’ai  besoin d'aide ! "), "j'ai besoin d'aide");
    }

    #[test]
    fn erreurs() {
        assert_eq!(expand("a (b"), Err(TemplateError::Unbalanced));
        assert_eq!(expand("a b)"), Err(TemplateError::Unbalanced));
        assert_eq!(expand("allume {lumiere}"), Err(TemplateError::Unsupported('{')));
    }
}
