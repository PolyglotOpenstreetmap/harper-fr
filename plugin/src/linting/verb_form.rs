//! `FrenchVerbForm`: *manger*, *mangé* and *mangez* sound the same, and so do *du* and *dû*.
//!
//! - after *avoir* a participle: *j'ai manger* → *j'ai mangé*;
//! - after *être* with its subject or a reflexive pronoun too: *elle est aller*, *il s'est tromper*;
//! - after *pour*, *sans* and verbs such as *pouvoir* an infinitive: *pour mangé*, *il va mangez*;
//! - *il a du partir* → *il a dû partir*.

use harper_core::linting::{Lint, LintKind, Linter};
use harper_core::spell::Dictionary;
use harper_core::{Document, Span};

use super::common::{Tie, Word, lint, lint_words, replace};
use super::grammar::{BE, Form, HAVE};
use crate::messages::MessageLanguage;

/// What may stand between *avoir* and the participle.
const ADVERBS: &[&str] = &[
    "pas", "jamais", "déjà", "toujours", "bien", "trop", "beaucoup",
];

/// Prepositions an infinitive follows, never a participle.
const PREPOSITIONS: &[&str] = &["pour", "sans"];

/// Verbs an infinitive follows. Not *vouloir* and *falloir*: *je le veux salé*.
const MODALS: &[&str] = &[
    "vais",
    "vas",
    "va",
    "allons",
    "allez",
    "vont",
    "allais",
    "allait",
    "allaient",
    "peux",
    "peut",
    "pouvons",
    "pouvez",
    "peuvent",
    "pouvais",
    "pouvait",
    "pouvaient",
    "pourra",
    "pourrait",
    "dois",
    "doit",
    "devons",
    "devez",
    "doivent",
    "devait",
    "devaient",
    "devrait",
    "devraient",
];

/// Infinitives that are nouns too, but not after *a du*.
const VERBS_AFTER_DU: &[&str] = &["être", "avoir"];

pub struct FrenchVerbForm<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> FrenchVerbForm<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn form(&self, word: &str) -> Option<Form> {
        Form::of(&self.dictionary, word)
    }

    /// The participle of an infinitive in *-er*: *mangé* for *manger*.
    fn participle_of(&self, word: &Word) -> Option<String> {
        let stem = word.core.strip_suffix("er")?;
        let participle = format!("{stem}é");
        (self.form(&word.core)?.is_infinitive() && self.form(&participle)?.is_participle())
            .then_some(participle)
    }

    /// The infinitive of a form in *-é* or *-ez* that is nothing but that.
    fn infinitive_of(&self, word: &Word) -> Option<String> {
        let stem = ["é", "ez"]
            .iter()
            .find_map(|end| word.core.strip_suffix(end))?;
        let infinitive = format!("{stem}er");
        let form = self.form(&word.core)?;
        (form.is_verb() && !form.is_noun() && self.form(&infinitive)?.is_infinitive())
            .then_some(infinitive)
    }

    fn check(&self, words: &[Word], i: usize) -> Option<Lint> {
        let (before, word) = (&words[..i], &words[i]);
        if !word.follows() || !word.elided.is_empty() || word.capital {
            return None;
        }
        let previous = before.last()?;
        if previous.hyphen_after {
            return None;
        }

        // `a du partir`
        if let [.., have, du] = before
            && du.is("du")
            && du.follows()
            && HAVE.contains(&&*have.core)
            && have.tie != Tie::Hyphen
            && self
                .form(&word.core)
                .is_some_and(|f| f.is_infinitive() && !f.is_noun())
                | VERBS_AFTER_DU.contains(&&*word.core)
        {
            return Some(self.lint(
                du.span,
                &["dû"],
                "Participe passé de « devoir » : « dû ».",
                "The participle of “devoir” is “dû”.",
            ));
        }

        if let Some(participle) = self.participle_of(word) {
            let auxiliary = match before {
                [.., have, adverb] if adverb.is_any(ADVERBS) && adverb.follows() => have,
                _ => previous,
            };
            if HAVE.contains(&&*auxiliary.core)
                && !auxiliary.capital
                && auxiliary.tie != Tie::Hyphen
                && !auxiliary.hyphen_after
            {
                // `une pomme a manger` lacks an accent instead.
                if previous.is("a") && !before.iter().rev().nth(1).is_some_and(is_subject) {
                    return Some(self.lint(
                        Span::new(previous.span.start, word.span.end),
                        &[&format!("a {participle}"), &format!("à {}", word.core)],
                        "Après « avoir », le participe passé ; après « à », l'infinitif.",
                        "“Avoir” takes a past participle, “à” an infinitive.",
                    ));
                }
                return Some(self.lint(
                    word.span,
                    &[&participle],
                    &format!("Après « avoir », le participe passé : « {participle} »."),
                    &format!("“Avoir” takes a past participle: “{participle}”."),
                ));
            }
            if BE.contains(&&*previous.core)
                && let Some(endings) = agreement(before)
            {
                let forms: Vec<String> = endings
                    .iter()
                    .map(|ending| format!("{participle}{ending}"))
                    .collect();
                let forms: Vec<&str> = forms.iter().map(String::as_str).collect();
                return Some(self.lint(
                    word.span,
                    &forms,
                    &format!("Après « être », le participe passé : « {} ».", forms[0]),
                    &format!("“Être” takes a past participle: “{}”.", forms[0]),
                ));
            }
            return None;
        }

        let after_preposition = previous.is_any(PREPOSITIONS);
        let after_modal = MODALS.contains(&&*previous.core)
            && previous.tie != Tie::Hyphen
            // `je le peux`, `on la doit`
            && !before.iter().rev().nth(1).is_some_and(|w| w.is_any(&["le", "la", "les"]));
        // `il passe pour fatigué`, `on le tient pour acquis`
        let considered = previous.is("pour")
            && before.iter().any(|w| {
                ["pass", "tien", "ten", "pren", "pris", "laiss"]
                    .iter()
                    .any(|verb| w.core.starts_with(verb))
            });
        if (after_preposition && !considered) || after_modal {
            let infinitive = self.infinitive_of(word)?;
            return Some(self.lint(
                word.span,
                &[&infinitive],
                &format!(
                    "Après « {} », l'infinitif : « {infinitive} ».",
                    previous.core
                ),
                &format!("“{}” takes an infinitive: “{infinitive}”.", previous.core),
            ));
        }
        None
    }

    fn lint(&self, span: Span<char>, fixes: &[&str], french: &str, english: &str) -> Lint {
        lint(
            span,
            LintKind::Agreement,
            self.language.pick(french, english).to_owned(),
            fixes.iter().map(|f| replace(f)).collect(),
        )
    }
}

