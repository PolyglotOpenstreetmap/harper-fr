//! `FrenchSpellCheck`: words that are not in the dictionary.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::spell::{Dictionary, SuggestionHints, suggest_correct_spelling_with_hints};
use harper_core::{Document, Span, Token};

use crate::messages::MessageLanguage;
use crate::parsers::is_abbreviation;
use crate::spell::elision;
use crate::spell::frequency::frequency_class;
use crate::spell::words::{capitalize, is_correct, normalize};
use crate::spell::{has_fixed_case, is_never_suggested, suggestion_hints};

const MAX_SUGGESTIONS: usize = 5;

/// How many words near the misspelling are ranked. The search cuts its results in alphabetical
/// order, so a small limit would drop good ones.
const CANDIDATE_LIMIT: usize = 200;

/// Nothing longer gets suggestions: looking for them gets expensive with the length.
const MAX_SUGGESTED_LEN: usize = 40;

pub struct FrenchSpellCheck<T: Dictionary> {
    dictionary: T,
    hints: &'static SuggestionHints,
    language: MessageLanguage,
}

impl<T: Dictionary> FrenchSpellCheck<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            hints: suggestion_hints(),
            language,
        }
    }

    fn message(&self, word: &str, suggestions: &[String]) -> String {
        let listed = suggestions.join(", ");
        match (self.language, suggestions.is_empty()) {
            (MessageLanguage::French, true) => {
                format!("« {word} » ne figure pas dans le dictionnaire.")
            }
            (MessageLanguage::French, false) => {
                format!("« {word} » est peut-être mal orthographié. Suggestions : {listed}.")
            }
            (MessageLanguage::English, true) => {
                format!("“{word}” is not in the French dictionary.")
            }
            (MessageLanguage::English, false) => {
                format!("“{word}” may be misspelled. Did you mean: {listed}?")
            }
        }
    }

    /// Are all words of `text` spelled correctly?
    fn all_correct(&self, text: &[char]) -> bool {
        text.split(|c| *c == ' ')
            .all(|word| !word.is_empty() && is_correct(&self.dictionary, word))
    }

    /// The corrections the replacement table of `fr.aff` (REP) makes. `^` and `$` stand for the
    /// start and end of the word and `_` for a space. Unlike the ranking in harper-core this
    /// also finds elisions (*lhomme*) and phrases.
    fn replacements(&self, word: &[char]) -> Vec<Vec<char>> {
        let text: String = word.iter().collect();
        let mut found = Vec::new();
        for (from, to) in crate::spell::replacements() {
            let (pattern, at_start) = from
                .strip_prefix('^')
                .map_or((&**from, false), |p| (p, true));
            let (pattern, at_end) = pattern
                .strip_suffix('$')
                .map_or((pattern, false), |p| (p, true));
            for (at, _) in text.match_indices(pattern) {
                let end = at + pattern.len();
                if (at_start && at != 0) || (at_end && end != text.len()) {
                    continue;
                }
                let fixed: Vec<char> = [&text[..at], &to.replace('_', " "), &text[end..]]
                    .concat()
                    .chars()
                    .collect();
                if !found.contains(&fixed) && fixed != word && self.all_correct(&fixed) {
                    found.push(fixed);
                }
            }
        }
        found
    }

    /// Corrections for `word`. Of *l'homne* only *homne* is corrected, to words that may follow
    /// *l'*.
    fn suggestions(&self, word: &[char]) -> Vec<String> {
        let normal = normalize(word);
        let mut found = match elision::split(&normal) {
            Some((elided, rest)) if rest.len() > 1 => {
                let before: String = elided.iter().chain(&['\'']).collect();
                self.ranked(rest)
                    .into_iter()
                    .map(|s| before.clone() + &s)
                    .filter(|s| self.all_correct(&s.chars().collect::<Vec<_>>()))
                    .collect()
            }
            _ => self.ranked(&normal),
        };
        found.retain(|s| !s.chars().eq(normal.iter().copied()));
        found.truncate(MAX_SUGGESTIONS);
        // The apostrophe the text uses.
        if word.contains(&'’') {
            found.iter_mut().for_each(|s| *s = s.replace('\'', "’"));
        }
        found
    }

    /// Words like `written`, best first.
    fn ranked(&self, written: &[char]) -> Vec<String> {
        if written.len() > MAX_SUGGESTED_LEN {
            return Vec::new();
        }
        // Compared in lowercase, except where the capitals themselves are wrong.
        let small: Vec<char> = written.iter().flat_map(|c| c.to_lowercase()).collect();

        // The same letters with other capitals: *france*, *Km*, *onu*.
        let mut found: Vec<Vec<char>> = self
            .dictionary
            .get_correct_capitalizations_of(&small)
            .map(<[char]>::to_vec)
            .collect();
        found.extend(self.with_apostrophe(&small));
        let mut replaced = self.replacements(&small);
        replaced.sort_by_cached_key(|c| std::cmp::Reverse(frequency_class(c)));
        // A rare word waits for the common ones that are as near.
        let (common, rare): (Vec<_>, Vec<_>) =
            replaced.into_iter().partition(|c| frequency_class(c) > 0);
        found.extend(common);
        let mut near = suggest_correct_spelling_with_hints(
            &small,
            CANDIDATE_LIMIT,
            2,
            &self.dictionary,
            self.hints,
        );
        // The more common word first within each kind of edit (as harper-sk does), and the words
        // no one uses last.
        near.sort_by_cached_key(|c| {
            (
                frequency_class(c) == 0,
                self.hints.classify(&small, c),
                std::cmp::Reverse(frequency_class(c)),
            )
        });
        // One letter wrong is a likelier story than two.
        let (close, far): (Vec<_>, Vec<_>) = near
            .into_iter()
            .map(<[char]>::to_vec)
            .partition(|c| edit_distance_is_one(&small, c));
        found.extend(close);
        found.extend(rare);
        found.extend(far);

        let capitalized = written.first().is_some_and(|c| c.is_uppercase());
        let all_caps = written.len() > 1 && written.iter().all(|c| !c.is_lowercase());
        let mut out: Vec<String> = Vec::new();
        for candidate in found {
            let spelled: String = candidate.iter().collect();
            let shown: String = if all_caps && !has_fixed_case(&spelled) {
                spelled.to_uppercase()
            } else if capitalized && !has_fixed_case(&spelled) {
                capitalize(&candidate).iter().collect()
            } else {
                spelled.clone()
            };
            if is_never_suggested(&spelled) && !has_fixed_case(&spelled) {
                continue;
            }
            // *Riz* and *riz* are one suggestion.
            let same = out
                .iter_mut()
                .find(|s| s.to_lowercase() == shown.to_lowercase());
            match same {
                Some(kept) if shown.chars().next().is_some_and(|c| c.is_lowercase()) => {
                    *kept = shown;
                }
                Some(_) => {}
                None => out.push(shown),
            }
        }
        out
    }

    /// *l'homme* for *lhomme*, *c'est* for *cest*.
    fn with_apostrophe(&self, small: &[char]) -> Option<Vec<char>> {
        (1..=2.min(small.len() - 1)).find_map(|at| {
            let (elided, rest) = small.split_at(at);
            let whole = [elided, &['\''], rest].concat();
            (rest.len() > 1
                && elision::is_elided(elided)
                && frequency_class(rest) > 1
                && is_correct(&self.dictionary, &whole))
            .then_some(whole)
        })
    }

    /// May the word at `span` be left alone?
    fn is_accepted(&self, source: &[char], span: Span<char>) -> bool {
        let word = &source[span.start..span.end];
        let before = span.start.checked_sub(1).map(|i| source[i]);
        let after = source.get(span.end).copied();
        // A name for a thing, not a word: `A4`, `B12`.
        word.iter().any(|c| c.is_ascii_digit())
            || is_correct(&self.dictionary, word)
            || is_abbreviation(word)
            // The parser gave the full stop back as the end of the sentence.
            || (after == Some('.') && is_abbreviation(&source[span.start..=span.end]))
            // `1er`, `2e`, `3D`. `FrenchNumberUnit` looks at `5km`.
            || (word.len() <= 3 && before.is_some_and(|c| c.is_ascii_digit()))
            // `l'« ami »`, `qu'11`.
            || (matches!(after, Some('\'' | '’')) && elision::is_elided(word))
            // `étudiant·e·s`, `étudiant(e)s`.
            || (word.len() <= 3 && matches!(before, Some('·' | '•' | '(' | ')')))
    }
}

