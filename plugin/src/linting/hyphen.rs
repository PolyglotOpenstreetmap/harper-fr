//! `FrenchHyphen`: hyphens that were left out: *est ce que*, *c'est à dire*, *celui ci*, and the *t*
//! between a verb and its subject, *a t'il*.

use harper_core::linting::{Lint, LintKind, Linter};
use harper_core::spell::Dictionary;
use harper_core::{Document, Span};

use super::common::{Tie, Word, lint, lint_words, replace};
use super::grammar::Form;
use crate::messages::MessageLanguage;

/// Words that belong together.
const PHRASES: &[&[&str]] = &[
    &["c'est", "à", "dire"],
    &["vis", "à", "vis"],
    &["quelques", "uns"],
    &["quelques", "unes"],
    &["au", "dessus"],
    &["au", "dessous"],
    &["au", "delà"],
    &["là", "bas"],
    &["là", "dessus"],
    &["là", "dedans"],
    &["ci", "joint"],
    &["ci", "jointe"],
    &["ci", "dessus"],
    &["ci", "dessous"],
    &["ci", "contre"],
    &["celui", "ci"],
    &["celle", "ci"],
    &["ceux", "ci"],
    &["celles", "ci"],
    &["celui", "là"],
    &["celle", "là"],
    &["ceux", "là"],
    &["celles", "là"],
    &["moi", "même"],
    &["toi", "même"],
    &["lui", "même"],
    &["elle", "même"],
    &["soi", "même"],
    &["eux", "mêmes"],
    &["elles", "mêmes"],
    &["nous", "mêmes"],
    &["week", "end"],
    &["week", "ends"],
    &["arc", "en", "ciel"],
    &["demi", "heure"],
    &["quatre", "vingt"],
    &["quatre", "vingts"],
    &["dix", "sept"],
    &["dix", "huit"],
    &["dix", "neuf"],
    &["grand", "mère"],
    &["grand", "père"],
    &["belle", "mère"],
    &["beau", "père"],
];

/// *même* before these is an adverb: *lui même si*, *elle même pas*.
const AFTER_EVEN: &[&str] = &["si", "pas", "quand", "sans", "en", "dans", "à"];

