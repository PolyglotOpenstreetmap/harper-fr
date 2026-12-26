# harper-fr.wasm: French for Harper as a language plugin

One WebAssembly file that Harper's language plugin host loads (`harper-ls`, `harper-cli`). The
plugin system is Dronakurl's (Dronakurl/harper#14, branch `feature/language-plugins`); this crate
follows [harper-sk](https://github.com/sk-spell/harper-sk) and
[harper-german](https://github.com/Dronakurl/harper-german).

## What it does

- `FrenchSpellCheck` flags words that are not in the dictionary. It takes elisions apart
  (*l'homme*, `src/spell/elision.rs`) and knows capitals, typographic apostrophes, accents written
  as separate characters, hyphen chains (*a-t-il*), ordinals (*1er*) and *étudiant·e·s*.
  Suggestions use the replacement table of the dictionary and put common words first.
- `FrenchVerbForm`: *j'ai manger*, *elle est aller*, *pour mangé*, *il a du partir*.
- `FrenchSubjectVerb`: *tu mange*, *je peut*, *ils mange*, *je leurs parle*.
- `FrenchDeterminerNumber`: *les chat*, *un problèmes*.
- `FrenchElision`: *le homme*, *si il*, *ma amie*, *ce homme*, *l'haricot*.
- `FrenchAccent`: *il à faim*, *a cause de*, *d'ou*. `FrenchSiConditional`: *si j'aurais su*.
- `FrenchHyphen`: *est ce que*, *a t'il*, *celui ci*, *au dessus*.
- `FrenchSpacing`, `FrenchNumberUnit`, `FrenchRepeatedWord`, `FrenchSentenceStart`.
- Thirteen Weir rules for fixed expressions, in `src/linting/weir_rules/`.
- Messages in French and English (a Weir rule has `messageFr` next to `message`). They are French
  until the host names another interface language.
- Language detection, which leaves English, Spanish, Italian, Portuguese, Catalan, Romanian,
  German and Dutch alone.

A new rule goes in `src/linting/`, in `RULE_GROUPS` and in `RULE_LABELS`; a test fails if one is
missing.

Left out on purpose: the space before `;` `:` `!` `?`, which France writes and Canada and
Switzerland mostly do not; *malgré que* and *après que* with a subjunctive, which are disputed; and
*et*/*est*, *ces*/*ses* and most of *a*/*à* (*il va a Paris*), which need more grammar than there is
here.

## How careful the rules are

The rules were tried on 14,450 sentences of French news, encyclopedia, review and blog text (the UD
French GSD treebank, not included here), and the false alarms seen there were fixed. What the
grammar and typography rules still report on it are 100 findings. All were read: nearly all are
mistakes in the text, 13 of them units written against their number. Doubtful are *les single*
and *le sports études*. In *lorsqu'il sont* the mistake is real but the suggestion (*est*) is not
the likely one. Other text will have false alarms this one did not. Nor does this say how
many mistakes the rules miss: they cover a few common ones.

Known false alarms: *vous avez déjeuner et dîner inclus* (infinitives that are nouns), and a
question placed first: *S'il voudrait venir, je ne sais pas*.

The spell check flags about 13,700 words there, 11,040 different ones. hunspell rejects all of
those too, except `R&B`, `L'Onu`, `l'Onu` and `l'Arn`. 87 % have a capital, mostly names; many of
the rest are foreign words and *oe* for *œ* (*coeur*).

## Building

```bash
just check         # formatting and clippy
just test          # native tests
just test-plugin   # bake the dictionary, build the module, load it through harper-plugin-host
just lint-text FILE
just release-files # dist/harper-fr.wasm and its sha256
```

`just bake-pack` expands the word list into `pack/french.pack`, which is built into the module and
read in place. A pack is used only if it was baked from exactly these data and this code;
otherwise the dictionary is expanded at first use.

Measured on 26 December 2026 with `harper-plugin-host`: the module is 30.8 MB (13.6 MB
compressed). The first load compiles it in about 4 s; loading it from the cache after that takes
about 25 ms, the first check 35 ms and a short sentence after that less than 1 ms.

To release: set `version` in `Cargo.toml`, then push a tag `plugin-v` + that version or publish a
release with that tag on GitHub. The release workflow adds the files.

## Known differences from hunspell

- An elision is accepted only before a vowel, an h or an abbreviation. hunspell accepts *l'table*.
  Neither knows which h is aspirated; `FrenchElision` does for some common words.
- A chain joined by hyphens is accepted if its parts are right (*chat-table*), as in hunspell.
- Verb persons are read from the elisions a form allows. Units with a prefix (*kilomètre*) and
  nouns that do not change (*mois*) have no number, so `FrenchDeterminerNumber` skips them.
