"""Synthetic receipts only. Check score direction, denial paths and protocol."""

import hashlib
import json
import shutil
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
        ut=7,
        st=1,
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
            dict(workers=True),
            dict(major=False),
            dict(cap=3),
            dict(ns=float("nan")),
            dict(ut=-1),
            dict(perf=[]),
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
            [good[0].replace("1000000", "inf"), good[1]],
        ]:
            with self.assertRaises(ValueError):
                s.imc(lines)

    def test_archive(self):
        """Replay a synthetic full archive, then invalidate each type of evidence."""
        folder = self.path.parent
        run = folder / "run"
        run.mkdir()
        path = run / "rows.jsonl"
        host = dict(
            mode="i9",
            cpu="synthetic i9-10900K",
            affinity=list(range(20)),
            pages=4096,
            thp="always [madvise] never",
        )
        for name in ("manifest.json", "sources.json"):
            shutil.copy(s.HERE / name, folder / name)
        (folder / "commit.txt").write_text("a" * 40)
        (folder / "rustc.txt").write_text("commit-hash: 58cf8f9c35b355199727627d07ae34a4e2846d67")
        (run / "machine.json").write_text(json.dumps(host))
        lines = []
        audit = []
        for arm in s.ARMS:
            for layout in s.LAYOUTS:
                audit.extend((arm + " " + layout, "233 cases, 220 errors, 13 direct successes"))
                for suffix in ("", "_audit"):
                    digest = hashlib.sha256((layout + arm + suffix).encode()).hexdigest()
                    lines.append(f"{digest}  {arm}/{layout}/transfer{suffix}")
        (run / "audit.txt").write_text("\n".join(audit))
        (folder / "binaries.sha256").write_text("\n".join(lines))
        passing = set(s.ARMS[1:])
        rows, cells = self.gate(passing)
        rows.extend(row(k, passing) for k in s.timing_plan(cells))
        self.assertEqual(len(rows), 3888)
        scores = s.replay(write(path, rows))
        self.assertTrue(all(x["verdict"] == "REVIEW" for x in scores.values()))
        for f in (
            "manifest.json",
            "sources.json",
            "commit.txt",
            "rustc.txt",
            "run/audit.txt",
            "binaries.sha256",
        ):
            file = folder / f
            data = file.read_bytes()
            file.write_bytes(data[1:])
            with self.assertRaises(ValueError):
                s.replay(path)
            file.write_bytes(data)
        (run / "machine.json").write_text(json.dumps(dict(host, mode="rehearsal")))
        with self.assertRaises(ValueError):
            s.replay(path)
        (run / "machine.json").write_text(json.dumps(host))
        for r in rows:
            if r["key"][4] == "base" and r["key"][1] == "default":
                r["binary"] = "f" * 64
        with self.assertRaises(ValueError):
            s.replay(write(path, rows))

    def test_opposing_movements(self):
        """A net traffic reduction alone cannot excuse higher reads for the ring."""
        _, cells = self.gate(set(s.ARMS[1:]))
        for i in range(12):
            r = cells["imc", "default", "x4", i]
            r["ring"]["reads"] = r["base"]["reads"] + 1
            r["ring"]["traffic"] = r["ring"]["reads"] + r["ring"]["writes"]
        self.assertEqual(s.gate(cells, "ring")[0], ["x4 traffic or faults"])
        self.assertFalse(s.gate(cells, "coverage")[0])

    def test_layout_and_peak(self):
        """Good pooled time does not rescue layout reversal or a peak breach."""
        rows, cells = self.gate({"ring"})
        rows.extend(row(k, {"ring"}) for k in s.timing_plan(cells))
        c = s.read(write(self.path, rows))
        for i in range(48):
            c["public", "jcc32", "x4", i]["ring"]["ns"] = 1001
        for i in range(24):
            c["public", "default", "random", i]["ring"]["peak"] = 1051
        self.assertEqual(s.verdict(c, "ring")["reasons"], ["x4 paid gain", "random guard"])

    def test_stop_on_no_gain(self):
        """Require paid speed after a successful mechanism check."""
        rows, cells = self.gate(set(s.ARMS[1:]))
        rows.extend(row(k, set()) for k in s.timing_plan(cells))
        ledger = s.read(write(self.path, rows))
        for a in s.ARMS[1:]:
            self.assertEqual(s.verdict(ledger, a)["verdict"], "STOP")


if __name__ == "__main__":
    unittest.main()
