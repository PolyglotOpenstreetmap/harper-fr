# harper-fr

French for [Harper](https://github.com/Automattic/harper), the offline grammar and spell
checker: a language plugin, `harper-fr.wasm`, and the data it is built from.

**The dictionary is the work of the [Grammalecte](https://grammalecte.net) project** (formerly
Dicollecte), by Olivier R. and contributors. This repository translates the hunspell version that
Firefox has, in [mozilla-l10n/firefox-l10n](https://github.com/mozilla-l10n/firefox-l10n/tree/main/fr/extensions/spellcheck/hunspell),
into files the plugin can read, and keeps that translation re-runnable. It follows
[sk-spell/harper-sk](https://github.com/sk-spell/harper-sk), which does this for Slovak, and
uses code of [harper-german](https://github.com/Dronakurl/harper-german). It is unofficial, and
neither Grammalecte nor Harper has reviewed it. Grammalecte is a grammar checker of its own, with
many more rules than this plugin; none of them are used here.

Guide en français : [docs/guide.fr.md](docs/guide.fr.md).

## Using it

The module needs a Harper with the language plugin host, which official Harper does not have
yet. `harper-ls` and `harper-cli` with the host come without a language, so the builds in the
`tools-v…` [releases of harper-sk](https://github.com/sk-spell/harper-sk/releases) (Linux and
Windows) work for French as well. Or build them from the
[`feature/language-plugins`](https://github.com/Dronakurl/harper/tree/feature/language-plugins)
branch.

```sh
harper-cli plugin install harper-fr.wasm
harper-cli lint --language fr texte.txt
```

`harper-ls` recognises French documents of ten words or more; set `fallbackLanguage` to `"fr"`
for shorter ones.

Unlike harper-sk, this repository does not build browser and Thunderbird add-ons or the tools
themselves.

## What is in here

| Path | What it is |
|---|---|
| `data/dictionary.dict` | word list: 88,381 entries, expanding to 476,038 word forms |
| `data/annotations.json` | affix classes and suggestion hints (REP, MAP, KEY, TRY) |
| `data/elision.tsv` | which forms may follow *l'*, *d'*, *qu'*, *j'* and so on |
| `data/keepcase.txt`, `nosuggest.txt` | words with one fixed capitalization; words never suggested |
| `data/frequency/classes.tsv` | how common a word is, to order suggestions ([more](data/frequency/README.md)) |
| `plugin/` | the plugin: spell check, grammar rules, language detection ([more](plugin/README.md)) |
| `scripts/build_data.py`, `hunspell_fr.py` | `fr.aff` + `fr.dic` → `data/` |
| `scripts/check_data.py`, `expand.py` | the checks against hunspell |

Everything in `data/` is generated. Do not edit it by hand: fix the generator, or report the
word to [Grammalecte](https://grammalecte.net/home.php?prj=fr). Words the dictionary lacks and
the plugin needs can go in `data/supplement.tsv` (`word<TAB>why`), which does not exist yet.

## Rebuilding

```sh
make                 # clone or update the source, then regenerate data/
make build UPSTREAM=../firefox-l10n
make check           # unit tests and the checks against hunspell (needs hunspell and Rust)
```

The scripts need Python 3 and git, no packages. The files name the revision they came from. A
workflow rebuilds them every Monday and opens a pull request if they changed.

## How French differs from Slovak here

**Elision.** `fr.aff` makes *l'homme*, *d'homme* and *qu'homme* with prefixes. Written out they
would double the list, so the list has *homme*, `elision.tsv` says what may stand before it, and
the plugin puts the two together.

**Grammar from elisions.** The dictionary has no parts of speech, but the elisions give some
away: only a third person has *s'* without *d'*, only an infinitive or a present participle has
*d'* and *n'*. The generator stores what it can tell this way, and the grammar rules use it.

**No trim.** Slovak expands to 2.9 million forms and has to be cut down to fit in memory. French
has 476,000 once the elisions are apart, so the plugin holds the whole list.

**Spelling.** The source is the dictionary its authors call *Toutes variantes*. It has the usual
spelling and that of the 1990 reform, which are both correct: *connaître* and *connaitre*, *août*
and *aout*. The plugin does not look at whether a text mixes them. Capitals without their accent
(*Etat*) and *oe* for *œ* (*coeur*) are reported.

## How faithful is it

hunspell with the source files is the judge. Both checks run in CI.

| Check | Question | Current |
|---|---|---|
| precision | is every form we generate a word hunspell accepts? | all 476,038, and all 493,060 with something elided |
| coverage | of the 200,000 most common words in subtitles, which do we judge differently? | none |

The coverage check looks at words without a hyphen; the plugin checks *est-ce* part by part. The
frequency list has *l'* and *homme* apart, so it says nothing about elisions either. On purpose
the plugin is stricter there: hunspell does not look at the next letter and accepts *l'table* and
*m'manger*, the plugin accepts an elision before a vowel, an h or an abbreviation only.

## Licensing

Mixed, file by file. [`NOTICE`](NOTICE) has the full statement.

- **`data/`**: MPL-2.0, from Grammalecte ([text](LICENSE-MPL-2.0)).
- **`data/frequency/classes.tsv`**: CC BY-SA 4.0, from the OpenSubtitles frequency list of
  [hermitdave/FrequencyWords](https://github.com/hermitdave/FrequencyWords)
  ([text](LICENSE-CC-BY-SA-4.0)).
- **Everything else**: Apache-2.0, like Harper ([text](LICENSE-APACHE-2.0)).

`harper-fr.wasm` contains all three.
