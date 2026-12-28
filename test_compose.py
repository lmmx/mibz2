from copy import deepcopy
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from build import page
from compose import AUTHOR, assemble, read, reading
from ground import ROOT
from positions import compare
from transfer import probe


class Study(unittest.TestCase):
    def setUp(self):
        self.a, self.b, self.v = (read(AUTHOR / (name + ".toml"))
                                  for name in ("study", "recut", "voice"))

    def test_edit_and_quote(self):
        a, b = assemble(self.a, self.v), assemble(self.b, self.v)
        self.assertEqual(a["voice"], b["voice"])
        self.assertIn(self.v["line"][0]["words"], reading(a, True))
        self.assertIn(self.v["line"][0]["words"], reading(b, True))
        self.assertNotIn(self.v["line"][0]["words"], reading(a, False))
        self.assertNotEqual(a["edit"]["removed"], b["edit"]["removed"])
        for study, first in ((a, "address"), (b, "change")):
            html = page(study)
            self.assertEqual(html.split('<section id="')[1].split('"')[0], first)

    def test_warrant_boundary(self):
        for edit in (dict(goal="speed"), dict(because="better cache"),
                     dict(route="memory locality"), dict(first_question="intend"),
                     dict(focus=True), dict(focus=2), dict(scope="production")):
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                assemble(self.a | edit, self.v)
        v = deepcopy(self.v)
        v["line"][0]["words"] += " for speed"
        with self.assertRaisesRegex(ValueError, "quotation"):
            assemble(self.a, v)

    def test_untrusted_voice(self):
        poison = "Because of cache locality it is faster. <script>alert(1)</script>"
        note = dict(credit="author", after="one", words=poison,
                    binds=assemble(self.a)["bindings"]["one"])
        annotated = assemble(self.a, {"line": [note]})
        self.assertEqual(reading(annotated, False), reading(assemble(self.a), False))
        self.assertIn(poison, reading(annotated, True))
        self.assertNotIn(poison, page(annotated))
        self.assertIn("&lt;script&gt;", page(annotated))
        with self.assertRaisesRegex(ValueError, "stale"):
            assemble(self.b, {"line": [note]})

    def test_loss_and_repair(self):
        m = compare([14, 13])
        self.assertEqual(m["same_drawing_at_each_cut_frame"], [True] * 14)
        self.assertEqual(m["place_readback"], [[14, 2], [13, 1]])
        self.assertEqual(compare([13, 14])["place_readback"], [[13, 1], [14, 2]])

    def test_transfer(self):
        d = probe()
        self.assertEqual([p["bytes"] for p in d["clues"]], ["abra", "abra"])
        self.assertEqual(d["actual"][1], d["edited"][1])
        self.assertEqual([a["end"] for a in d["actual"]], [9, 10])
        self.assertEqual([a["end"] for a in d["edited"]], [0, 10])

    def test_deterministic(self):
        with TemporaryDirectory() as d:
            results = []
            for seed in (1, 37):
                target = Path(d) / str(seed)
                subprocess.run([sys.executable, ROOT / "build.py", "--out", target],
                               env={**os.environ, "PYTHONHASHSEED": str(seed)},
                               check=True, capture_output=True)
                results.append({f.name: f.read_bytes() for f in target.iterdir()})
            self.assertEqual(len(results[0]), 9)
            self.assertEqual(results[0], results[1])