/// Is `b` one edit (a letter less, more or different, or two neighbours swapped) from `a`?
fn edit_distance_is_one(a: &[char], b: &[char]) -> bool {
    let b: Vec<char> = b.iter().flat_map(|c| c.to_lowercase()).collect();
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[start..], &b[start..]);
    match (a, b) {
        ([], [_]) | ([_], []) => true,
        ([], _) | (_, []) => false,
        ([x, a_rest @ ..], [y, b_rest @ ..]) => {
            a_rest == b_rest
                || a_rest == b
                || a == b_rest
                || matches!((a_rest, b_rest), ([x2, ar @ ..], [y2, br @ ..])
                    if x == y2 && y == x2 && ar == br)
        }
    }
}

/// Runs of words and numbers joined by hyphens: *Saint-Denis*, *vingt-deux*, or one word.
fn chains(tokens: &[Token]) -> Vec<Vec<&Token>> {
    let mut chains: Vec<Vec<&Token>> = Vec::new();
    let mut tied = false;
    for (i, token) in tokens.iter().enumerate() {
        let is_part = token.kind.is_word() || token.kind.is_number();
        if is_part {
            match chains.last_mut() {
                Some(chain) if tied => chain.push(token),
                _ => chains.push(vec![token]),
            }
        }
        // A hyphen ties two parts only when it touches both.
        tied = token.kind.is_hyphen()
            && i > 0
            && (tokens[i - 1].kind.is_word() || tokens[i - 1].kind.is_number());
    }
    chains
}

