//! French linters.

pub mod accents;
mod common;
pub mod determiner_number;
pub mod elision;
mod grammar;
pub mod hyphen;
pub mod repeated_word;
pub mod sentence_start;
pub mod si_conditional;
pub mod spacing;
pub mod spell_check;
pub mod subject_verb;
pub mod verb_form;
pub mod weir_rules;

use std::sync::Arc;

use harper_core::linting::LintGroup;
use harper_core::spell::Dictionary;

use crate::messages::MessageLanguage;

/// Every French linter, all enabled, checking words against `dictionary` and writing its
/// messages in `language`.
pub fn new_curated_french(
    dictionary: Arc<impl Dictionary + 'static>,
    language: MessageLanguage,
) -> LintGroup {
    let mut group = LintGroup::empty();
    group.merge_from(weir_rules::lint_group(language));
    group.add(
        "FrenchSpellCheck",
        spell_check::FrenchSpellCheck::new(dictionary.clone(), language),
    );
    group.add(
        "FrenchVerbForm",
        verb_form::FrenchVerbForm::new(dictionary.clone(), language),
    );
    group.add(
        "FrenchSubjectVerb",
        subject_verb::FrenchSubjectVerb::new(dictionary.clone(), language),
    );
    group.add(
        "FrenchDeterminerNumber",
        determiner_number::FrenchDeterminerNumber::new(dictionary.clone(), language),
    );
    group.add(
        "FrenchElision",
        elision::FrenchElision::new(dictionary.clone(), language),
    );
    group.add(
        "FrenchHyphen",
        hyphen::FrenchHyphen::new(dictionary.clone(), language),
    );
    group.add(
        "FrenchSiConditional",
        si_conditional::FrenchSiConditional::new(dictionary.clone(), language),
    );
    group.add(
        "FrenchSentenceStart",
        sentence_start::FrenchSentenceStart::new(dictionary.clone(), language),
    );
    group.add("FrenchAccent", accents::FrenchAccent::new(language));
    group.add(
        "FrenchRepeatedWord",
        repeated_word::FrenchRepeatedWord::new(language),
    );
    group.add("FrenchSpacing", spacing::FrenchSpacing::new(language));
    group.add("FrenchNumberUnit", spacing::FrenchNumberUnit::new(language));
    group.set_all_rules_to(Some(true));
    group
}

/// The themes the rules are listed under in a host's settings: `(label, description, rules)`.
/// French, because the host asks for them before it says which language its interface uses.
pub const RULE_GROUPS: &[(&str, &str, &[&str])] = &[
    (
        "Orthographe",
        "Mots qui ne figurent pas dans le dictionnaire.",
        &["FrenchSpellCheck"],
    ),
    (
        "Grammaire",
        "Formes des verbes, accords, élisions et mots que l'on confond.",
        &[
            "FrenchVerbForm",
            "FrenchSubjectVerb",
            "FrenchDeterminerNumber",
            "FrenchElision",
            "FrenchAccent",
            "FrenchSiConditional",
            "IlSEst",
            "AEte",
            "CaVa",
            "TousLesJours",
            "ToutLeMonde",
            "UneEspeceDe",
        ],
    ),
    (
        "Expressions",
        "Expressions souvent déformées et pléonasmes.",
        &[
            "AuJourDAujourdhui",
            "EnTantQue",
            "Pire",
            "QuelQueSoit",
            "QuelsQueSoient",
            "SoiDisant",
            "VoireMeme",
        ],
    ),
    (
        "Typographie",
        "Espaces, traits d'union, répétitions, unités et majuscule au début de la phrase.",
        &[
            "FrenchSpacing",
            "FrenchNumberUnit",
            "FrenchHyphen",
            "FrenchRepeatedWord",
            "FrenchSentenceStart",
        ],
    ),
];

