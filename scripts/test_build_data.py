#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Tests of the translation from the hunspell files, on a dictionary of a few words."""
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import build_data  # noqa: E402
import hunspell_fr  # noqa: E402
from expand import expand_word, load_affixes, parse_word_list  # noqa: E402

UPSTREAM = os.path.join(HERE, "..", "upstream", "firefox-l10n", "fr", "extensions", "spellcheck",
                        "hunspell", "fr")

AFF = """\
SET UTF-8
FLAG long
TRY es
REP 1
REP f ph
PFX L' Y 1
PFX L' 0 l' .
PFX D' Y 1
PFX D' 0 d' .
SFX S. Y 2
SFX S. 0 s/D' [^s]
SFX S. 0 0/L'D' .
SFX Aa Y 1
SFX Aa er ant er
"""


class Reader(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, name, text):
        path = os.path.join(self.dir.name, name)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path

    def forms(self, dic):
        affixes, _ = hunspell_fr.read_aff(self.write("fr.aff", AFF))
        entries = hunspell_fr.read_dic(self.write("fr.dic", dic))
        return [dict(hunspell_fr.suffixed(e, affixes)) for e in entries]

    def test_conditions(self):
        [homme, bras] = self.forms("2\nhomme/S.\nbras/S.\n")
        self.assertEqual(set(homme), {"homme", "hommes"})
        self.assertEqual(set(bras), {"bras"})

    def test_removed_letters(self):
        [aimer] = self.forms("1\naimer/Aa\n")
        self.assertIn("aimant", aimer)

    def test_hints(self):
        _, hints = hunspell_fr.read_aff(self.write("fr.aff", AFF))
        self.assertEqual([list(pair) for pair in hints["rep"]], [["f", "ph"]])


class Elision(unittest.TestCase):
    def test_only_before_a_vowel_an_h_or_an_acronym(self):
        for form in ("homme", "école", "œuvre", "yeux", "SNCF", "11"):
            self.assertTrue(build_data.may_follow_an_apostrophe(form), form)
        for form in ("table", "manger", "Paris"):
            self.assertFalse(build_data.may_follow_an_apostrophe(form), form)


class CommittedData(unittest.TestCase):
    """The data in the repository hold what the plugin relies on."""

    @classmethod
    def setUpClass(cls):
        data = os.path.join(HERE, "..", "data")
        affixes, _ = load_affixes(os.path.join(data, "annotations.json"))
        cls.forms = {f for w, flags in parse_word_list(os.path.join(data, "dictionary.dict"))
                     for f in expand_word(w, flags, affixes)}
        with open(os.path.join(data, "elision.tsv"), encoding="utf-8") as f:
            cls.elided = dict(line.rstrip("\n").split("\t") for line in f
                              if not line.startswith("#"))

    def test_words(self):
        for word in ("homme", "chevaux", "mangeait", "aujourd'hui", "quelqu'un", "œuvre",
                     "peut-être", "km", "est",
                     # both spellings, of before and after the reform of 1990
                     "connaître", "connaitre", "août", "aout", "coûts", "couts"):
            self.assertIn(word, self.forms)

    def test_elisions_are_no_forms(self):
        self.assertFalse({"l'homme", "d'homme", "j'aime", "qu'on"} & self.forms)

    def test_what_may_be_elided(self):
        self.assertTrue(set("ldq") <= set(self.elided["homme"]))
        self.assertIn("j", self.elided["aime"])
        self.assertNotIn("j", self.elided["homme"])
        self.assertNotIn("l", self.elided["hommes"])
        self.assertNotIn("table", self.elided)

    def test_every_form_after_an_apostrophe_is_a_form(self):
        self.assertEqual(self.elided.keys() - self.forms, set())


@unittest.skipUnless(os.path.exists(UPSTREAM + ".dic"), "run `make fetch` first")
class Rebuild(unittest.TestCase):
    def test_two_builds_are_the_same(self):
        with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as two:
            for out in (one, two):
                subprocess.run([sys.executable, os.path.join(HERE, "build_data.py"), UPSTREAM,
                                "-o", out], check=True, capture_output=True)
            names = sorted(os.listdir(one))
            self.assertEqual(names, sorted(os.listdir(two)))
            self.assertIn("dictionary.dict", names)
            for name in names:
                with open(os.path.join(one, name), "rb") as a, \
                        open(os.path.join(two, name), "rb") as b:
                    self.assertEqual(a.read(), b.read(), name)


if __name__ == "__main__":
    unittest.main()
