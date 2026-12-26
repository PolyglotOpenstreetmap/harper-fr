//! `FrenchRepeatedWord`: a small word typed twice (`de de`). Only words that never follow
//! themselves in a correct sentence; *nous nous*, *vous vous* and *en en* do.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::{Document, Span};

use super::common::{Tie, lint, lint_words};
use crate::messages::MessageLanguage;

const WORDS: &[&str] = &[
    "au", "aux", "avec", "ce", "ces", "cette", "dans", "de", "des", "du", "elle", "et", "il",
    "ils", "je", "la", "le", "les", "leur", "mais", "ne", "ou", "par", "pas", "pour", "que", "qui",
    "sa", "se", "ses", "son", "sur", "un", "une", "à",
];

pub struct FrenchRepeatedWord {
    language: MessageLanguage,
}

impl FrenchRepeatedWord {
    pub fn new(language: MessageLanguage) -> Self {
        Self { language }
    }
}

impl Linter for FrenchRepeatedWord {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        lint_words(document, |words| {
            (1..words.len())
                .filter(|&i| {
                    let (first, second) = (&words[i - 1], &words[i]);
                    second.is_any(WORDS)
                        && second.tie == Tie::Space
                        && first.is(&second.core)
                        && first.stands_alone()
                        // `la la la` is a song.
                        && !(second.core == "la"
                            && [i.checked_sub(2), Some(i + 1)]
                                .into_iter()
                                .flatten()
                                .any(|n| words.get(n).is_some_and(|w| w.is("la"))))
                        // `le discours de de Gaulle`.
                        && !words.get(i + 1).is_some_and(|w| w.capital)
                })
                .map(|i| {
                    let word = &words[i].core;
                    lint(
                        Span::new(words[i - 1].span.end, words[i].span.end),
                        LintKind::Repetition,
                        match self.language {
                            MessageLanguage::French => format!("« {word} » est écrit deux fois."),
                            MessageLanguage::English => format!("“{word}” is written twice."),
                        },
                        vec![Suggestion::Remove],
                    )
                })
                .collect()
        })
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale les petits mots écrits deux fois par mégarde, comme « de de ».",
            "Finds small words typed twice by accident, such as “de de”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::FrenchRepeatedWord;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;

    #[test]
    fn repeated_words() {
        let rule = || FrenchRepeatedWord::new(MessageLanguage::French);
        assert_fix(
            rule(),
            "Il est dans le le jardin.",
            "Il est dans le jardin.",
        );
        assert_fix(rule(), "Les les chats dorment.", "Les chats dorment.");
        assert_fix(rule(), "Il parle de de l'eau.", "Il parle de l'eau.");
        for text in [
            "Nous nous levons et vous vous couchez.",
            "Il parle en en riant. La la la !",
            "Le discours de de Gaulle.",
            "Donne-le le jour venu.",
        ] {
            assert_clean(rule(), text);
        }
    }
}
