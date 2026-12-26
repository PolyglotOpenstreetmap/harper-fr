//! French text parsers. After `plugin/src/parsers.rs` of sk-spell/harper-sk (Apache-2.0).

use std::sync::LazyLock;

use harper_core::lexing::{FoundToken, lex_english_token, lex_with};
use harper_core::parsers::{Parser, condense_abbreviations};
use harper_core::{Punctuation, Span, Token, TokenKind};

use crate::spell::words::is_combining_accent;

/// Splits text into French words, numbers and punctuation.
///
/// These split the same way as in English, so the English lexer is reused, with exceptions for
/// words (see [`lex_french_token`]). An elided word and the one after it (*l'homme*) are one
/// word, which `crate::spell::elision` takes apart. An abbreviation is one word with its full
/// stops.
#[derive(Clone, Copy)]
pub struct PlainFrench;

impl Parser for PlainFrench {
    fn parse(&self, source: &[char]) -> Vec<Token> {
        let mut tokens = lex_with(source, lex_french_token);
        condense_abbreviations(&mut tokens, source, &ABBREVIATION_FORMS);
        split_abbreviations_ending_a_sentence(&mut tokens, source);
        tokens
    }

    /// Not English, so [`Document`](harper_core::Document) skips the English-only models.
    fn is_english(&self) -> bool {
        false
    }
}

/// Abbreviations written with full stops, as they are written inside a sentence. Also matched
/// with a capital first letter.
const ABBREVIATIONS: &[&str] = &[
    "adj.",
    "adv.",
    "al.",
    "apr.",
    "art.",
    "auj.",
    "av.",
    "avr.",
    "bd.",
    "bibl.",
    "boul.",
    "bull.",
    "c.-à-d.",
    "cap.",
    "cf.",
    "chap.",
    "col.",
    "coll.",
    "dept.",
    "dir.",
    "div.",
    "doc.",
    "Dr.",
    "déc.",
    "dép.",
    "env.",
    "etc.",
    "ex.",
    "excl.",
    "ext.",
    "fasc.",
    "fig.",
    "fém.",
    "févr.",
    "gén.",
    "hab.",
    "hist.",
    "ibid.",
    "id.",
    "ill.",
    "incl.",
    "inf.",
    "intr.",
    "J.-C.",
    "janv.",
    "juil.",
    "lat.",
    "litt.",
    "loc. cit.",
    "M.",
    "masc.",
    "max.",
    "mens.",
    "Mgr.",
    "min.",
    "MM.",
    "ms.",
    "N.B.",
    "N.D.L.R.",
    "N.D.T.",
    "nb.",
    "ndlr.",
    "no.",
    "nov.",
    "nº.",
    "obs.",
    "oct.",
    "op.",
    "op. cit.",
    "ouvr.",
    "p.",
    "p. ex.",
    "p.-s.",
    "p.ex.",
    "P.S.",
    "pl.",
    "pp.",
    "Pr.",
    "prof.",
    "prov.",
    "préf.",
    "qq.",
    "qqch.",
    "qqn.",
    "R.S.V.P.",
    "rem.",
    "resp.",
    "réf.",
    "S.A.",
    "S.A.R.L.",
    "s.d.",
    "S.M.",
    "s.v.p.",
    "sept.",
    "sing.",
    "sq.",
    "ss.",
    "St.",
    "Ste.",
    "suiv.",
    "sup.",
    "suppl.",
    "t.",
    "tel.",
    "tj.",
    "trad.",
    "tél.",
    "univ.",
    "v.",
    "vol.",
    "vs.",
    "zool.",
    "éd.",
    "édit.",
];

/// The abbreviations that often close a sentence as well (*des pommes, des poires, etc.*): before the end
/// of the text, a line break or a word with a capital, their full stop also ends the sentence.
/// The others are usually followed by a name (*M. Dupont*), so they never do.
const MAY_END_A_SENTENCE: &[&str] = &[
    "etc.", "al.", "J.-C.", "s.v.p.", "R.S.V.P.", "hab.", "max.", "min.", "S.A.", "S.A.R.L.",
    "suiv.", "sq.", "ss.", "s.d.", "env.", "ex.", "qqch.", "qqn.", "incl.", "excl.", "tj.", "tél.",
];

/// [`ABBREVIATIONS`] and their forms with a capital first letter.
static ABBREVIATION_FORMS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let capitalized = ABBREVIATIONS.iter().map(|a| {
        let mut chars = a.chars();
        let first = chars.next().into_iter().flat_map(char::to_uppercase);
        let form: String = first.chain(chars).collect();
        &*Box::leak(form.into_boxed_str())
    });
    ABBREVIATIONS.iter().copied().chain(capitalized).collect()
});

