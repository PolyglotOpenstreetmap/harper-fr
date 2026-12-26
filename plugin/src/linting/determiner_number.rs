//! `FrenchDeterminerNumber`: a determiner and the word after it in different numbers: *les chat*,
//! *un chats*.
//!
//! Only words the dictionary has in one number, and after *le*, *la* and *les*, which may be
//! pronouns, only words that are no verb form as well (*je les porte*).

use harper_core::linting::{Lint, LintKind, Linter};
use harper_core::spell::Dictionary;
use harper_core::{Document, Span};

use super::common::{Tie, Word, like, lint, lint_words, replace};
use super::grammar::Form;
use crate::messages::MessageLanguage;

/// Singular determiners and the plural of each, if it has one.
const SINGULAR: &[(&str, Option<&str>)] = &[
    ("un", Some("des")),
    ("une", Some("des")),
    ("le", Some("les")),
    ("la", Some("les")),
    ("du", Some("des")),
    ("au", Some("aux")),
    ("ce", Some("ces")),
    ("cet", Some("ces")),
    ("cette", Some("ces")),
    ("mon", Some("mes")),
    ("ma", Some("mes")),
    ("ton", Some("tes")),
    ("ta", Some("tes")),
    ("son", Some("ses")),
    ("sa", Some("ses")),
    ("chaque", None),
];

const PLURAL: &[&str] = &[
    "les",
    "des",
    "aux",
    "ces",
    "mes",
    "tes",
    "ses",
    "nos",
    "vos",
    "plusieurs",
    "quelques",
];

/// Words that stay as they are after a plural determiner: *les tout premiers*, *les lundi et
/// mardi*, *des nouveau venus*.
const UNCHANGED: &[&str] = &[
    "arrière", "avant", "après", "cent", "contre", "demi", "dimanche", "extra", "jeudi", "lundi",
    "mardi", "mercredi", "mi", "mille", "minima", "maxima", "neuf", "même", "nouveau", "on",
    "quasi", "quelque", "samedi", "semi", "sous", "sud", "nord", "est", "ouest", "super", "tout",
    "un", "une", "vendredi",
];

pub struct FrenchDeterminerNumber<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> FrenchDeterminerNumber<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    /// `word` with each change of ending, if the dictionary has that in the other number.
    fn other_number(&self, word: &str, changes: &[(&str, &str)], plural: bool) -> Option<String> {
        changes.iter().find_map(|(from, to)| {
            let other = format!("{}{to}", word.strip_suffix(from)?);
            Form::of(&self.dictionary, &other)
                .is_some_and(|f| {
                    if plural {
                        f.is_only_plural()
                    } else {
                        f.is_only_singular()
                    }
                })
                .then_some(other)
        })
    }

    fn check(&self, words: &[Word], document: &Document) -> Option<Lint> {
        let (determiner, word) = (&words[0], &words[1]);
        if determiner.tie == Tie::Hyphen
            || determiner.hyphen_after
            || !determiner.elided.is_empty()
            || !word.follows()
            || !word.elided.is_empty()
            || word.capital
            || UNCHANGED.contains(&&*word.core)
        {
            return None;
        }
        let form = Form::of(&self.dictionary, &word.core)?;
        let maybe_pronoun = ["le", "la", "les"].contains(&&*determiner.core);
        if maybe_pronoun && form.is_verb() {
            return None;
        }
        let written = document.get_span_content(&determiner.span);
        let (french, english, fixes) = if PLURAL.contains(&&*determiner.core) {
            if !form.is_only_singular() || word.core.ends_with(['s', 'x', 'z']) {
                return None;
            }
            // `ses premier et sixième voyages`
            if words.get(2).is_some_and(|w| w.is_any(&["et", "ou"])) {
                return None;
            }
            let changes = [("al", "aux"), ("ail", "aux"), ("", "s"), ("", "x")];
            let plural = self.other_number(&word.core, &changes, true)?;
            (
                "pluriel",
                "plural",
                vec![format!("{} {plural}", determiner.core)],
            )
        } else {
            let (_, many) = SINGULAR.iter().find(|(d, _)| *d == determiner.core)?;
            if !form.is_only_plural() {
                return None;
            }
            let changes = [
                ("s", ""),
                ("eaux", "eau"),
                ("eux", "eu"),
                ("aux", "al"),
                ("aux", "ail"),
                ("oux", "ou"),
            ];
            let singular = self.other_number(&word.core, &changes, false)?;
            let fixes = std::iter::once(format!("{} {singular}", determiner.core))
                .chain(many.map(|many| format!("{many} {}", word.core)))
                .collect();
            ("singulier", "singular", fixes)
        };
        let message = match self.language {
            MessageLanguage::French => format!(
                "« {} » est au {french}, « {} » ne l'est pas.",
                determiner.core, word.core
            ),
            MessageLanguage::English => format!(
                "“{}” is {english} and “{}” is not.",
                determiner.core, word.core
            ),
        };
        Some(lint(
            Span::new(determiner.span.start, word.span.end),
            LintKind::Agreement,
            message,
            fixes.iter().map(|f| replace(&like(written, f))).collect(),
        ))
    }
}

impl<T: Dictionary> Linter for FrenchDeterminerNumber<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        lint_words(document, |words| {
            (1..words.len())
                .filter_map(|i| self.check(&words[i - 1..], document))
                .collect()
        })
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale un nom qui n'a pas le nombre de son déterminant : « les chat », « un chats ».",
            "Finds nouns that do not have the number of their determiner: “les chat”, “un chats”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::FrenchDeterminerNumber;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;
    use crate::spell::french_dictionary;

    #[test]
    fn numbers_that_differ() {
        for (wrong, right) in [
            ("Les chat dorment.", "Les chats dorment."),
            ("Il a des cheval.", "Il a des chevaux."),
            ("Mes ami sont là.", "Mes amis sont là."),
            ("Quelques minute plus tard.", "Quelques minutes plus tard."),
            ("J'ai un chats.", "J'ai un chat."),
            ("Chaque jours, il court.", "Chaque jour, il court."),
            ("Au bureaux du maire.", "Au bureau du maire."),
        ] {
            assert_fix(
                FrenchDeterminerNumber::new(french_dictionary(), MessageLanguage::French),
                wrong,
                right,
            );
        }
    }

    #[test]
    fn numbers_that_agree() {
        for text in [
            "Les chats et le chat, des bois et un bois, ces nez.",
            "Je les porte, il la regarde et tu les ferme.",
            "Les lundi et mardi, les tout premiers, les quelque cent personnes.",
            "Des sous-sols, des après-midi, les avant-postes, des on-dit.",
            "Il vient du Pays-Bas et des États-Unis.",
            "Un gros chien, un vieux loup, la voix.",
            "Au cours de la nuit, son fils, à la fois un sens et un fonds.",
            "Ses premier et sixième voyages, ses neuf amis, on les fait céder.",
        ] {
            assert_clean(
                FrenchDeterminerNumber::new(french_dictionary(), MessageLanguage::French),
                text,
            );
        }
    }
}