/// The names the rules are listed under in a host's settings, `(rule, label)`.
pub const RULE_LABELS: &[(&str, &str)] = &[
    ("FrenchSpellCheck", "Orthographe"),
    ("FrenchVerbForm", "Infinitif ou participe (« j'ai manger »)"),
    ("FrenchSubjectVerb", "Accord du verbe avec le pronom"),
    (
        "FrenchDeterminerNumber",
        "Singulier et pluriel après un déterminant",
    ),
    ("FrenchElision", "Élision (« l'homme », « s'il »)"),
    ("FrenchAccent", "« a » ou « à », « ou » ou « où »"),
    ("FrenchSiConditional", "Pas de conditionnel après « si »"),
    ("IlSEst", "« il s'est » au lieu de « il c'est »"),
    ("AEte", "« a été » au lieu de « a était »"),
    ("CaVa", "« ça va » au lieu de « sa va »"),
    ("TousLesJours", "« tous les jours »"),
    ("ToutLeMonde", "« tout le monde »"),
    ("UneEspeceDe", "« une espèce de »"),
    ("AuJourDAujourdhui", "« au jour d'aujourd'hui »"),
    ("EnTantQue", "« en tant que »"),
    ("Pire", "« pire » au lieu de « plus pire »"),
    ("QuelQueSoit", "« quel que soit »"),
    ("QuelsQueSoient", "« quels que soient »"),
    ("SoiDisant", "« soi-disant »"),
    ("VoireMeme", "« voire même »"),
    (
        "FrenchSpacing",
        "Espaces entre les mots et autour des virgules",
    ),
    ("FrenchNumberUnit", "Espace entre un nombre et son unité"),
    ("FrenchHyphen", "Traits d'union oubliés"),
    ("FrenchRepeatedWord", "Mots répétés"),
    ("FrenchSentenceStart", "Majuscule au début de la phrase"),
];

#[cfg(test)]
mod testing {
    use harper_core::Document;
    use harper_core::linting::{Lint, Linter};

    use crate::parsers::PlainFrench;
    use crate::spell::french_dictionary;

    pub fn lints(mut rule: impl Linter, text: &str) -> (Document, Vec<Lint>) {
        let document = Document::new(text, &PlainFrench, &*french_dictionary());
        let lints = rule.lint(&document);
        (document, lints)
    }

    /// Applying the first suggestion of every lint in `text` gives `expected`.
    #[track_caller]
    pub fn assert_fix(rule: impl Linter, text: &str, expected: &str) {
        let (_, mut lints) = lints(rule, text);
        assert!(!lints.is_empty(), "nothing found in: {text}");
        lints.sort_by_key(|l| std::cmp::Reverse(l.span.start));
        let mut fixed: Vec<char> = text.chars().collect();
        for lint in &lints {
            lint.suggestions[0].apply(lint.span, &mut fixed);
        }
        assert_eq!(fixed.iter().collect::<String>(), expected);
    }

    #[track_caller]
    pub fn assert_clean(rule: impl Linter, text: &str) {
        let messages: Vec<String> = lints(rule, text).1.into_iter().map(|l| l.message).collect();
        assert!(messages.is_empty(), "{text}: {messages:?}");
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{RULE_GROUPS, RULE_LABELS, new_curated_french};
    use crate::messages::MessageLanguage;
    use crate::spell::french_dictionary;

    #[test]
    fn every_rule_has_one_group_one_label_and_a_description() {
        for language in [MessageLanguage::French, MessageLanguage::English] {
            let group = new_curated_french(french_dictionary(), language);
            let rules: BTreeSet<&str> = group.iter_keys().collect();
            let grouped: Vec<&str> = RULE_GROUPS.iter().flat_map(|g| g.2).copied().collect();
            assert_eq!(grouped.len(), rules.len());
            assert_eq!(grouped.into_iter().collect::<BTreeSet<_>>(), rules);
            assert_eq!(RULE_LABELS.len(), rules.len());
            assert_eq!(
                RULE_LABELS.iter().map(|l| l.0).collect::<BTreeSet<_>>(),
                rules
            );
            assert!(group.all_descriptions().values().all(|d| !d.is_empty()));
        }
    }
}
