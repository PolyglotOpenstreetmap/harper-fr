//! `FrenchSiConditional`: a conditional after *si* (*si j'aurais su* → *si j'avais su*).
//!
//! Only where *si* starts the sentence or follows *même* or *comme*. After a verb it asks a
//! question, and then the conditional is right: *je me demande s'il viendrait*.

use harper_core::Document;
use harper_core::linting::{Lint, LintKind, Linter};
use harper_core::spell::Dictionary;

use super::common::{Tie, Word, lint, lint_words, replace};
use super::grammar::Form;
use crate::messages::MessageLanguage;

/// How the conditional and the imperfect of a verb begin, if they differ in more than *-er-*.
const STEMS: &[(&str, &str)] = &[
    ("aur", "av"),
    ("ser", "ét"),
    ("fer", "fais"),
    ("ir", "all"),
    ("pourr", "pouv"),
    ("voudr", "voul"),
    ("devr", "dev"),
    ("saur", "sav"),
    ("viendr", "ven"),
    ("tiendr", "ten"),
    ("verr", "voy"),
    ("prendr", "pren"),
    ("mettr", "mett"),
];

const ENDINGS: &[&str] = &["aient", "ions", "iez", "ais", "ait"];

const SUBJECTS: &[&str] = &[
    "je", "tu", "il", "elle", "on", "nous", "vous", "ils", "elles",
];

pub struct FrenchSiConditional<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> FrenchSiConditional<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    /// *avais* for *aurais*; nothing if `verb` is not a conditional.
    fn imperfect_of(&self, verb: &str) -> Option<String> {
        let (stem, ending) = ENDINGS
            .iter()
            .find_map(|ending| Some((verb.strip_suffix(ending)?, ending)))?;
        let imperfect = STEMS
            .iter()
            .find(|(conditional, _)| *conditional == stem)
            .map(|(_, imperfect)| (*imperfect).to_owned())
            .or_else(|| {
                // `mangerais` and `manger`, not `espérais`.
                let verb = Form::of(&self.dictionary, stem)?;
                (stem.ends_with("er") && verb.is_infinitive())
                    .then(|| before_a(&stem[..stem.len() - 2]))
            })?;
        // *mangions*, *lancions*: no *a* follows.
        let imperfect = match *ending {
            "ions" | "iez" if imperfect.ends_with("ge") => {
                imperfect[..imperfect.len() - 1].to_owned()
            }
            "ions" | "iez" => imperfect.replace('ç', "c"),
            _ => imperfect,
        };
        let fixed = format!("{imperfect}{ending}");
        self.dictionary.contains_word_str(&fixed).then_some(fixed)
    }

    fn check(&self, words: &[Word], i: usize) -> Option<Lint> {
        let word = &words[i];
        // `si je`, or `s'il` in one.
        let (subject, rest) = match (&*word.elided, &*word.core) {
            ("s", "il" | "ils") => (word, &words[i + 1..]),
            ("", "si") => (words.get(i + 1)?, &words[i + 2..]),
            _ => return None,
        };
        let introduced = match i.checked_sub(1).map(|p| &words[p]) {
            None => true,
            Some(before) => word.tie == Tie::Space && before.is_any(&["même", "comme"]),
        };
        if !introduced {
            return None;
        }
        let verb = if subject.elided == "j" {
            subject
        } else {
            if !SUBJECTS.contains(&&*subject.core) || !subject.stands_alone() {
                return None;
            }
            match rest {
                [ne, verb, ..] if ne.is("ne") => verb,
                [verb, ..] => verb,
                [] => return None,
            }
        };
        if verb.tie == Tie::Break && verb.span != words[0].span {
            return None;
        }
        let fixed = self.imperfect_of(&verb.core)?;
        let message = match self.language {
            MessageLanguage::French => {
                format!("Pas de conditionnel après « si » : « {fixed} ».")
            }
            MessageLanguage::English => format!("No conditional after “si”: “{fixed}”."),
        };
        Some(lint(
            verb.core_span(),
            LintKind::Grammar,
            message,
            vec![replace(&fixed)],
        ))
    }
}

/// The stem as it is written before an *a*: *mange-*, *lanç-*.
fn before_a(stem: &str) -> String {
    match stem.strip_suffix('c') {
        Some(start) => format!("{start}ç"),
        None if stem.ends_with('g') => format!("{stem}e"),
        None => stem.to_owned(),
    }
}

impl<T: Dictionary> Linter for FrenchSiConditional<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        lint_words(document, |words| {
            (0..words.len())
                .filter_map(|i| self.check(words, i))
                .collect()
        })
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale un conditionnel après « si » : « si j'aurais su ».",
            "Finds a conditional after “si”: “si j'aurais su”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::FrenchSiConditional;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;
    use crate::spell::french_dictionary;

    #[test]
    fn conditional_after_si() {
        for (wrong, right) in [
            (
                "Si j'aurais su, je serais venu.",
                "Si j'avais su, je serais venu.",
            ),
            ("S'il serait là, il rirait.", "S'il était là, il rirait."),
            (
                "Même si tu mangerais tout, tu aurais faim.",
                "Même si tu mangeais tout, tu aurais faim.",
            ),
            (
                "Si je n'aurais pas dormi, je serais fatigué.",
                "Si je n'avais pas dormi, je serais fatigué.",
            ),
            (
                "Si nous pourrions, nous irions.",
                "Si nous pouvions, nous irions.",
            ),
        ] {
            assert_fix(
                FrenchSiConditional::new(french_dictionary(), MessageLanguage::French),
                wrong,
                right,
            );
        }
    }

    #[test]
    fn right_tenses() {
        for text in [
            "Si j'avais su, je serais venu.",
            "Je me demande si elle viendrait.",
            "Il ne sait pas s'il pourrait venir.",
            "Si tu espérais un cadeau, le voici.",
            "Si je mange, je dors.",
            "Si bien que je serais parti.",
        ] {
            assert_clean(
                FrenchSiConditional::new(french_dictionary(), MessageLanguage::French),
                text,
            );
        }
    }
}
