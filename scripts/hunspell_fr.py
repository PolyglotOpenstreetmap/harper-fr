# SPDX-License-Identifier: Apache-2.0
"""hunspell_fr.py — read fr.aff and fr.dic of the French hunspell dictionary (Grammalecte).

Only what this dictionary uses is understood: two-character flags (`FLAG long`) and affix rules
with continuation flags.
"""
import re
from collections import namedtuple

Rule = namedtuple("Rule", "remove add condition cont")
Affix = namedtuple("Affix", "flag kind cross rules")
Entry = namedtuple("Entry", "word flags")


def split_flags(text):
    """`FLAG long`: every flag is two characters."""
    return [text[i:i + 2] for i in range(0, len(text), 2)]


def read_aff(path):
    """(affixes by flag, suggestion hints)."""
    affixes = {}
    hints = {"rep": [], "map": [], "key": [], "try": ""}
    with open(path, encoding="utf-8") as f:
        for line in f:
            parts = line.split()
            if not parts or line.startswith("#"):
                continue
            key = parts[0]
            if key in ("SFX", "PFX"):
                flag = parts[1]
                if flag not in affixes:
                    affixes[flag] = Affix(flag, "suffix" if key == "SFX" else "prefix",
                                          parts[2] == "Y", [])
                    continue
                add, _, cont = parts[3].partition("/")
                affixes[flag].rules.append(Rule(
                    "" if parts[2] == "0" else parts[2], "" if add == "0" else add,
                    parts[4] if len(parts) > 4 else ".", frozenset(split_flags(cont))))
            elif key == "REP" and len(parts) >= 3:
                hints["rep"].append(parts[1:3])
            elif key == "MAP" and not parts[1].isdigit():
                hints["map"].append(list(parts[1]))
            elif key == "KEY":
                hints["key"] = [row for row in parts[1].split("|") if row]
            elif key == "TRY":
                hints["try"] = parts[1]
    return affixes, hints


def read_dic(path):
    """Every entry with its flags."""
    with open(path, encoding="utf-8") as f:
        lines = f.read().splitlines()
    for line in lines[1:]:                    # the first line is the entry count
        line = line.split("\t")[0].split(" ")[0].rstrip()
        if line:
            word, _, flags = line.partition("/")
            yield Entry(word, frozenset(split_flags(flags)))


def matches(rule, kind, word):
    if kind == "suffix":
        return word.endswith(rule.remove) and (
            rule.condition == "." or re.search(f"(?:{rule.condition})$", word) is not None)
    return word.startswith(rule.remove) and (
        rule.condition == "." or re.match(rule.condition, word) is not None)


def apply(rule, kind, word):
    if kind == "suffix":
        return word[:len(word) - len(rule.remove)] + rule.add
    return rule.add + word[len(rule.remove):]


def suffixed(entry, affixes):
    """(form, its flags) for the entry and everything its suffixes make of it.

    As in hunspell, a form has the flags of the suffix that made it, and the prefixes of the
    entry as well where both affixes allow crossing.
    """
    out = [(entry.word, entry.flags)]
    crossing = {f for f in entry.flags if f in affixes and affixes[f].kind == "prefix"
                and affixes[f].cross}
    for flag in sorted(entry.flags & affixes.keys()):
        affix = affixes[flag]
        if affix.kind == "suffix":
            out.extend((apply(rule, "suffix", entry.word),
                        rule.cont | (crossing if affix.cross else frozenset()))
                       for rule in affix.rules if matches(rule, "suffix", entry.word))
    return out


def prefixed(form, flag, affixes):
    """Every form the prefix class `flag` makes of `form`, with its flags."""
    return [(apply(rule, "prefix", form), rule.cont) for rule in affixes[flag].rules
            if matches(rule, "prefix", form)]
