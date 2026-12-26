//! Is a word, as someone wrote it, spelled correctly?
//!
//! Looks the word up and allows what French writes on top of the dictionary: an elided word
//! before it (*l'homme*), a capital at the start of a sentence, and all capitals.

use harper_core::spell::Dictionary;

use super::{elision, has_fixed_case};

/// `word` as the dictionary spells it: one kind of apostrophe, no typographic ligatures (*ﬁn*)
/// and no accents written as characters of their own.
pub fn normalize(word: &[char]) -> Vec<char> {
    let mut out: Vec<char> = Vec::with_capacity(word.len());
    for &c in word {
        match c {
            '’' | '‘' | 'ʼ' | '＇' => out.push('\''),
            'ﬀ' => out.extend(['f', 'f']),
            'ﬁ' => out.extend(['f', 'i']),
            'ﬂ' => out.extend(['f', 'l']),
            'ﬃ' => out.extend(['f', 'f', 'i']),
            'ﬄ' => out.extend(['f', 'f', 'l']),
            _ => match out.last().and_then(|&letter| compose(letter, c)) {
                Some(whole) => *out.last_mut().unwrap() = whole,
                None => out.push(c),
            },
        }
    }
    out
}

/// The accents of French as combining characters.
pub fn is_combining_accent(c: char) -> bool {
    matches!(c, '\u{300}' | '\u{301}' | '\u{302}' | '\u{308}' | '\u{327}')
}

/// `letter` with the combining character `accent`.
fn compose(letter: char, accent: char) -> Option<char> {
    let (plain, accented) = match accent {
        '\u{300}' => ("aeuAEU", "àèùÀÈÙ"),
        '\u{301}' => ("eE", "éÉ"),
        '\u{302}' => ("aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
        '\u{308}' => ("aeiouyAEIOUY", "äëïöüÿÄËÏÖÜŸ"),
        '\u{327}' => ("cC", "çÇ"),
        _ => return None,
    };
    plain
        .chars()
        .position(|c| c == letter)
        .and_then(|at| accented.chars().nth(at))
}

/// Is `word` in the dictionary, with a capitalization that fits how it is written, alone or
/// after an elided word?
pub fn is_correct(dictionary: &impl Dictionary, word: &[char]) -> bool {
    let word = normalize(word);
    is_known(dictionary, &word, |_| true)
        || elision::split(&word).is_some_and(|(elided, rest)| {
            has_plain_case(elided)
                && is_known(dictionary, rest, |form| {
                    elision::may_precede(elided, &form.iter().collect::<String>())
                })
        })
}

fn is_known(dictionary: &impl Dictionary, word: &[char], fits: impl Fn(&[char]) -> bool) -> bool {
    dictionary
        .get_correct_capitalizations_of(word)
        .any(|form| capitalization_allows(form, word) && fits(form))
}

fn is_all_caps(word: &[char]) -> bool {
    word.iter().any(|c| c.is_alphabetic()) && word.iter().all(|c| !c.is_lowercase())
}

/// *qu*, *Qu* or *QU*, not *qU*.
fn has_plain_case(word: &[char]) -> bool {
    is_all_caps(word) || word[1..].iter().all(|c| !c.is_uppercase())
}

/// `word` with a lowercase initial, if it has a capital one.
fn lower_initial(word: &[char]) -> Option<Vec<char>> {
    let (first, rest) = word.split_first().filter(|(c, _)| c.is_uppercase())?;
    Some(first.to_lowercase().chain(rest.iter().copied()).collect())
}

/// `word` with a capital initial.
pub fn capitalize(word: &[char]) -> Vec<char> {
    match word.split_first() {
        Some((first, rest)) => first.to_uppercase().chain(rest.iter().copied()).collect(),
        None => Vec::new(),
    }
}

/// May the dictionary spelling `spelling` be written as `written`? Both are the same word up to
/// case.
fn capitalization_allows(spelling: &[char], written: &[char]) -> bool {
    spelling == written
        || ((is_all_caps(written) || lower_initial(written).is_some_and(|w| w == spelling))
            && !has_fixed_case(&spelling.iter().collect::<String>()))
}

#[cfg(test)]
mod tests {
    use super::{is_correct, normalize};
    use crate::spell::french_dictionary;

    fn correct(word: &str) -> bool {
        is_correct(&*french_dictionary(), &word.chars().collect::<Vec<_>>())
    }

    #[test]
    fn capitals() {
        for word in [
            "maison", "Maison", "MAISON", "Paris", "PARIS", "État", "ÉTAT", "SNCF", "km",
        ] {
            assert!(correct(word), "{word}");
        }
        for word in ["france", "mAison", "sncf", "Km", "KM", "Etat"] {
            assert!(!correct(word), "{word}");
        }
    }

    #[test]
    fn elisions() {
        for word in [
            "l'homme",
            "L'homme",
            "l’homme",
            "L'HOMME",
            "l'Homme",
            "d'ONU",
            "qu'on",
            "Qu'il",
            "jusqu'à",
            "JUSQU'À",
            "lorsqu'elle",
            "j'aime",
            "c'est",
            "d'aujourd'hui",
            "n'ayant",
            "s'il",
            "quelqu'un",
            "aujourd’hui",
            "prud'homme",
        ] {
            assert!(correct(word), "{word}");
        }
        for word in ["l'homne", "j'homme", "l'table", "qU'il", "l'onu", "x'homme"] {
            assert!(!correct(word), "{word}");
        }
    }

    #[test]
    fn accents_as_characters_of_their_own() {
        assert!(correct("e\u{301}cole"));
        assert!(correct("l'e\u{301}cole"));
        assert!(correct("franc\u{327}ais"));
        assert!(correct("ﬁn"));
        let decomposed: Vec<char> = "ou\u{300}".chars().collect();
        assert_eq!(normalize(&decomposed), ['o', 'ù']);
    }
}
