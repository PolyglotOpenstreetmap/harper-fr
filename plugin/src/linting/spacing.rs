//! Spaces. After `SlovakSpacing` and `SlovakNumberUnit` of sk-spell/harper-sk (Apache-2.0).
//!
//! - `FrenchSpacing`: two spaces between words, a space before `,` or `.`, and no space after a comma
//!   between two words. Before `;` `:` `!` `?` France writes a space, often a narrow one, and
//!   Canada and Switzerland mostly none, so that is left to the writer;
//! - `FrenchNumberUnit`: a unit written against its number (`5km` → `5 km`). The percent sign is
//!   left alone: `11 %` is the rule, but `11%` is as common.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::{Document, Span};

use super::common::{lint, replace};
use crate::messages::MessageLanguage;

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{202f}')
}

pub struct FrenchSpacing {
    language: MessageLanguage,
}

impl FrenchSpacing {
    pub fn new(language: MessageLanguage) -> Self {
        Self { language }
    }

    /// The lint for the run of spaces `start..end`, which has text on both sides.
    fn check_run(&self, source: &[char], start: usize, end: usize) -> Option<Lint> {
        if end - start >= 2 {
            let message = self
                .language
                .pick("Une seule espace suffit.", "Use one space between words.");
            return Some(lint(
                Span::new(start, end),
                LintKind::Formatting,
                message.to_owned(),
                vec![replace(" ")],
            ));
        }
        let mark = source[end];
        // `.5`, `:)`, `...` and `.NET` are something else.
        let ends_clause = source
            .get(end + 1)
            .is_none_or(|n| n.is_whitespace() || (mark != '.' && n.is_alphabetic()));
        (matches!(mark, ',' | '.') && source[start - 1].is_alphabetic() && ends_clause).then(|| {
            let message = match self.language {
                MessageLanguage::French => format!("Pas d'espace avant « {mark} »."),
                MessageLanguage::English => format!("No space before “{mark}”."),
            };
            lint(
                Span::new(start, end),
                LintKind::Formatting,
                message,
                vec![Suggestion::Remove],
            )
        })
    }
}

impl Linter for FrenchSpacing {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();
        for i in 1..source.len() {
            if is_space(source[i]) && !source[i - 1].is_whitespace() {
                let end = i + source[i..].iter().take_while(|c| is_space(**c)).count();
                if source.get(end).is_some_and(|c| !c.is_whitespace()) {
                    lints.extend(self.check_run(source, i, end));
                }
            }
            if source[i] == ','
                && source[i - 1].is_alphabetic()
                && source.get(i + 1).is_some_and(|n| n.is_alphabetic())
            {
                let message = self.language.pick(
                    "Il faut une espace après la virgule.",
                    "Put a space after the comma.",
                );
                lints.push(lint(
                    Span::new(i, i + 1),
                    LintKind::Formatting,
                    message.to_owned(),
                    vec![replace(", ")],
                ));
            }
        }
        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale les doubles espaces, l'espace avant une virgule ou un point et l'espace oubliée après une virgule.",
            "Finds double spaces, a space before a comma or full stop and a missing space after a comma.",
        )
    }
}

const UNITS: &[&str] = &[
    "°C", "°F", "mm", "cm", "dm", "km", "mg", "kg", "ml", "cl", "dl", "MB", "GB", "TB", "kB", "Hz",
    "kHz", "MHz", "GHz", "kW", "MW", "kWh", "MWh", "mAh", "km/h", "Ko", "Mo", "Go", "To", "m²",
    "m³", "km²",
];

pub struct FrenchNumberUnit {
    language: MessageLanguage,
}

impl FrenchNumberUnit {
    pub fn new(language: MessageLanguage) -> Self {
        Self { language }
    }
}

/// The length of the unit at the start of `rest`, if a unit and nothing more stands there.
fn unit_length(rest: &[char]) -> Option<usize> {
    UNITS
        .iter()
        .filter(|unit| {
            rest.iter()
                .copied()
                .take(unit.chars().count())
                .eq(unit.chars())
        })
        .map(|unit| unit.chars().count())
        .filter(|&n| {
            rest.get(n)
                .is_none_or(|c| !c.is_alphanumeric() && !matches!(c, '-' | '/' | '²' | '³'))
        })
        .max()
}

impl Linter for FrenchNumberUnit {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();
        for i in 0..source.len() {
            if !source[i].is_ascii_digit() {
                continue;
            }
            let Some(length) = unit_length(&source[i + 1..]) else {
                continue;
            };
            let start = source[..i]
                .iter()
                .rposition(|c| !c.is_ascii_digit() && !matches!(c, ',' | '.'))
                .map_or(0, |p| p + 1);
            // `A4mm`, `x86-5km`: part of a code or a name.
            if start > 0 && (source[start - 1].is_alphanumeric() || source[start - 1] == '-') {
                continue;
            }
            let number: String = source[start..=i].iter().collect();
            let unit: String = source[i + 1..=i + length].iter().collect();
            let fixed = format!("{number} {unit}");
            let message = match self.language {
                MessageLanguage::French => {
                    format!("Il faut une espace entre le nombre et l'unité : « {fixed} ».")
                }
                MessageLanguage::English => {
                    format!("Put a space between a number and its unit: “{fixed}”.")
                }
            };
            lints.push(lint(
                Span::new(start, i + 1 + length),
                LintKind::Formatting,
                message,
                vec![replace(&fixed)],
            ));
        }
        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Signale les unités collées au nombre, comme « 5km ».",
            "Finds units written against their number, such as “5km”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{FrenchNumberUnit, FrenchSpacing};
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;

    #[test]
    fn spacing() {
        let rule = || FrenchSpacing::new(MessageLanguage::French);
        assert_fix(rule(), "C'est  bon.", "C'est bon.");
        assert_fix(rule(), "C'est bon , non .", "C'est bon, non.");
        assert_fix(
            rule(),
            "Des pommes,poires et noix.",
            "Des pommes, poires et noix.",
        );
        for text in [
            "Une liste :\n  avec .NET, 3,5 et cætera ...",
            "Vraiment ? Oui ! Voici : ceci ; cela.",
            "Vraiment\u{202f}? Oui\u{a0}! Voici: ceci; cela.",
            "Il a dit «\u{a0}oui\u{a0}».",
        ] {
            assert_clean(rule(), text);
        }
    }

    #[test]
    fn units() {
        let rule = || FrenchNumberUnit::new(MessageLanguage::French);
        assert_fix(rule(), "Encore 5km à pied.", "Encore 5 km à pied.");
        assert_fix(rule(), "Il fait 21,5°C.", "Il fait 21,5 °C.");
        assert_fix(rule(), "Il roule à 120km/h.", "Il roule à 120 km/h.");
        assert_clean(rule(), "Encore 5 km, 11%, 11 %, un A4cm et 5\u{a0}kg.");
    }
}
