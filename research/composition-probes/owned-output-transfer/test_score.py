"""Synthetic receipts only. Check score direction, denial paths and protocol."""

import hashlib
import json
import tempfile
import unittest
from pathlib import Path

import score as s


def row(key, passed):
    """Produce a synthetic row with deterministic traffic and cost."""
    phase, layout, n, _, a = key
    winning = a in passed
    r = dict(
        key=key,
        binary=hashlib.sha256((layout + a).encode()).hexdigest(),
        sha=s.INPUTS[n][0],
        len=s.INPUTS[n][2],
        cap=s.INPUTS[n][2],
        ns=940 if winning else 1000,
        peak=1000,
        major=0,
        free=5,
        workers=10 if phase == "admitted" else 0,
        verified=True,
        faults=60000 if winning else 70000,
    )
    if phase == "imc":
        r["perf"] = [
            f"{700 if winning else 900},MiB,uncore_imc/data_{event}/,1000000,100.00,,"
            for event in ("reads", "writes")
        ]
    return r


def write(p, rows):
    """Write a throwaway synthetic receipt."""
    p.write_text("".join(json.dumps(r) + "\n" for r in rows))
    return p


class TestScore(unittest.TestCase):
    """Exercise the scoring boundaries independently of any workstation."""

    def setUp(self):
        """Isolate synthetic receipts for each test."""
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.path = Path(d.name, "rows")

    def gate(self, passed):
        """Build and validate the mandatory first stage."""
        rows = [row(k, passed) for k in s.gate_plan()]
        cells = s.read(write(self.path, rows), True)
        return rows, cells

    def test_each_gate_outcome(self):
        """Exercise every subset of passing arms and a guard failure."""
        for mask in range(1 << (len(s.ARMS) - 1)):
            passing = {a for i, a in enumerate(s.ARMS[1:]) if mask & (1 << i)}
            rows, cells = self.gate(passing)
            timetable = list(s.timing_plan(cells))
            self.assertEqual({k[4] for k in timetable}, ({"base"} | passing if passing else set()))
            rows.extend(row(k, passing) for k in timetable)
            ledger = s.read(write(self.path, rows))
            for a in s.ARMS[1:]:
                self.assertEqual(
                    s.verdict(ledger, a)["verdict"], "REVIEW" if a in passing else "STOP_AT_GATE"
                )
            if passing:
                a = next(iter(passing))
                for i in range(24):
                    for layout in s.LAYOUTS:
                        ledger["public", layout, "text", i][a]["ns"] = 1111
                self.assertIn("text guard", s.verdict(ledger, a)["reasons"])

    def test_corrupt(self):
        """Reject corrupted identities and missing or duplicate samples."""
        rows, _ = self.gate(set())
        for patch in [
            dict(binary="0" * 64),
            dict(major=1),
            dict(faults=-1),
            dict(verified=False),
            dict(len=1),
            dict(sha="X"),
            dict(workers=0),
        ]:
            with self.assertRaises(ValueError):
                s.read(write(self.path, [dict(rows[0], **patch)] + rows[1:]))
        for bad in [rows[::-1], rows[1:], rows + [rows[-1]]]:
            with self.assertRaises(ValueError):
                s.read(write(self.path, bad))

    def test_counter(self):
        """Reject ambiguous units, nonfinite counts and multiplexing."""
        good = row(("imc", "default", "x4", 0, "base"), set())["perf"]
        for lines in [
            good[:1],
            good + good,
            [good[0].replace("MiB", "?"), good[1]],
            [good[0].replace("100.00", "90.00"), good[1]],
            [good[0].replace("900", "NaN"), good[1]],
        ]:
            with self.assertRaises(ValueError):
                s.imc(lines)

    def test_stop_on_no_gain(self):
        """Require paid speed after a successful mechanism check."""
        rows, cells = self.gate(set(s.ARMS[1:]))
        rows.extend(row(k, set()) for k in s.timing_plan(cells))
        ledger = s.read(write(self.path, rows))
        for a in s.ARMS[1:]:
            self.assertEqual(s.verdict(ledger, a)["verdict"], "STOP")


if __name__ == "__main__":
    unittest.main()
