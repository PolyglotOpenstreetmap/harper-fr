//! Is a text French?
//!
//! The letters of French are found next door too, so this counts common words. The neighbours
//! share many of them (*la*, *un*, *que*, *de*), so only words that are French alone count for,
//! and common words of the others count against. No dictionary is needed: a host can ask before
//! the plugin loads.

use harper_core::parsers::Parser;

use crate::parsers::PlainFrench;
use crate::spell::elision;
use crate::spell::words::normalize;

/// Common French words that are no common words of Spanish, Italian, Portuguese, Catalan,
/// Romanian or English.
const FRENCH: &[&str] = &[
    "alors",
    "ans",
    "année",
    "années",
    "après",
    "au",
    "aucun",
    "aussi",
    "autre",
    "aux",
    "avait",
    "avec",
    "avez",
    "avoir",
    "avons",
    "beaucoup",
    "bien",
    "cela",
    "ces",
    "cet",
    "cette",
    "ceux",
    "chaque",
    "chez",
    "comme",
    "dans",
    "depuis",
    "des",
    "deux",
    "dit",
    "doit",
    "donc",
    "du",
    "elle",
    "elles",
    "encore",
    "entre",
    "est",
    "et",
    "faire",
    "faut",
    "fois",
    "font",
    "ici",
    "il",
    "ils",
    "j'ai",
    "je",
    "jour",
    "jours",
    "les",
    "leur",
    "leurs",
    "lui",
    "maintenant",
    "mais",
    "même",
    "moi",
    "moins",
    "nos",
    "notre",
    "nous",
    "on",
    "ont",
    "ou",
    "où",
    "par",
    "pas",
    "peu",
    "peut",
    "plus",
    "pour",
    "pourquoi",
    "quand",
    "quel",
    "quelle",
    "qui",
    "rien",
    "sans",
    "serait",
    "ses",
    "sont",
    "sous",
    "sur",
    "toujours",
    "tous",
    "tout",
    "toute",
    "toutes",
    "trop",
    "très",
    "un",
    "une",
    "veux",
    "vos",
    "votre",
    "vous",
    "y",
    "à",
    "ça",
    "était",
    "été",
    "être",
];

/// Words shared with several neighbours: weak evidence.
const SHARED: &[&str] = &[
    "de", "la", "le", "que", "se", "si", "en", "a", "me", "te", "ne", "ce",
];

const FOREIGN: &[&str] = &[
    // English
    "the", "and", "to", "of", "that", "for", "with", "are", "this", "from", "have", "not", "but",
    "they", "you", "he", "she", "his", "their", "which", "were", "has", "would", "it", "be", "by",
    "my", "is", "was", "in", "we", "at", //
    // Spanish
    "el", "los", "las", "una", "del", "al", "por", "para", "con", "es", "está", "son", "como",
    "más", "pero", "su", "sus", "lo", "muy", "también", "hay", "fue", "ser", "yo", "y", "ya", "o",
    "nosotros", "todo", "cuando", "porque", //
    // Portuguese
    "os", "as", "um", "uma", "do", "da", "dos", "das", "no", "na", "nos", "nas", "ao", "em", "e",
    "é", "não", "mais", "mas", "com", "são", "está", "seu", "sua", "foi", "ele", "ela", "isso",
    "você", "muito", "também", "pelo", "pela", //
    // Italian
    "di", "che", "è", "il", "gli", "i", "per", "non", "sono", "della", "dello", "delle", "dei",
    "nel", "nella", "alla", "dal", "dalla", "ma", "ha", "ho", "anche", "questo", "questa", "più",
    "come", "se", "si", "ci", "sul", "sulla", "loro", "lei", "lui", "tutti", "essere", //
    // Catalan
    "els", "les", "amb", "però", "què", "són", "dels", "als", "pel", "això", "aquest", "aquesta",
    "molt", "ens", "hi", "ho", "va", "seva", "seu", "perquè", "tots", "ha", //
    // Romanian
    "și", "şi", "în", "este", "sunt", "nu", "la", "din", "cu", "pe", "care", "mai", "să", "au", "o",
    "ce", "lui", "fost", "pentru", //
    // German and Dutch
    "und", "der", "die", "das", "ist", "nicht", "ich", "ein", "eine", "mit", "für", "von", "den",
    "het", "een", "van", "dat", "niet", "op", "zijn", "voor", "met",
];