pub struct FrenchHyphen<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> FrenchHyphen<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn lint(&self, span: Span<char>, fixed: &str) -> Lint {
        let message = match self.language {
            MessageLanguage::French => format!("Avec un trait d'union : « {fixed} »."),
            MessageLanguage::English => format!("Write this with a hyphen: “{fixed}”."),
        };
        lint(span, LintKind::Punctuation, message, vec![replace(fixed)])
    }

    /// `est ce que`: the words of a phrase, with nothing but spaces between them.
    fn check_phrase(&self, words: &[Word], document: &Document) -> Option<Lint> {
        let whole = |w: &Word| {
            if w.elided.is_empty() {
                w.core.clone()
            } else {
                format!("{}'{}", w.elided, w.core)
            }
        };
        let phrase = PHRASES.iter().find(|phrase| {
            words.len() >= phrase.len()
                && words[0].tie != Tie::Hyphen
                && words[1..phrase.len()].iter().all(|w| w.tie == Tie::Space)
                && !words[phrase.len() - 1].hyphen_after
                && phrase.iter().zip(words).all(|(p, w)| whole(w) == *p)
        })?;
        let next = words.get(phrase.len()).filter(|w| w.tie == Tie::Space);
        if phrase[1].starts_with("même")
            && next.is_some_and(|n| AFTER_EVEN.contains(&&*n.core) || n.elided == "s")
        {
            return None;
        }
        let joined = &words[..phrase.len()];
        let fixed: Vec<String> = joined
            .iter()
            .map(|w| document.get_span_content_str(&w.span))
            .collect();
        let span = Span::new(joined[0].span.start, joined[joined.len() - 1].span.end);
        Some(self.lint(span, &fixed.join("-")))
    }

    /// `est ce que`, at the start of a sentence or after a question word. *Il est ce qu'il est* is
    /// right.
    fn check_question(&self, words: &[Word], i: usize, document: &Document) -> Option<Lint> {
        let [is, ce, que, ..] = &words[i..] else {
            return None;
        };
        let asks = match (&*is.elided, i.checked_sub(1).map(|p| &words[p])) {
            ("qu", _) => true,
            ("", None) => true,
            ("", Some(before)) => {
                is.tie == Tie::Space
                    && ["où", "quand", "comment", "pourquoi", "combien", "et"]
                        .contains(&&*before.core)
            }
            _ => false,
        };
        (asks
            && is.core == "est"
            && is.tie != Tie::Hyphen
            && ce.is("ce")
            && ce.follows()
            && que.tie == Tie::Space
            && (que.is("que") || que.is("qui") || que.elided == "qu"))
            .then(|| {
                let first = document.get_span_content_str(&is.span);
                self.lint(
                    Span::new(is.span.start, ce.span.end),
                    &format!("{first}-ce"),
                )
            })
    }

    /// `a t'il`, `a-t'il`, `a t il`, `a t-il`.
    fn check_t(&self, words: &[Word]) -> Option<Lint> {
        let (verb, rest) = words.split_first()?;
        let subject = match rest {
            [subject, ..] if subject.elided == "t" => subject,
            [t, subject, ..]
                if t.is("t")
                    && subject.elided.is_empty()
                    && subject.tie != Tie::Break
                    && (t.tie, subject.tie) != (Tie::Hyphen, Tie::Hyphen) =>
            {
                subject
            }
            _ => return None,
        };
        if rest[0].tie == Tie::Break
            || !["il", "elle", "on", "ils", "elles"].contains(&&*subject.core)
            || !Form::of(&self.dictionary, &verb.core).is_some_and(|f| f.is_third())
        {
            return None;
        }
        let link = if verb.core.ends_with(['t', 'd']) {
            "-"
        } else {
            "-t-"
        };
        Some(self.lint(
            Span::new(verb.span.end, subject.span.end),
            &format!("{link}{}", subject.core),
        ))
    }
}

impl<T: Dictionary> Linter for FrenchHyphen<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        lint_words(document, |words| {
            (0..words.len())
                .filter_map(|i| {
                    self.check_phrase(&words[i..], document)
                        .or_else(|| self.check_question(words, i, document))
                        .or_else(|| self.check_t(&words[i..]))
                })
                .collect()
        })
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale un trait d'union oublié : « est ce que », « celui ci », « a t'il ».",
            "Finds missing hyphens: “est ce que”, “celui ci”, “a t'il”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::FrenchHyphen;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;
    use crate::spell::french_dictionary;

    #[test]
    fn missing_hyphens() {
        for (wrong, right) in [
            ("Est ce que tu viens ?", "Est-ce que tu viens ?"),
            ("Qu'est ce que c'est ?", "Qu'est-ce que c'est ?"),
            ("Est ce qu'il vient ?", "Est-ce qu'il vient ?"),
            ("Demain, c'est à dire lundi.", "Demain, c'est-à-dire lundi."),
            ("Je préfère celui ci.", "Je préfère celui-ci."),
            ("Il l'a fait lui même.", "Il l'a fait lui-même."),
            ("Il est au dessus de tout.", "Il est au-dessus de tout."),
            ("A t'il mangé ?", "A-t-il mangé ?"),
            ("Où va-t'on ?", "Où va-t-on ?"),
            ("Que mange t elle ?", "Que mange-t-elle ?"),
            ("Que fait t'il ?", "Que fait-il ?"),
        ] {
            assert_fix(
                FrenchHyphen::new(french_dictionary(), MessageLanguage::French),
                wrong,
                right,
            );
        }
    }

    #[test]
    fn right_hyphens() {
        for text in [
            "Est-ce que tu viens ? C'est-à-dire que oui.",
            "A-t-il mangé ? Que fait-il ? Il t'aime.",
            "J'aime lui même si elle, non. Je crois en lui même s'il ment.",
            "Il est ce qu'il est.",
            "Un haut mur, là, bas et gris.",
        ] {
            assert_clean(
                FrenchHyphen::new(french_dictionary(), MessageLanguage::French),
                text,
            );
        }
    }
}
