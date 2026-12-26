//! `FrenchSubjectVerb`: a verb whose ending does not go with the pronoun before it: *tu mange*,
//! *je peut*, *il mangent*, *ils mange*.
//!
//! *leurs* before a verb is the pronoun *leur*: *je leurs parle*.
//!
//! Only *je*, *tu*, *il*, *elle*, *on*, *ils* and *elles*: *nous* and *vous* are often objects
//! (*il nous donne*), and a noun may stand far from its verb.

use harper_core::Document;
use harper_core::linting::{Lint, LintKind, Linter};
use harper_core::spell::Dictionary;

use super::common::{Tie, Word, lint, lint_words, replace};
use super::grammar::{BE, Form, HAVE};
use crate::messages::MessageLanguage;

/// Words that stand between the subject and its verb.
const BETWEEN: &[&str] = &[
    "ne", "se", "me", "te", "y", "en", "lui", "leur", "le", "la", "les",
];

/// *elle* and *elles* after these are no subject: *avec elle*.
const PREPOSITIONS: &[&str] = &[
    "à",
    "après",
    "avant",
    "avec",
    "chez",
    "comme",
    "contre",
    "d",
    "dans",
    "de",
    "derrière",
    "devant",
    "en",
    "entre",
    "envers",
    "et",
    "malgré",
    "ni",
    "ou",
    "par",
    "parmi",
    "pour",
    "que",
    "qu",
    "sans",
    "sauf",
    "selon",
    "sous",
    "sur",
    "vers",
];

/// Verb forms that are far more often another word.
const NO_VERBS: &[&str] = &["puis", "plus", "pis", "tus", "lors", "sous"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Person {
    First,
    Second,
    Third,
    ThirdPlural,
}

impl Person {
    fn of(pronoun: &str) -> Option<Self> {
        Some(match pronoun {
            "je" => Self::First,
            "tu" => Self::Second,
            "il" | "elle" | "on" => Self::Third,
            "ils" | "elles" => Self::ThirdPlural,
            _ => return None,
        })
    }
}

/// Changes of the ending that lead from one person to another, likeliest first.
const CHANGES: &[(&str, &str)] = &[
    ("suis", "est"),
    ("es", "est"),
    ("est", "es"),
    ("est", "suis"),
    ("es", "suis"),
    ("est", "sont"),
    ("sont", "est"),
    ("suis", "es"),
    ("a", "as"),
    ("a", "ai"),
    ("as", "ai"),
    ("ai", "as"),
    ("ai", "a"),
    ("as", "a"),
    ("ont", "a"),
    ("a", "ont"),
    ("vais", "va"),
    ("va", "vais"),
    ("vas", "vais"),
    ("vais", "vas"),
    ("va", "vont"),
    ("vont", "va"),
    ("fait", "font"),
    ("font", "fait"),
    ("", "s"),
    ("", "x"),
    ("s", "t"),
    ("x", "t"),
    ("t", "s"),
    ("t", "x"),
    ("s", ""),
    ("", "nt"),
    ("nt", ""),
    ("ait", "aient"),
    ("aient", "ait"),
    ("ais", "aient"),
    ("s", "nt"),
    ("era", "eront"),
    ("ra", "ront"),
    ("eront", "era"),
    ("ront", "ra"),
    ("it", "issent"),
    ("issent", "it"),
    ("t", "ent"),
    ("ent", "t"),
    ("eut", "euvent"),
    ("euvent", "eut"),
    ("eut", "eulent"),
    ("eulent", "eut"),
    ("oit", "oivent"),
    ("oivent", "oit"),
    ("ient", "iennent"),
    ("iennent", "ient"),
    ("d", "nent"),
    ("nent", "d"),
    ("d", "dent"),
    ("dent", "d"),
    ("t", "tent"),
    ("tent", "t"),
    ("it", "isent"),
    ("isent", "it"),
    ("ert", "ervent"),
    ("ervent", "ert"),
];

pub struct FrenchSubjectVerb<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> FrenchSubjectVerb<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn form(&self, word: &str) -> Option<Form> {
        Form::of(&self.dictionary, word)
    }

    /// Is `verb`, a third person, plural? They end in *-nt*, as *vient* and *sent* do.
    fn is_plural(&self, verb: &str) -> bool {
        verb.ends_with("nt")
            && (verb.ends_with("ont")
                || verb.strip_suffix("nt").is_some_and(|stem| {
                    // `mangent` and `mange`; `finissent` and `finisse`; `mangèrent`.
                    stem.ends_with("èr")
                        || stem.ends_with("ai")
                        || self
                            .form(stem)
                            .is_some_and(|f| f.is_first() || f.is_third())
                        || self
                            .form(&format!("{stem}s"))
                            .is_some_and(|f| f.is_second())
                }))
    }

    /// *il convient* of *convenir*, next to *ils convient* of *convier*; *pressent* likewise.
    fn is_singular_too(&self, verb: &str) -> bool {
        [("ient", "enir"), ("ent", "entir")]
            .iter()
            .any(|(from, to)| {
                verb.strip_suffix(from)
                    .and_then(|stem| self.form(&format!("{stem}{to}")))
                    .is_some_and(|f| f.is_infinitive())
            })
    }

    fn goes_with(&self, person: Person, verb: &str) -> bool {
        let Some(form) = self.form(verb) else {
            return false;
        };
        match person {
            Person::First => form.is_first(),
            Person::Second => form.is_second(),
            Person::Third => {
                form.is_third() && (!self.is_plural(verb) || self.is_singular_too(verb))
            }
            Person::ThirdPlural => form.is_third() && self.is_plural(verb),
        }
    }

    fn check(&self, words: &[Word], i: usize) -> Option<Lint> {
        let subject = &words[i];
        let mut rest = words[i + 1..].iter();
        let verb = loop {
            let next = rest.next()?;
            if next.tie != Tie::Space {
                return None;
            }
            // `j'y`, `n'en`, `l'y`: elided words and pronouns before the verb.
            let is_pronoun = BETWEEN.contains(&&*next.core) && !next.capital;
            if !is_pronoun {
                break next;
            }
        };
        if !subject.stands_alone() || verb.hyphen_after || verb.capital {
            return None;
        }
        let person = Person::of(&subject.core)?;
        let previous = i.checked_sub(1).map(|p| &words[p]);
        if subject.core.starts_with("elle")
            && (PREPOSITIONS.contains(&&*subject.elided)
                || previous.is_some_and(|w| PREPOSITIONS.contains(&&*w.core)))
        {
            return None;
        }

        let is_finite = |f: &Form| f.is_first() || f.is_second() || f.is_third();
        let form = self.form(&verb.core)?;
        let finite = is_finite(&form);
        // `as tu fait`, `peut il dit on`: the verb came first, without its hyphen.
        let inverted = previous.is_some_and(|w| {
            subject.tie == Tie::Space
                && subject.elided.is_empty()
                && (HAVE.contains(&&*w.core)
                    || BE.contains(&&*w.core)
                    || self
                        .form(&w.core)
                        .is_some_and(|f| is_finite(&f) && !f.is_noun()))
        });
        if verb.is("leurs") && !inverted {
            let spoken_to = rest.next().filter(|w| w.follows())?;
            return self.form(&spoken_to.core).filter(is_finite).map(|_| {
                let message = self.language.pick(
                    "Devant un verbe, le pronom « leur » est invariable.",
                    "Before a verb the pronoun is “leur”, without an s.",
                );
                lint(
                    verb.core_span(),
                    LintKind::Agreement,
                    message.to_owned(),
                    vec![replace("leur")],
                )
            });
        }
        if !finite
            || self.goes_with(person, &verb.core)
            || NO_VERBS.contains(&&*verb.core)
            || inverted
        {
            return None;
        }
        let fixes: Vec<String> = CHANGES
            .iter()
            .filter_map(|(from, to)| Some(format!("{}{to}", verb.core.strip_suffix(from)?)))
            .filter(|fixed| self.goes_with(person, fixed))
            .collect();
        let fixed = fixes.first()?;
        let message = match self.language {
            MessageLanguage::French => {
                format!(
                    "Le verbe s'accorde avec « {} » : « {fixed} ».",
                    subject.core
                )
            }
            MessageLanguage::English => {
                format!("The verb has to agree with “{}”: “{fixed}”.", subject.core)
            }
        };
        Some(lint(
            verb.core_span(),
            LintKind::Agreement,
            message,
            vec![replace(fixed)],
        ))
    }
}

