//! `FrenchAccent`: *a* or *à*, *ou* or *où*, where the words around it leave no doubt.

use harper_core::Document;
use harper_core::linting::{Lint, LintKind, Linter};

use super::common::{Tie, Word, like, lint, lint_words, replace};
use crate::messages::MessageLanguage;

/// *a* before these is *à*: *a cause de*, *a partir de*.
const AFTER_A: &[&[&str]] = &[
    &["cause", "de"],
    &["cause", "du"],
    &["cause", "des"],
    &["partir", "de"],
    &["partir", "du"],
    &["partir", "des"],
    &["côté", "de"],
    &["côté", "du"],
    &["condition", "que"],
    &["condition", "de"],
    &["force", "de"],
    &["travers", "le"],
    &["travers", "la"],
    &["travers", "les"],
];

/// *à* before these is *a*: *il à été*.
const PARTICIPLES: &[&str] = &["été", "eu", "pu", "voulu"];

const DETERMINERS: &[&str] = &[
    "ce", "ces", "cet", "cette", "des", "la", "leur", "leurs", "ma", "mes", "mon", "nos", "notre",
    "sa", "ses", "son", "ta", "tes", "ton", "un", "une", "vos", "votre",
];

const SUBJECTS: &[&str] = &[
    "elle", "elles", "il", "ils", "j", "je", "nous", "on", "tu", "vous",
];

pub struct FrenchAccent {
    language: MessageLanguage,
}

impl FrenchAccent {
    pub fn new(language: MessageLanguage) -> Self {
        Self { language }
    }

    /// The right spelling of the core of `words[i]`, if it lacks an accent or has one too many.
    fn fixed(words: &[Word], i: usize) -> Option<&'static str> {
        let word = &words[i];
        if word.hyphen_after || word.tie == Tie::Hyphen || word.capital && i > 0 {
            return None;
        }
        let after = &words[i + 1..];
        let next = after.first().filter(|w| w.follows());
        let before = |back: usize| i.checked_sub(back).map(|p| &words[p]);
        let previous = before(1).filter(|w| word.tie == Tie::Space && !w.capital || i == 1);
        let starts_with = |phrase: &[&str]| {
            after.len() >= phrase.len()
                && after
                    .iter()
                    .zip(phrase)
                    .all(|(w, p)| w.is(p) && w.follows())
        };
        match (&*word.elided, &*word.core) {
            ("", "a") => {
                let fixed_phrase = AFTER_A.iter().any(|phrase| starts_with(phrase));
                let previous = previous.filter(|w| w.tie != Tie::Hyphen);
                let after_a_word = previous.is_some_and(|w| match &*w.core {
                    "quant" => true,
                    // `la grâce a touché`: a noun if a determiner stands before it.
                    "grâce" => {
                        !(w.tie == Tie::Space
                            && before(2).is_some_and(|d| {
                                DETERMINERS.contains(&&*d.core) || matches!(&*d.core, "la" | "de")
                            }))
                            && next
                                .is_some_and(|n| DETERMINERS.contains(&&*n.core) || n.elided == "l")
                    }
                    _ => false,
                });
                (fixed_phrase || after_a_word).then_some("à")
            }
            ("jusqu", "a") => Some("à"),
            ("", "à") => {
                let previous = previous?;
                // `il à`, `il y à`, not `pense-t-il à`, `dit il à`.
                let subject = match &*previous.core {
                    "y" if previous.tie == Tie::Space || previous.elided == "n" => {
                        previous.elided == "n" || before(2).is_some_and(|w| w.core == "il")
                    }
                    "il" | "on" => {
                        previous.tie != Tie::Hyphen
                            && previous.elided != "l"
                            && (previous.elided == "qu" || previous.tie == Tie::Break)
                    }
                    _ => false,
                };
                let participle = next.is_some_and(|n| n.is_any(PARTICIPLES));
                (subject || participle).then_some("a")
            }
            ("d", "ou") => Some("où"),
            ("", "ou") => {
                let next = next?;
                let subject = SUBJECTS.contains(&&*next.core) || next.elided == "j";
                let place = match (before(2), previous?) {
                    (Some(d), w) if w.core == "moment" => ["au", "du", "le"].contains(&&*d.core),
                    (Some(d), w) if ["jour", "endroit"].contains(&&*w.core) => {
                        d.is("le") || w.elided == "l"
                    }
                    (_, w) => w.core == "endroit" && w.elided == "l" || w.is("là"),
                };
                (subject && place).then_some("où")
            }
            _ => None,
        }
    }
}

impl Linter for FrenchAccent {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        lint_words(document, |words| {
            (0..words.len())
                .filter_map(|i| {
                    let fixed = Self::fixed(words, i)?;
                    let span = words[i].core_span();
                    let french = match fixed {
                        "à" => "Préposition : « à », avec un accent.",
                        "a" => "Verbe « avoir » : « a », sans accent.",
                        _ => "Lieu ou moment : « où », avec un accent.",
                    };
                    let english = match fixed {
                        "à" => "The preposition is “à”, with an accent.",
                        "a" => "The verb “avoir” has “a”, without an accent.",
                        _ => "A place or a time: “où”, with an accent.",
                    };
                    Some(lint(
                        span,
                        LintKind::WordChoice,
                        self.language.pick(french, english).to_owned(),
                        vec![replace(&like(document.get_span_content(&span), fixed))],
                    ))
                })
                .collect()
        })
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale la confusion entre « a » et « à » ou « ou » et « où » dans des tours sans ambiguïté.",
            "Finds “a” for “à”, “ou” for “où” and the reverse, where there is no doubt.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::FrenchAccent;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;

    #[test]
    fn wrong_accents() {
        for (wrong, right) in [
            ("Il à faim.", "Il a faim."),
            ("Il y à du monde.", "Il y a du monde."),
            ("La maison à été vendue.", "La maison a été vendue."),
            (
                "Grâce a ton aide, il va mieux.",
                "Grâce à ton aide, il va mieux.",
            ),
            ("Quant a lui, il dort.", "Quant à lui, il dort."),
            (
                "Il est resté a cause de la pluie.",
                "Il est resté à cause de la pluie.",
            ),
            (
                "A partir de demain, il pleut.",
                "À partir de demain, il pleut.",
            ),
            ("Il reste jusqu'a demain.", "Il reste jusqu'à demain."),
            ("D'ou viens-tu ?", "D'où viens-tu ?"),
            (
                "Au moment ou il part, elle arrive.",
                "Au moment où il part, elle arrive.",
            ),
        ] {
            assert_fix(FrenchAccent::new(MessageLanguage::French), wrong, right);
        }
    }

    #[test]
    fn right_accents() {
        for text in [
            "Il a faim et il pense à elle.",
            "Qu'en pense-t-il à ce sujet ? Répond-il à tout ?",
            "La grâce a un prix. Quant à lui, il dort.",
            "Allez-y à pied, j'y vais à vélo.",
            "Il a cause gagnée. Un jour ou l'autre, là ou ailleurs.",
            "Tout à fait, à eux deux.",
        ] {
            assert_clean(FrenchAccent::new(MessageLanguage::French), text);
        }
    }
}