/// How sure we are that `text` is French, from 0 to 1, or `None` if it does not look French or is
/// too short to say. `english_ratio` is the share of its words in Harper's English dictionary,
/// if the host knows it.
pub fn french_confidence(text: &str, english_ratio: Option<f32>) -> Option<f32> {
    let chars: Vec<char> = text.chars().collect();
    // `l'homme` counts as *homme*, `n'est` as *est*, and what is elided is weak evidence itself.
    let words: Vec<(bool, String)> = PlainFrench
        .parse(&chars)
        .iter()
        .filter(|t| t.kind.is_word())
        .map(|t| {
            let normal = normalize(t.get_ch(&chars));
            let (is_elided, core) = match elision::split(&normal) {
                Some((_, rest)) => (true, rest),
                None => (false, &normal[..]),
            };
            (
                is_elided,
                core.iter().flat_map(|c| c.to_lowercase()).collect(),
            )
        })
        .collect();
    if words.len() < 4 {
        return None;
    }
    let share = |test: &dyn Fn(&str, bool) -> bool| {
        words
            .iter()
            .filter(|(is_elided, word)| test(word, *is_elided))
            .count() as f32
            / words.len() as f32
    };
    let french = share(&|w, _| FRENCH.contains(&w));
    let foreign =
        share(&|w, _| FOREIGN.contains(&w) && !FRENCH.contains(&w) && !SHARED.contains(&w));
    let shared = share(&|w, is_elided| is_elided || SHARED.contains(&w));
    if foreign * 1.5 >= french || english_ratio.is_some_and(|r| r > 0.85) {
        return None;
    }
    match french {
        f if f >= 0.25 => Some(0.93),
        f if f >= 0.15 || (f >= 0.1 && f + shared >= 0.25) => Some(0.85),
        f if f >= 0.08 && foreign < 0.03 => Some(0.6),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::french_confidence;

    fn confidence(text: &str) -> Option<f32> {
        french_confidence(text, None)
    }

    #[test]
    fn recognizes_french() {
        for text in [
            "Il fait beau aujourd'hui et je vais à la plage.",
            "La commune a décidé que le pont serait remplacé l'année prochaine.",
            "Nous n'avons aucune idée de l'endroit où il est resté.",
            "Peux-tu m'appeler demain au sujet de la réunion ?",
            "Merci de confirmer votre présence avant vendredi.",
        ] {
            assert!(confidence(text).is_some_and(|c| c >= 0.6), "{text}");
        }
    }

    #[test]
    fn leaves_the_neighbours_alone() {
        for text in [
            "The house is in the middle of our street and we have a garden.",
            "El ayuntamiento ha decidido que el puente se cambiará el año que viene.",
            "Me gusta la idea de que un día se pueda ir a la playa en tren.",
            "Il comune ha deciso che il ponte sarà sostituito l'anno prossimo.",
            "Il gatto dorme in giardino e noi andiamo a casa con un amico.",
            "Il cane è nero. Il gatto si nasconde. L'uomo parla di un'altra cosa.",
            "A câmara decidiu que a ponte vai ser substituída no próximo ano.",
            "O gato dorme no jardim e nós vamos para casa com um amigo.",
            "El gat dorm al jardí i nosaltres anem a casa amb un amic.",
            "L'ajuntament ha decidit que el pont es canviarà l'any que ve.",
            "Les cases del poble són molt boniques i les platges també.",
            "Pisica doarme în grădină și noi mergem acasă cu un prieten.",
            "Das Haus ist sehr alt, und der Garten wird im Sommer nicht gepflegt.",
            "De gemeente heeft besloten dat de brug volgend jaar wordt vervangen.",
            "Katten sover i haven, og vi går hjem til middag.",
        ] {
            assert_eq!(confidence(text), None, "{text}");
        }
    }

    #[test]
    fn says_nothing_about_a_few_words() {
        assert_eq!(confidence("La maison"), None);
        assert_eq!(confidence(""), None);
    }
}
