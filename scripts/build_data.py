#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
#
# The generated data are derived from the French dictionary of Grammalecte and stay under its
# licence, see NOTICE.
"""build_data.py — translate the French hunspell dictionary into the files harper-fr uses.

    dictionary.dict   the word list, one entry per line with its affix flags
    annotations.json  the affix classes, word metadata and suggestion hints
    elision.tsv       every form an elided word may stand before (l'homme), and which ones
    keepcase.txt      words with one fixed capitalization (km, Hz)
    nosuggest.txt     words that are right but never suggested

dictionary.dict and annotations.json are in Harper's own format. fr.aff treats elided words as
prefixes, which would multiply the word list: arbre, l'arbre, d'arbre, qu'arbre … So they are left
out of the list, and elision.tsv carries them to the plugin (plugin/src/spell/elision.rs).

Usage: build_data.py upstream/firefox-l10n/fr/extensions/spellcheck/hunspell/fr -o data [--source-rev REV]
"""
import argparse
import json
import os
import sys
import unicodedata

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hunspell_fr as hunspell  # noqa: E402

NOSUGGEST, KEEPCASE = "--", "||"

# The classes for elided words, and the letters that stand for them in elision.tsv. L', D' and Q'
# also allow a capital after the apostrophe (l'Arbre).
ELISION = {"L'": "l", "D'": "d", "Q'": "q", "Q*": "p", "Qj": "u", "Si": "s", "l'": "l",
           "d'": "d", "q'": "q", "n'": "n", "j'": "j", "c'": "c", "m'": "m", "t'": "t",
           "s'": "s"}
LETTERS = {"l": "l'", "d": "d'", "q": "qu'", "p": "lorsqu' puisqu' quoiqu'", "u": "jusqu'",
           "s": "s'", "n": "n'", "j": "j'", "c": "c'", "m": "m'", "t": "t'"}
# What the classes for units make with SI prefixes, written out form by form.
UNITS = {"Um", "Ui", "U."}

# fr.aff does not say what a form is, but the words that may be elided before it do: only a third
# person has s' without d', only an infinitive or a present participle has d' and n'. Harper has
# room for English verb forms only, so three of them stand for the French persons; the plugin
# reads them back in plugin/src/linting/grammar.rs.
VERB_FORMS = {"infinitive": "LEMMA", "participle": "PAST_PARTICIPLE", "gerund": "PROGRESSIVE",
              "first": "PAST", "second": "PRETERITE", "third": "THIRD_PERSON_SINGULAR"}
METADATA = {"singular": {"noun": {"is_singular": True}}, "plural": {"noun": {"is_plural": True}},
            "verb": {"verb": {}}}
METADATA.update({tag: {"verb": {"verb_form": form}} for tag, form in VERB_FORMS.items()})

# Harper's flags are single characters and those of fr.aff are two, and a class is split by tag,
# so flags are handed out from the Private Use Area: never a letter, `/` or `#`.
FIRST_FLAG = 0xE001

# *cours* and *fils* are nouns of their own and the plurals of *cour* and *fil*. This flag, on such
# an entry, says that the form is singular as well.
INVARIABLE = chr(FIRST_FLAG - 1)

LICENCE = [
    "French dictionary data for Harper.",
    "Derived from the French spelling dictionary \"Toutes variantes\" of Grammalecte (Dicollecte), version 7.7",
    "<https://grammalecte.net/>, by Olivier R. and contributors, as distributed in mozilla-l10n/firefox-l10n.",
    "This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of",
    "the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.",
    "GENERATED FILE, do not edit by hand. Rebuild with scripts/build_data.py.",
]


def standalone(form):
    """Can Harper's word list hold `form`, and is it a word when it stands alone?"""
    return bool(form) and form != "-" and not any(c in form for c in " /#")


def tag_of(rule, is_verb_class):
    """What the form a rule makes is, or "" if that cannot be told."""
    if not is_verb_class:
        return "singular" if "L'" in rule.cont else "plural"
    cont = rule.cont
    if "d'" in cont and "n'" in cont:
        return "gerund" if rule.add.endswith("ant") else "infinitive"
    if "n'" not in cont:
        return "participle"
    if "j'" in cont:
        return "first"
    if "s'" in cont:
        return "third"
    if "q'" in cont and "m'" in cont and "t'" in cont:
        return "second"
    return "verb"


def is_verb_class(affix):
    """Conjugations and participles, as against nouns and adjectives."""
    return (any("n'" in rule.cont or "d'" in rule.cont for rule in affix.rules)
            or affix.flag in ("p+", "q+"))


