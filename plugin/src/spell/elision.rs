//! Words with something elided before them: *l'homme*, *qu'on*, *jusqu'à*.
//!
//! `fr.aff` makes them with prefixes. Written out they would double the word list, so
//! `scripts/build_data.py` keeps, for every form, only the letters that say what may stand
//! before it, and this module puts the two together again.

use std::sync::LazyLock;

use fst::Map;

/// What may be elided, and its bit in the map, in the order `build.rs` uses.
const ELIDED: [(&str, u32); 14] = [
    ("l", 0),
    ("d", 1),
    ("qu", 2),
    ("lorsqu", 3),
    ("puisqu", 3),
    ("quoiqu", 3),
    ("jusqu", 4),
    ("s", 5),
    ("n", 6),
    ("j", 7),
    ("c", 8),
    ("ç", 8),
    ("m", 9),
    ("t", 10),
];

static BEFORE: LazyLock<Map<&'static [u8]>> = LazyLock::new(|| {
    Map::new(&include_bytes!(env!("FR_ELISION_FST"))[..]).expect("a map built by build.rs")
});

fn bit(elided: &[char]) -> Option<u64> {
    let small: String = elided.iter().flat_map(|c| c.to_lowercase()).collect();
    ELIDED
        .iter()
        .find(|(text, _)| *text == small)
        .map(|(_, bit)| 1 << bit)
}

/// Is `word` something that loses its vowel before an apostrophe (*l*, *qu*, *jusqu*)?
pub fn is_elided(word: &[char]) -> bool {
    bit(word).is_some()
}

/// *l'homme* as *l* and *homme*. The word must be normalized. *aujourd'hui* is one word and
/// gives nothing.
pub fn split(word: &[char]) -> Option<(&[char], &[char])> {
    let at = word.iter().position(|&c| c == '\'')?;
    let (elided, rest) = (&word[..at], &word[at + 1..]);
    (!rest.is_empty() && is_elided(elided)).then_some((elided, rest))
}

/// May `elided` stand before the dictionary form `form`? A word this map does not know, such as
/// one the user added, may follow an apostrophe if it starts with a vowel or an h.
pub fn may_precede(elided: &[char], form: &str) -> bool {
    let Some(bit) = bit(elided) else {
        return false;
    };
    match BEFORE.get(form) {
        Some(bits) => bits & bit != 0,
        None => form.chars().next().is_some_and(is_vowel_or_h),
    }
}

/// Is `c` a letter words are elided before? For an h that depends on the word.
pub fn is_vowel_or_h(c: char) -> bool {
    c.to_lowercase()
        .all(|c| "aàâäeéèêëiîïoôöuùûüyhœæ".contains(c))
}

#[cfg(test)]
mod tests {
    use super::{may_precede, split};

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    #[test]
    fn splits_at_an_elision_only() {
        assert_eq!(
            split(&chars("l'homme")),
            Some((&chars("l")[..], &chars("homme")[..]))
        );
        assert_eq!(
            split(&chars("Qu'aujourd'hui")),
            Some((&chars("Qu")[..], &chars("aujourd'hui")[..]))
        );
        for word in ["aujourd'hui", "prud'homme", "homme", "l'"] {
            assert_eq!(split(&chars(word)), None, "{word}");
        }
    }

    #[test]
    fn knows_what_goes_together() {
        for (elided, form) in [
            ("l", "homme"),
            ("jusqu", "à"),
            ("j", "aime"),
            ("lorsqu", "il"),
        ] {
            assert!(may_precede(&chars(elided), form), "{elided}'{form}");
        }
        for (elided, form) in [
            ("j", "homme"),
            ("l", "onze"),
            ("l", "table"),
            ("x", "homme"),
        ] {
            assert!(!may_precede(&chars(elided), form), "{elided}'{form}");
        }
    }
}
