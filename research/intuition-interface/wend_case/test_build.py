import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from .build import artifacts, aside, bindings
from .derive_pair import run, script
from .projections import challenge, probes
from .subject import HERE, Question


class Compose(unittest.TestCase):
    def test_every_projection(self):
        with tempfile.TemporaryDirectory() as dest:
            for seed in ("5", "17"):
                subprocess.run([sys.executable, "-m", "wend_case.build", "--out", dest],
                               env=dict(os.environ, PYTHONHASHSEED=seed), check=True,
                               stdout=subprocess.PIPE)
                expected = {f.name: f.read_bytes() for f in (HERE / "examples").iterdir()}
                actual = {f.name: f.read_bytes() for f in Path(dest).iterdir()}
                self.assertEqual(set(expected), set(actual))
                for name in expected:
                    self.assertEqual(expected[name], actual[name], name)

    def test_accidental_decoder_and_intervention(self):
        results = probes()
        expected = {"inventories": (0, 0, 0), "permissions": (0, 0, 0),
                    "dots and rings": (1, 0, 0), "dots, rings and right name": (1, 1, 0),
                    "default report": (1, 0, 0)}
        for name, flags in expected.items():
            self.assertEqual(tuple("decoder" in cell for cell in results[name].values()), flags)
        lookup = dict(results["default report"]["possible"]["decoder"])
        self.assertFalse(lookup["unknown"])

    def test_common_suffix_breaks_the_accidental_decoder(self):
        data = challenge()
        self.assertEqual([r[1:] for r in data["conflict"]], [("unknown", False), ("unknown", True)])
        for name, suffix, answer in [("plain", "", "sometimes"), ("extended", "-blue", "unknown")]:
            case = data[name]
            x = case["witness"]["x"]
            self.assertEqual((case["default"], case["thorough"]), (answer, "sometimes"))
            self.assertEqual(case["left"], x + "redblue" + suffix)
            self.assertEqual(case["right"], "bluered" + x + suffix)
            self.assertEqual(case["left"], case["right"])

    def test_voice_is_separate(self):
        built = artifacts()
        anchor = json.loads(built["inspection.json"])["bindings"]["reason"]
        note = dict(credit="author", after="reason", binds=anchor, words="<i>test</i> & why")
        voice = dict(line=[note])
        changed = artifacts(voice)
        self.assertIn("&lt;i&gt;test&lt;/i&gt; &amp; why", changed["index.html"])
        for key in built.keys() - {"index.html"}:
            self.assertEqual(built[key], changed[key])
        other = run(script("substitute"))
        self.assertEqual(bindings(other)["reason"], anchor)
        self.assertIn("unchecked", aside(other, voice))
        with self.assertRaisesRegex(ValueError, "stale"):
            aside(run(script(), Question("short")), voice)
        with self.assertRaisesRegex(ValueError, "unknown note"):
            artifacts(dict(line=[dict(note, because="faster")]))