impl<T: Dictionary> Linter for FrenchSpellCheck<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let tokens: Vec<Token> = document.get_tokens().to_vec();
        let mut lints = Vec::new();
        for chain in chains(&tokens) {
            let whole: Span<char> = Span::new(chain[0].span.start, chain[chain.len() - 1].span.end);
            if chain.len() > 1 && is_correct(&self.dictionary, &source[whole.start..whole.end]) {
                continue;
            }
            for token in chain {
                if !token.kind.is_word() || self.is_accepted(source, token.span) {
                    continue;
                }
                let word = document.get_span_content(&token.span);
                let suggestions = self.suggestions(word);
                lints.push(Lint {
                    span: token.span,
                    lint_kind: LintKind::Spelling,
                    message: self.message(&word.iter().collect::<String>(), &suggestions),
                    suggestions: suggestions
                        .iter()
                        .map(|s| Suggestion::ReplaceWith(s.chars().collect()))
                        .collect(),
                    priority: 20,
                });
            }
        }
        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale les mots qui ne figurent pas dans le dictionnaire.",
            "Finds words that are not in the dictionary.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{FrenchSpellCheck, edit_distance_is_one};
    use crate::linting::testing::{assert_clean, lints};
    use crate::messages::MessageLanguage;
    use crate::spell::french_dictionary;

    fn rule() -> FrenchSpellCheck<std::sync::Arc<crate::spell::compact_dict::CompactDictionary>> {
        FrenchSpellCheck::new(french_dictionary(), MessageLanguage::French)
    }

    fn flagged(text: &str) -> Vec<String> {
        let (document, lints) = lints(rule(), text);
        lints
            .iter()
            .map(|l| document.get_span_content_str(&l.span))
            .collect()
    }

    fn suggestions(word: &str) -> Vec<String> {
        rule().suggestions(&word.chars().collect::<Vec<_>>())
    }

    #[test]
    fn correct_text_is_clean() {
        for text in [
            "L’État a-t-il aujourd'hui l'intention d'aider l'hôpital ?",
            "Est-ce qu'il viendra ? Donne-le-moi, vas-y, c'est-à-dire tout de suite.",
            "M. Dupont habite au 3e étage, c.-à-d. au-dessus du 2e, 12 av. Foch.",
            "Le XXe siècle, le 1er mai, la 2CV et l'A4.",
            "Les étudiant·e·s et les étudiant(e)s de l'« école ».",
            "Il roule à 80 km/h jusqu'à Saint-Denis.",
            "J'ai vu l'œuvre : ça, là, où, naïve, Noël.",
            // Both spellings of the words the reform of 1990 changed.
            "Il faut connaître le coût de l'huître en août et ouvrir la boîte.",
            "Il faut connaitre le cout de l'huitre en aout et ouvrir la boite.",
        ] {
            assert_clean(rule(), text);
        }
    }

    #[test]
    fn misspellings_are_flagged() {
        assert_eq!(flagged("C'est une fotte grave."), ["fotte"]);
        assert_eq!(flagged("Il vit en france."), ["france"]);
        assert_eq!(flagged("L'homne et l'table."), ["L'homne", "l'table"]);
        assert_eq!(flagged("Il fait 5 Km."), ["Km"]);
    }

    #[test]
    fn the_likely_word_comes_first() {
        for (wrong, right) in [
            ("france", "France"),
            ("Km", "km"),
            ("sncf", "SNCF"),
            ("language", "langage"),
            ("coeur", "cœur"),
            ("Etat", "État"),
            ("ecole", "école"),
            ("l'ecole", "l'école"),
            ("l’ecole", "l’école"),
            ("L'hopital", "L'hôpital"),
            ("lhomme", "l'homme"),
            ("Cest", "C'est"),
            ("quil", "qu'il"),
            ("aujourdhui", "aujourd'hui"),
            ("apeler", "appeler"),
            ("malgrés", "malgré"),
            // The usual spelling before the one of 1990.
            ("conaître", "connaître"),
            ("conaitre", "connaitre"),
        ] {
            let found = suggestions(wrong);
            assert_eq!(
                found.first().map(String::as_str),
                Some(right),
                "{wrong}: {found:?}"
            );
        }
    }

    #[test]
    fn one_edit() {
        for (a, b, one) in [
            ("abc", "abc", false),
            ("abc", "ab", true),
            ("abc", "acb", true),
            ("abc", "xbc", true),
            ("abc", "abcde", false),
        ] {
            let chars = |s: &str| s.chars().collect::<Vec<_>>();
            assert_eq!(edit_distance_is_one(&chars(a), &chars(b)), one, "{a} {b}");
        }
    }
}
