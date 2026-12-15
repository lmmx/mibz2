"""Verify receipt transport with a real, unrelated, completed two-batch fixture."""

from copy import deepcopy
import json
from pathlib import Path
import tempfile
import unittest

import readback as r

REF = "refs/remotes/origin/evidence"
PIN = "1a9770b6e231c0d847b8c159b0616e92f2dc6011"
RECIPE = "bench-whole-output-placement-i9"
ATTEMPT = RECIPE + "/20261214T203609Z-1a9770b6e231"


class ReceiptTransport(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.plan = json.loads(Path(f"bench/cooperative/{RECIPE}.json").read_bytes())
        cls.events = {
            name: json.loads(r.git("show", f"{REF}:receipts/{ATTEMPT}/{name}.json"))
            for name in ("started", "batch-0000", "batch-0001", "evidence", "ended")
        }

    def test_known_final_archive(self):
        attempt, final = r.receipts(REF, RECIPE, PIN, self.plan)
        self.assertEqual(attempt, ATTEMPT)
        raw = r.archive(REF, final)
        with tempfile.TemporaryDirectory() as temp:
            r.unpack(Path(temp), raw, final)
            self.assertEqual(len(list(Path(temp).iterdir())), 8)

    def test_corrupt_receipt_or_role(self):
        for name, key, value in [
            ("started", "pin", "b" * 40),
            ("started", "budget_seconds", 0),
            ("batch-0000", "overran", True),
            ("batch-0001", "sha256", "a" * 64),
            ("batch-0001", "head", "c" * 40),
            ("evidence", "completeness", "partial"),
            ("evidence", "roles", {"candidate": PIN}),
            ("evidence", "registration", "d" * 64),
        ]:
            with self.subTest(name=name, key=key):
                events = deepcopy(self.events)
                events[name][key] = value
                with self.assertRaises(ValueError):
                    r.validate(events, ATTEMPT, RECIPE, PIN, self.plan)

    def test_missing_final(self):
        events = deepcopy(self.events)
        events.pop("evidence")
        with self.assertRaisesRegex(ValueError, "recovery-required"):
            r.validate(events, ATTEMPT, RECIPE, PIN, self.plan)

    def test_corrupt_archive_digest(self):
        bad = dict(self.events["evidence"], sha256="a" * 64)
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            r.archive(REF, bad)

    def test_cross_attempt(self):
        final = self.events["evidence"]
        raw = r.archive(REF, final)
        with tempfile.TemporaryDirectory() as temp:
            with self.assertRaisesRegex(ValueError, "different attempts"):
                r.unpack(Path(temp), raw, dict(final, attempt="another"))


if __name__ == "__main__":
    unittest.main()