/// Is `word` one of the abbreviations [`PlainFrench`] joins into one word?
pub fn is_abbreviation(word: &[char]) -> bool {
    word.last() == Some(&'.')
        && ABBREVIATION_FORMS
            .iter()
            .any(|a| a.chars().eq(word.iter().copied()))
}

/// Give a sentence-closing abbreviation its last full stop back as a sentence end when what
/// follows starts a new sentence.
fn split_abbreviations_ending_a_sentence(tokens: &mut Vec<Token>, source: &[char]) {
    let mut out = Vec::with_capacity(tokens.len());
    for (i, token) in tokens.iter().enumerate() {
        let text: String = token.get_ch(source).iter().collect();
        let closes = token.kind.is_word()
            && text.ends_with('.')
            && MAY_END_A_SENTENCE.contains(&text.as_str())
            && starts_a_sentence(&tokens[i + 1..], source);
        if closes {
            let end = token.span.end;
            let mut word = token.clone();
            word.span = Span::new(token.span.start, end - 1);
            out.push(word);
            out.push(Token {
                span: Span::new(end - 1, end),
                kind: TokenKind::Punctuation(Punctuation::Period),
            });
        } else {
            out.push(token.clone());
        }
    }
    *tokens = out;
}

/// Do `rest`, the tokens after a full stop, begin a new sentence: nothing more, a line break, or
/// a word with a capital letter?
fn starts_a_sentence(rest: &[Token], source: &[char]) -> bool {
    match rest.iter().find(|t| !t.kind.is_space()) {
        None => true,
        Some(t) if t.kind.is_newline() || t.kind.is_paragraph_break() => true,
        Some(t) if t.kind.is_word() => t.get_ch(source)[0].is_uppercase(),
        _ => false,
    }
}

/// The English lexer, except that a word never ends in the middle of letters. The English one
/// reads two ASCII characters ending in `s` before any other letter as a word
/// (Automattic/harper#774), and stops at an accent written as a character of its own.
pub fn lex_french_token(source: &[char]) -> FoundToken {
    let found = lex_english_token(source);
    if !matches!(found.token, TokenKind::Word(_)) {
        return found;
    }
    let is_apostrophe = |c: char| matches!(c, '\'' | '’');
    let more = source[found.next_index..]
        .iter()
        .take_while(|&&c| c.is_alphabetic() || is_combining_accent(c) || is_apostrophe(c))
        .count();
    let trailing = source[..found.next_index + more]
        .iter()
        .rev()
        .take_while(|&&c| is_apostrophe(c))
        .count();
    FoundToken {
        next_index: found.next_index + more - trailing,
        token: found.token,
    }
}

#[cfg(test)]
mod tests {
    use harper_core::parsers::Parser;
    use harper_core::spell::MergedDictionary;
    use harper_core::{Document, TokenStringExt};

    use super::PlainFrench;

    fn words(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        PlainFrench
            .parse(&chars)
            .into_iter()
            .filter(|t| t.kind.is_word())
            .map(|t| t.get_ch(&chars).iter().collect())
            .collect()
    }

    fn sentences(text: &str) -> usize {
        let chars: Vec<char> = text.chars().collect();
        Document::new_from_chars(chars.into(), &PlainFrench, &MergedDictionary::new())
            .iter_sentences()
            .count()
    }

    #[test]
    fn an_abbreviation_is_one_word() {
        assert_eq!(
            words("M. Dupont, c.-à-d. le maire, p. ex. ici, né en 50 av. J.-C."),
            [
                "M.", "Dupont", "c.-à-d.", "le", "maire", "p. ex.", "ici", "né", "en", "av.",
                "J.-C"
            ]
        );
    }

    #[test]
    fn an_abbreviation_ends_a_sentence_only_when_it_can() {
        assert_eq!(sentences("J'ai vu M. Dupont hier."), 1);
        assert_eq!(
            sentences("Des pommes, des poires, etc. sont des fruits."),
            1
        );
        assert_eq!(
            sentences("Des pommes, des poires, etc. Ce sont des fruits."),
            2
        );
    }

    #[test]
    fn words_are_whole() {
        assert_eq!(
            words("l'école d’art, as-tu « vu » l'e\u{301}cole ? us’é"),
            [
                "l'école",
                "d’art",
                "as",
                "tu",
                "vu",
                "l'e\u{301}cole",
                "us’é"
            ]
        );
    }
}