impl<T: Dictionary> Linter for FrenchSubjectVerb<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        lint_words(document, |words| {
            (0..words.len())
                .filter_map(|i| self.check(words, i))
                .collect()
        })
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale un verbe qui ne s'accorde pas avec le pronom qui le précède : « tu mange », « ils mange ».",
            "Finds verbs that do not agree with the pronoun before them: “tu mange”, “ils mange”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::FrenchSubjectVerb;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;
    use crate::spell::french_dictionary;

    #[test]
    fn verbs_that_do_not_agree() {
        for (wrong, right) in [
            ("Tu mange trop vite.", "Tu manges trop vite."),
            ("Je sais que tu peut venir.", "Je sais que tu peux venir."),
            ("Tu a raison.", "Tu as raison."),
            ("Tu ne va pas bien.", "Tu ne vas pas bien."),
            ("Je peut venir.", "Je peux venir."),
            ("Je manges du pain.", "Je mange du pain."),
            ("Je doit partir.", "Je dois partir."),
            ("Il mangent du pain.", "Il mange du pain."),
            ("Il peux venir.", "Il peut venir."),
            ("On fais du vélo.", "On fait du vélo."),
            ("Ils mange du pain.", "Ils mangent du pain."),
            ("Ils était là.", "Ils étaient là."),
            ("Ils n'a pas compris.", "Ils n'ont pas compris."),
            ("Elles finit le travail.", "Elles finissent le travail."),
            ("Ils se trompe.", "Ils se trompent."),
            ("Je leurs parle souvent.", "Je leur parle souvent."),
        ] {
            assert_fix(
                FrenchSubjectVerb::new(french_dictionary(), MessageLanguage::French),
                wrong,
                right,
            );
        }
    }

    #[test]
    fn verbs_that_agree() {
        for text in [
            "Tu manges, je mange, il mange, ils mangent et elles finissent.",
            "Il vient, il sent, il tient et il convient de le dire.",
            "Que veux-tu manger ? As tu fait tes devoirs ?",
            "Je les mange, tu le peux, il en a et ils y vont.",
            "Je pense à elle depuis hier. Avec elles tout va bien.",
            "Ils mangèrent, ils mangeraient, ils firent et ils ont eu.",
            "Dit-il cela ? Dis-je, il faut qu'il fasse et qu'ils fassent.",
            "Tu dis que je t'aime et qu'il l'a vu.",
            "Je veux qu'il se repente. Il ment.",
            "Où écoulent-ils leurs produits ? Ils aiment leurs enfants.",
        ] {
            assert_clean(
                FrenchSubjectVerb::new(french_dictionary(), MessageLanguage::French),
                text,
            );
        }
    }
}
