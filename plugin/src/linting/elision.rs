//! `FrenchElision`: a vowel that should give way to an apostrophe (*le homme* → *l'homme*, *si
//! il* → *s'il*), *ma*, *ce* before a vowel (*ma amie* → *mon amie*, *ce homme* → *cet homme*), and
//! an apostrophe before an h that does not allow one (*l'haricot* → *le haricot*).

use harper_core::linting::{Lint, LintKind, Linter};
use harper_core::spell::Dictionary;
use harper_core::{Document, Span};

use super::common::{Tie, Word, like, lint, lint_words, replace};
use super::grammar::Form;
use crate::messages::MessageLanguage;
use crate::spell::elision::{is_vowel_or_h, may_precede};

/// Words that lose their vowel, and what is left.
const ELIDED: &[(&str, &str)] = &[
    ("le", "l"),
    ("la", "l"),
    ("de", "d"),
    ("je", "j"),
    ("me", "m"),
    ("te", "t"),
    ("se", "s"),
    ("ne", "n"),
    ("que", "qu"),
    ("jusque", "jusqu"),
];

/// These lose it only before a few words.
const LONG: &[(&str, &str)] = &[
    ("lorsque", "lorsqu"),
    ("puisque", "puisqu"),
    ("quoique", "quoiqu"),
];
const AFTER_LONG: &[&str] = &["il", "ils", "elle", "elles", "on", "un", "une", "en"];

/// Before these nothing is elided, or not always: *le onze*, *le oui*, *de un à dix*.
const NEVER: &[&str] = &[
    "ah",
    "eh",
    "et",
    "euh",
    "hein",
    "oh",
    "onze",
    "onzième",
    "onzièmes",
    "ou",
    "ouate",
    "oui",
    "ouf",
    "ouille",
    "ouistiti",
    "ouistitis",
    "uhlan",
    "uhlans",
    "ululement",
    "ululer",
];
/// Nor these after *le*, *la* and *de*, where they start something else (*la une*, *de à*).
const NOT_AFTER_ARTICLES: &[&str] = &[
    "a", "à", "au", "aux", "e", "en", "h", "i", "o", "où", "u", "un", "une", "unième", "y",
];

/// How words with a mute h begin. The dictionary does not tell the two kinds of h apart, so
/// words that are not listed here are left alone.
const MUTE_H: &[&str] = &[
    "habi",
    "haleine",
    "hallucin",
    "hameçon",
    "harmoni",
    "hebdo",
    "héberg",
    "hectare",
    "hégémoni",
    "hélicopt",
    "hémisph",
    "hépati",
    "herbe",
    "hérédi",
    "hérit",
    "hésit",
    "heure",
    "hier",
    "hiron",
    "histoire",
    "histori",
    "hiver",
    "hommage",
    "homme",
    "homo",
    "honnête",
    "honneur",
    "honor",
    "hôpita",
    "horaire",
    "horizon",
    "horloge",
    "horreur",
    "horrible",
    "hospitali",
    "hostil",
    "hôte",
    "huil",
    "huître",
    "humain",
    "humanit",
    "humeur",
    "humid",
    "humour",
    "hydr",
    "hygiène",
    "hymne",
    "hyper",
    "hypo",
    "hystér",
];

/// Nouns with an h that is not mute, and their article.
const ASPIRATED: &[(&str, &str)] = &[
    ("hache", "la"),
    ("haine", "la"),
    ("hall", "le"),
    ("halte", "la"),
    ("hamburger", "le"),
    ("hamster", "le"),
    ("hanche", "la"),
    ("handicap", "le"),
    ("hangar", "le"),
    ("harcèlement", "le"),
    ("haricot", "le"),
    ("harpe", "la"),
    ("hasard", "le"),
    ("hausse", "la"),
    ("hauteur", "la"),
    ("hérisson", "le"),
    ("héros", "le"),
    ("hibou", "le"),
    ("hiérarchie", "la"),
    ("hockey", "le"),
    ("homard", "le"),
    ("honte", "la"),
];

