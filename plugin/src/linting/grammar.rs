//! What the dictionary says about a form.
//!
//! `fr.aff` has no grammar in words, but `scripts/build_data.py` reads some out of the elisions
//! each form allows, and stores the French persons in the fields Harper has for English verb
//! forms.

use harper_core::DictWordMetadata;
use harper_core::VerbFormFlags;
use harper_core::spell::Dictionary;

const INFINITIVE: VerbFormFlags = VerbFormFlags::LEMMA;
const PARTICIPLE: VerbFormFlags = VerbFormFlags::PAST_PARTICIPLE;
const FIRST: VerbFormFlags = VerbFormFlags::PAST;
const SECOND: VerbFormFlags = VerbFormFlags::PRETERITE;
const THIRD: VerbFormFlags = VerbFormFlags::THIRD_PERSON_SINGULAR;

/// What a form can be; often more than one thing.
pub struct Form {
    data: DictWordMetadata,
    /// The first person in *-e* is the third as well (*mange*), the one in *-s* or *-x* the
    /// second (*finis*, *peux*). The dictionary says only that they are the first.
    also_third: bool,
    also_second: bool,
    /// *va* and *allait* have no *s'* before them, by which the dictionary tells the third person.
    /// They count as second there, but only forms in *-s* and *-x* are.
    not_second: bool,
}

impl Form {
    /// Look up `word`, in lowercase. `None` if the dictionary does not have it.
    pub fn of(dictionary: &impl Dictionary, word: &str) -> Option<Self> {
        let chars: Vec<char> = word.chars().collect();
        dictionary.get_word_metadata(&chars).map(|m| Self {
            data: m.into_owned(),
            also_third: word.ends_with('e') && word != "aie",
            also_second: word.ends_with(['s', 'x']) && word != "vais",
            not_second: !word.ends_with(['s', 'x']),
        })
    }

    fn has(&self, form: VerbFormFlags) -> bool {
        self.data
            .verb
            .and_then(|v| v.verb_forms)
            .is_some_and(|f| f.contains(form))
    }

    pub fn is_infinitive(&self) -> bool {
        self.has(INFINITIVE)
    }

    pub fn is_participle(&self) -> bool {
        self.has(PARTICIPLE)
    }

    /// Goes with *je*.
    pub fn is_first(&self) -> bool {
        self.has(FIRST)
    }

    /// Goes with *tu*.
    pub fn is_second(&self) -> bool {
        (self.has(SECOND) && !self.not_second) || (self.also_second && self.has(FIRST))
    }

    /// Goes with *il* or *ils*.
    pub fn is_third(&self) -> bool {
        self.has(THIRD)
            || (self.not_second && self.has(SECOND))
            || (self.also_third && self.has(FIRST))
    }

    pub fn is_verb(&self) -> bool {
        self.data.verb.is_some()
    }

    /// Is it a noun or an adjective?
    pub fn is_noun(&self) -> bool {
        self.data.noun.is_some()
    }

    /// A noun or adjective in the singular, and in no other number.
    pub fn is_only_singular(&self) -> bool {
        self.data
            .noun
            .is_some_and(|n| n.is_singular == Some(true) && n.is_plural != Some(true))
    }

    /// A noun or adjective in the plural, and in no other number.
    pub fn is_only_plural(&self) -> bool {
        self.data
            .noun
            .is_some_and(|n| n.is_plural == Some(true) && n.is_singular != Some(true))
    }
}

pub const HAVE: &[&str] = &[
    "ai", "as", "a", "avons", "avez", "ont", "avais", "avait", "avions", "aviez", "avaient",
    "aurai", "auras", "aura", "aurons", "aurez", "auront", "aurais", "aurait", "aurions", "auriez",
    "auraient",
];

pub const BE: &[&str] = &[
    "suis", "es", "est", "sommes", "êtes", "sont", "étais", "était", "étions", "étiez", "étaient",
    "serai", "seras", "sera", "serons", "serez", "seront", "serais", "serait", "serions", "seriez",
    "seraient",
];

#[cfg(test)]
mod tests {
    use super::Form;
    use crate::spell::french_dictionary;

    fn form(word: &str) -> Form {
        Form::of(&*french_dictionary(), word).unwrap_or_else(|| panic!("{word}"))
    }

    #[test]
    fn persons() {
        assert!(form("mange").is_first() && form("mange").is_third());
        assert!(!form("mange").is_second());
        assert!(form("manges").is_second() && !form("manges").is_third());
        assert!(form("mangent").is_third() && !form("mangent").is_first());
        assert!(form("peux").is_first() && form("peux").is_second());
        assert!(!form("vais").is_second() && !form("aie").is_third());
        assert!(form("peut").is_third() && !form("peut").is_first());
        assert!(form("ai").is_first() && form("es").is_second() && form("va").is_third());
    }

    #[test]
    fn infinitives_and_participles() {
        for word in ["manger", "finir", "prendre", "avoir", "être"] {
            assert!(form(word).is_infinitive(), "{word}");
        }
        for word in ["mangé", "finie", "été", "eu", "pris"] {
            assert!(form(word).is_participle(), "{word}");
            assert!(!form(word).is_infinitive(), "{word}");
        }
    }

    #[test]
    fn numbers() {
        assert!(form("chat").is_only_singular());
        assert!(form("chats").is_only_plural());
        assert!(form("chevaux").is_only_plural());
        assert!(!form("bois").is_only_plural());
        assert!(!form("manger").is_only_plural());
    }
}