def split_by_tag(affixes):
    """({flag: [new flag]}, {new flag: annotation}): one class per suffix class and tag."""
    replaces, annotations = {}, {}
    for flag, affix in affixes.items():
        if affix.kind == "prefix":
            continue
        verb = is_verb_class(affix)
        by_tag, base = {}, {}
        for rule in affix.rules:
            tag = tag_of(rule, verb)
            if rule.remove == rule.add == "":
                base = METADATA[tag]
            else:
                by_tag.setdefault(tag, []).append(rule)
        for tag, rules in by_tag.items():
            new = chr(FIRST_FLAG + len(annotations))
            replaces.setdefault(flag, []).append(new)
            annotations[new] = {
                "#": f"fr.aff class {flag}, {tag}",
                "kind": "suffix",
                "cross_product": affix.cross,
                "replacements": [{"remove": r.remove, "add": r.add, "condition": r.condition}
                                 for r in rules],
                "target": [{"metadata": METADATA[tag]}],
                "base_metadata": base,
            }
    return replaces, annotations


def read_supplement(path):
    """Words the source lacks, kept by hand: `word<TAB>why`."""
    if not os.path.exists(path):
        return []
    with open(path, encoding="utf-8") as f:
        return [line.split("\t")[0] for line in f.read().splitlines()
                if line and not line.startswith("#")]


def may_follow_an_apostrophe(form):
    """Does `form` begin with a vowel, a mute h or, as an acronym may, a letter said with one?

    fr.aff gives nearly every word all its elisions (l'table), so this has to be asked here.
    """
    first = unicodedata.normalize("NFD", form.replace("œ", "o").replace("æ", "a"))[0].lower()
    return first in "aeiouyh" or not first.isalpha() or form[:2].isupper()


def elisions(flags):
    return {ELISION[flag] for flag in flags if flag in ELISION}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("hunspell", help="path to the dictionary without .aff/.dic")
    ap.add_argument("-o", "--out", default="data")
    ap.add_argument("--source-rev", default="unknown")
    a = ap.parse_args()

    affixes, hints = hunspell.read_aff(a.hunspell + ".aff")
    entries = list(hunspell.read_dic(a.hunspell + ".dic"))
    header = LICENCE + [f"Source revision: {a.source_rev}"]
    comment = "".join(f"# {line}\n" for line in header)

    replaces, annotations = split_by_tag(affixes)
    lines, before, fixed, free, silent = [], {}, set(), set(), set()

    def add(form, flags):
        if not standalone(form):
            return
        (fixed if KEEPCASE in flags else free).add(form)
        if NOSUGGEST in flags:
            silent.add(form)
        if may_follow_an_apostrophe(form):
            before.setdefault(form, set()).update(elisions(flags))

    derived = {form for entry in entries for form, _ in hunspell.suffixed(entry, affixes)
               if form != entry.word}
    for entry in entries:
        for form, flags in hunspell.suffixed(entry, affixes):
            add(form, flags | (entry.flags & {KEEPCASE, NOSUGGEST}))
        if not standalone(entry.word):
            continue
        new = "".join(n for flag in sorted(entry.flags) for n in replaces.get(flag, []))
        if not new and entry.word in derived:
            new = INVARIABLE
        lines.append(f"{entry.word}/{new}" if new else entry.word)
        for flag in sorted(entry.flags & UNITS):
            for form, cont in hunspell.prefixed(entry.word, flag, affixes):
                elided, apostrophe, rest = form.partition("'")
                for f, _ in hunspell.suffixed(hunspell.Entry(rest or form, cont), affixes):
                    # A prefix rules out another one, so what may be elided is said here only.
                    allowed = {elided.upper() + "'"} if apostrophe else set()
                    add(f, allowed | (entry.flags & {KEEPCASE, NOSUGGEST}))
                    lines.append(f)
    known = {line.split("/")[0] for line in lines}
    for word in read_supplement(os.path.join(a.out, "supplement.tsv")):
        if word in known:
            print(f"note: '{word}' is an entry of the source now, its line can go",
                  file=sys.stderr)
        else:
            lines.append(word)
            before[word] = set("ldq") if may_follow_an_apostrophe(word) else set()
    lines = list(dict.fromkeys(line for line in lines if standalone(line.split("/")[0])))

    def write(name, text):
        with open(os.path.join(a.out, name), "w", encoding="utf-8") as f:
            f.write(text)

    write("dictionary.dict", f"{len(lines)}\n{comment}" + "\n".join(lines) + "\n")
    properties = {INVARIABLE: {"#": "invariable noun that is also a plural",
                               "metadata": METADATA["singular"]}}
    write("annotations.json", json.dumps(
        {"#": header, "affixes": annotations, "properties": properties, "suggestions": hints},
        ensure_ascii=False, indent=1) + "\n")
    legend = ", ".join(f"{letter} = {words}" for letter, words in LETTERS.items())
    elided = sorted((form, "".join(sorted(letters))) for form, letters in before.items() if letters)
    write("elision.tsv", f"{comment}# form<TAB>what may be elided before it: {legend}\n"
          + "".join(f"{form}\t{letters}\n" for form, letters in elided))
    write("keepcase.txt", comment + "\n".join(sorted(fixed - free)) + "\n")
    write("nosuggest.txt", comment + "\n".join(sorted(silent)) + "\n")
    print(f"entries: {len(lines):,} · affix classes: {len(annotations):,} · forms: "
          f"{len(fixed | free):,} · forms after an apostrophe: {len(elided):,}", file=sys.stderr)


if __name__ == "__main__":
    main()