pub struct FrenchElision<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> FrenchElision<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn check(&self, words: &[Word], i: usize, document: &Document) -> Option<Lint> {
        let (short, word) = (&words[i - 1], &words[i]);
        let is_first = i == 1 || short.tie == Tie::Break;
        if !short.stands_alone()
            || !short.elided.is_empty()
            || word.tie != Tie::Space
            || !word.elided.is_empty()
            || word.capital
            // `Make Me est une chanson`
            || (short.capital && !is_first)
        {
            return None;
        }
        let written = document.get_span_content(&short.span);
        let next: String = document
            .get_span_content(&word.span)
            .iter()
            .collect::<String>();
        let fixed: Vec<String> = match &*short.core {
            "si" if matches!(&*word.core, "il" | "ils") => vec![format!("s'{next}")],
            "ce" if matches!(&*word.core, "est" | "était" | "étaient") => {
                vec![format!("c'{next}")]
            }
            "ce" if self.is_noun_after_a_vowel(word) => {
                vec![format!("cet {next}"), format!("cette {next}")]
            }
            "ma" | "ta" | "sa" if self.is_noun_after_a_vowel(word) => {
                vec![format!("{}on {next}", &short.core[..1])]
            }
            small => {
                let article = matches!(small, "le" | "la" | "de");
                let elided = ELIDED
                    .iter()
                    .find(|(whole, _)| *whole == small)
                    .or_else(|| {
                        LONG.iter()
                            .find(|(whole, _)| *whole == small)
                            .filter(|_| AFTER_LONG.contains(&&*word.core))
                    })?
                    .1;
                let letters: Vec<char> = elided.chars().collect();
                if !starts_with_a_vowel_sound(&word.core)
                    || (article && NOT_AFTER_ARTICLES.contains(&&*word.core))
                    || (word.core.chars().count() == 1 && !"aày".contains(&*word.core))
                    || !self.dictionary.contains_word_str(&word.core)
                    || !may_precede(&letters, &word.core)
                {
                    return None;
                }
                vec![format!("{elided}'{next}")]
            }
        };
        let fixed: Vec<String> = fixed.iter().map(|f| like(written, f)).collect();
        let message = match self.language {
            MessageLanguage::French => {
                format!("Devant une voyelle ou un h muet : « {} ».", fixed[0])
            }
            MessageLanguage::English => format!("Before a vowel or a mute h: “{}”.", fixed[0]),
        };
        Some(lint(
            Span::new(short.span.start, word.span.end),
            LintKind::Grammar,
            message,
            fixed.iter().map(|f| replace(f)).collect(),
        ))
    }

    fn is_noun_after_a_vowel(&self, word: &Word) -> bool {
        starts_with_a_vowel_sound(&word.core)
            && word.core.chars().count() > 2
            && Form::of(&self.dictionary, &word.core)
                .is_some_and(|f| f.is_only_singular() && !f.is_verb())
            && !["avant", "après", "entre", "outre"].contains(&&*word.core)
    }

    /// `l'haricot`
    fn check_aspirated(&self, word: &Word, document: &Document) -> Option<Lint> {
        let (_, article) = ASPIRATED.iter().find(|(noun, _)| *noun == word.core)?;
        let whole = match &*word.elided {
            "l" => article,
            "d" => "de",
            "qu" => "que",
            _ => return None,
        };
        let written = document.get_span_content(&word.span);
        let fixed = like(written, &format!("{whole} {}", word.core));
        let message = match self.language {
            MessageLanguage::French => format!("Pas d'élision devant un h aspiré : « {fixed} »."),
            MessageLanguage::English => format!("This h allows no elision: “{fixed}”."),
        };
        Some(lint(
            word.span,
            LintKind::Grammar,
            message,
            vec![replace(&fixed)],
        ))
    }
}

fn starts_with_a_vowel_sound(word: &str) -> bool {
    if NEVER.contains(&word) {
        return false;
    }
    match word.chars().next() {
        Some('h') => MUTE_H.iter().any(|h| word.starts_with(h)),
        // `le yaourt`, `le yoga`, but `d'y` and `d'yeux`.
        Some('y') => matches!(word, "y" | "yeux"),
        Some(c) => is_vowel_or_h(c),
        None => false,
    }
}

impl<T: Dictionary> Linter for FrenchElision<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        lint_words(document, |words| {
            let missing = (1..words.len()).filter_map(|i| self.check(words, i, document));
            let superfluous = words
                .iter()
                .filter_map(|word| self.check_aspirated(word, document));
            missing.chain(superfluous).collect()
        })
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale une élision oubliée ou de trop : « le homme », « si il », « ma amie », « l'haricot ».",
            "Finds an elision that is missing or should not be there: “le homme”, “si il”, “ma amie”, “l'haricot”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::FrenchElision;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;
    use crate::spell::french_dictionary;

    #[test]
    fn missing_and_superfluous() {
        for (wrong, right) in [
            ("Le homme est là.", "L'homme est là."),
            ("Il va à la école.", "Il va à l'école."),
            ("Un verre de eau.", "Un verre d'eau."),
            ("Je aime le café.", "J'aime le café."),
            ("Il ne est pas là.", "Il n'est pas là."),
            ("Je crois que il dort.", "Je crois qu'il dort."),
            ("Dis-moi si il vient.", "Dis-moi s'il vient."),
            (
                "Lorsque elle arrive, il part.",
                "Lorsqu'elle arrive, il part.",
            ),
            ("Ce est vrai.", "C'est vrai."),
            ("Ma amie est là.", "Mon amie est là."),
            ("Ce homme est grand.", "Cet homme est grand."),
            ("Il reste jusque à midi.", "Il reste jusqu'à midi."),
            ("L'haricot est vert.", "Le haricot est vert."),
            ("Un manque d'hauteur.", "Un manque de hauteur."),
        ] {
            assert_fix(
                FrenchElision::new(french_dictionary(), MessageLanguage::French),
                wrong,
                right,
            );
        }
    }

    #[test]
    fn nothing_to_elide() {
        for text in [
            "Le onze mai, le oui, la une et de un à dix.",
            "Le haricot, le héros, la hauteur et le yaourt.",
            "Donne-le à Paul. Est-ce un ami ? Puis-je entrer ?",
            "Si elle vient, si on part, si un ami passe.",
            "Ce avec quoi il écrit, ce à quoi je pense, ce en quoi il croit.",
            "Le « homme » et la, enfin, école.",
            "Sa a été oublié. Je pense que oui et que Emma dort.",
            "L'heure, l'hôtel, l'héroïne.",
        ] {
            assert_clean(
                FrenchElision::new(french_dictionary(), MessageLanguage::French),
                text,
            );
        }
    }
}