fn is_subject(word: &Word) -> bool {
    ["il", "elle", "on", "qui", "ça", "cela"].contains(&&*word.core)
}

/// `before` ends with a form of *être*. The endings its participle can have, if the subject or a
/// reflexive pronoun stands right before it and goes with that form.
fn agreement(before: &[Word]) -> Option<&'static [&'static str]> {
    const ONE: &[&str] = &["", "e"];
    const MANY: &[&str] = &["s", "es"];
    let (be, rest) = before.split_last()?;
    if be.tie == Tie::Hyphen {
        return None;
    }
    let subject = match &*be.elided {
        "s" => return Some(ONE),
        "m" | "t" => return Some(ONE),
        "" | "n" if be.tie == Tie::Space => rest.last()?,
        _ => return None,
    };
    // `ne` between them.
    let subject = if subject.is("ne") {
        rest.iter().rev().nth(1)?
    } else {
        subject
    };
    if subject.tie == Tie::Hyphen {
        return None;
    }
    match (&*subject.core, &*be.core) {
        ("je", "suis" | "étais" | "serai" | "serais")
        | ("me", "suis" | "étais" | "serais")
        | ("tu" | "te", "es" | "étais" | "serais") => Some(ONE),
        ("il" | "on" | "se", "est" | "était" | "sera" | "serait") => Some(ONE),
        ("elle", "est" | "était" | "sera" | "serait") => Some(&["e"]),
        ("nous", "sommes" | "étions" | "serions") => Some(MANY),
        ("vous", "êtes" | "étiez" | "seriez") => Some(&["", "e", "s", "es"]),
        ("ils" | "se", "sont" | "étaient" | "seront" | "seraient") => Some(MANY),
        ("elles", "sont" | "étaient" | "seront" | "seraient") => Some(&["es"]),
        _ => None,
    }
}

impl<T: Dictionary> Linter for FrenchVerbForm<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        lint_words(document, |words| {
            (1..words.len())
                .filter_map(|i| self.check(words, i))
                .collect()
        })
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale la confusion entre l'infinitif et le participe : « j'ai manger », « pour mangé », « il a du partir ».",
            "Finds infinitives and participles that were mixed up: “j'ai manger”, “pour mangé”, “il a du partir”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::FrenchVerbForm;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;
    use crate::spell::french_dictionary;

    #[test]
    fn wrong_forms() {
        for (wrong, right) in [
            ("J'ai manger une pomme.", "J'ai mangé une pomme."),
            ("Il n'a pas parler hier.", "Il n'a pas parlé hier."),
            ("Elle a donner son avis.", "Elle a donné son avis."),
            ("Ils ont déjà commencer.", "Ils ont déjà commencé."),
            ("Elle est aller au marché.", "Elle est allée au marché."),
            ("Il s'est tromper de train.", "Il s'est trompé de train."),
            ("Je me suis coucher tard.", "Je me suis couché tard."),
            (
                "Ils ne sont pas venus, ils sont rester ici.",
                "Ils ne sont pas venus, ils sont restés ici.",
            ),
            ("Il faut payer pour mangé.", "Il faut payer pour manger."),
            ("Il est parti sans payez.", "Il est parti sans payer."),
            ("On va mangé.", "On va manger."),
            ("Vous pouvez entrez.", "Vous pouvez entrer."),
            ("Il a du partir.", "Il a dû partir."),
            ("Elle a du être malade.", "Elle a dû être malade."),
        ] {
            assert_fix(
                FrenchVerbForm::new(french_dictionary(), MessageLanguage::French),
                wrong,
                right,
            );
        }
    }

    #[test]
    fn right_forms() {
        for text in [
            "J'ai mangé une pomme et il a à manger.",
            "Avez-vous à manger ? L'essentiel est de participer.",
            "Le but est d'aider et non de juger.",
            "Il a du mal à parler et du pain.",
            "Son but est gagner du temps.",
            "Je le veux salé, il le faut grillé.",
            "Il passe pour fatigué.",
            "Je vais bien. Il va à pied.",
            "On a fait manger les enfants.",
            "Il peut être mangé froid.",
            "Vous allez chez lui sans assez de temps.",
        ] {
            assert_clean(
                FrenchVerbForm::new(french_dictionary(), MessageLanguage::French),
                text,
            );
        }
    }
}
