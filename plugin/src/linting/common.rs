//! What the hand-written rules share.

use harper_core::linting::{Lint, LintKind, Suggestion};
use harper_core::{Document, Span, Token, TokenStringExt};

use crate::spell::elision;
use crate::spell::words::{capitalize, normalize};

pub fn lint(span: Span<char>, kind: LintKind, message: String, fixes: Vec<Suggestion>) -> Lint {
    Lint {
        span,
        lint_kind: kind,
        message,
        suggestions: fixes,
        priority: 31,
    }
}

pub fn replace(text: &str) -> Suggestion {
    Suggestion::ReplaceWith(text.chars().collect())
}

/// `text` with a capital initial if `original` has one.
pub fn like(original: &[char], text: &str) -> String {
    if original.first().is_some_and(|c| c.is_uppercase()) {
        capitalize(&text.chars().collect::<Vec<_>>())
            .iter()
            .collect()
    } else {
        text.to_owned()
    }
}

/// How a word is tied to the one before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tie {
    /// Only spaces between them.
    Space,
    Hyphen,
    /// The start of the sentence, punctuation or anything else.
    Break,
}

/// A word of a sentence, taken apart: *qu'elle* is *qu* and *elle*.
#[derive(Debug)]
pub struct Word {
    pub span: Span<char>,
    /// The part before an elision's apostrophe, in lowercase: *qu*, or nothing.
    pub elided: String,
    /// The rest, in lowercase: *elle*.
    pub core: String,
    pub tie: Tie,
    /// Is it tied to the next word or mark by a hyphen?
    pub hyphen_after: bool,
    /// Does the core start with a capital (*l'État*)?
    pub capital: bool,
}

impl Word {
    /// Is this `text` with nothing elided before it?
    pub fn is(&self, text: &str) -> bool {
        self.elided.is_empty() && self.core == text
    }

    /// Is this one of `list`, alone and not part of a hyphenated word?
    pub fn is_any(&self, list: &[&str]) -> bool {
        self.stands_alone() && self.elided.is_empty() && list.contains(&&*self.core)
    }

    pub fn stands_alone(&self) -> bool {
        self.tie != Tie::Hyphen && !self.hyphen_after
    }

    /// Follows the word before it after a space, and is no part of a hyphenated word?
    pub fn follows(&self) -> bool {
        self.tie == Tie::Space && !self.hyphen_after
    }

    /// The span of the part after the apostrophe.
    pub fn core_span(&self) -> Span<char> {
        let elided = self.elided.chars().count();
        let skip = if elided > 0 { elided + 1 } else { 0 };
        Span::new(self.span.start + skip, self.span.end)
    }
}

/// The words of `sentence`, in order.
pub fn words(document: &Document, sentence: &[Token]) -> Vec<Word> {
    let source = document.get_source();
    let mut out: Vec<Word> = Vec::new();
    let mut tie = Tie::Break;
    for token in sentence {
        if token.kind.is_word() {
            let normal = normalize(document.get_span_content(&token.span));
            let (elided, core) = elision::split(&normal).unwrap_or((&[], &normal));
            let small = |part: &[char]| part.iter().flat_map(|c| c.to_lowercase()).collect();
            out.push(Word {
                span: token.span,
                elided: small(elided),
                core: small(core),
                tie,
                hyphen_after: source.get(token.span.end) == Some(&'-'),
                capital: core[0].is_uppercase(),
            });
            tie = Tie::Break;
        } else if token.kind.is_space() {
            let after_word = out.last().is_some_and(|w| w.span.end == token.span.start);
            tie = if after_word { Tie::Space } else { Tie::Break };
        } else if token.kind.is_hyphen() {
            let after_word = out.last().is_some_and(|w| w.span.end == token.span.start);
            tie = if after_word { Tie::Hyphen } else { Tie::Break };
        } else {
            tie = Tie::Break;
        }
    }
    out
}

/// Run `check` on the words of every sentence.
pub fn lint_words(document: &Document, check: impl Fn(&[Word]) -> Vec<Lint>) -> Vec<Lint> {
    document
        .iter_sentences()
        .flat_map(|sentence| check(&words(document, sentence)))
        .collect()
}
