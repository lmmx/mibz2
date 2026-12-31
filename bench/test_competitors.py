#!/usr/bin/env python3
"""The i9 comparison's plan, reuse and completeness rules (bench/competitors.py). No timing.

    python3 bench/test_competitors.py
"""

import argparse
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import competitors as c  # noqa: E402


def rows(plan, corpora, rounds, contract="stream"):
    """A complete run's records."""
    return [{"corpus": x, "threads": 1 if d in c.SINGLE else t, "arm": c.arm(d, contract, "/alt/ab", "/conf/ab"), "round": r,
             "termination": "success", "err": "", "out": 5, "hash": "h", "api_s": 1.0}
            for counts, names in plan for t in counts for d in names if d not in c.SINGLE or t == 1
            for x in corpora for r in range(rounds)]


class Plan(unittest.TestCase):
    """What is run."""

    def test_every_cell_once(self):
        for reused in ([], [1, 2, 4, 8, 10, 12, 16, 20], [3]):
            cells = [(t, d) for counts, names in c.groups(list(c.THREADS), reused) for t in counts for d in names
                     if d not in c.SINGLE or t == 1]
            want = {(t, d) for t in c.THREADS for d in c.PARALLEL if not (d == "lbzip2" and t in reused)} | {(1, d) for d in c.SINGLE}
            self.assertEqual(len(cells), len(set(cells)))
            self.assertEqual(set(cells), want)

    def test_arms(self):
        self.assertEqual(c.arm("mibz2", "stream", "/a", "/b"), "mibz2")
        self.assertEqual(c.arm("pbz2", "stream", "/a", "/b"), "pbz2")
        self.assertEqual(c.arm("pbz2", "whole", "/a", "/b"), "pbz2-whole@/a")
        self.assertEqual(c.arm("lbzip2-rs", "stream", "/a", "/b"), "lbzip2-rs@/b")
        for d in c.PARALLEL + c.SINGLE:
            for contract in ("stream", "whole"):
                self.assertEqual(c.decoder(c.arm(d, contract, "/a", "/b")), d)

    def test_confined_to_exactly_t_cpus(self):
        script = c.confined_script(Path("/bin/echo"), [f"{i},{i + 10}" for i in range(10)])
        for t in range(11, 21):
            line = next(x for x in script.splitlines() if x.strip().startswith(f"{t})"))
            cpus = line.split("-c ")[1].split()[0].split(",")
            self.assertEqual(len(set(cpus)), t)
            self.assertLessEqual({str(i) for i in range(10)}, set(cpus))
        self.assertNotIn(" 10)", script)
        with tempfile.TemporaryDirectory() as tmp:
            f = Path(tmp, "ab")
            f.write_text(script)
            said = subprocess.run(["sh", str(f), "child", "lbzip2-rs", "4"], capture_output=True, text=True, check=True)
        self.assertEqual(said.stdout, "child lbzip2-rs 4\n")


class Record(unittest.TestCase):
    """What is refused."""

    def setUp(self):
        self.plan = c.groups([1, 2], [])
        self.rows = rows(self.plan, ("a",), 2)

    def problems(self, rs, contract="stream"):
        return c.problems(rs, self.plan, ("a",), 2, contract)

    def test_complete(self):
        self.assertEqual(self.problems(self.rows), [])

    def test_refused(self):
        for what, change in (("missing", lambda r: r.pop()), ("repeated", lambda r: r.append(r[0])),
                             ("failed", lambda r: r[0].update(termination="timeout")),
                             ("different outputs", lambda r: r[0].update(hash="x")),
                             ("unplanned", lambda r: r.append({**r[0], "threads": 7}))):
            rs = [dict(r) for r in self.rows]
            change(rs)
            self.assertTrue(any(what in p for p in self.problems(rs)), what)
        del self.rows[0]["api_s"]
        self.assertTrue(any("api_s" in p for p in self.problems(self.rows, "whole")))

    def test_readback_takes_only_the_registered_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            rec = Path(tmp, "recorded")
            rec.mkdir()
            meta = {"date": "2027-01-01", "name": "stream-wikidata", "release": "9.9.9", "complete": True,
                    "threads": list(range(1, 21)), "rounds": 10, "settle_s": c.registered_settle(), "sample_ms": 10,
                    "cpu": "Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz"}
            (rec / "runs.jsonl").write_text("{}\n")
            old, c.RECORDS = c.RECORDS, Path(tmp, "out")
            self.addCleanup(setattr, c, "RECORDS", old)
            args = argparse.Namespace(bundle=Path(tmp), evidence="p@s")
            for other in ({"complete": False}, {"threads": [1, 2]}, {"rounds": 1}, {"settle_s": 0}, {"sample_ms": 0},
                          {"cpu": "Intel(R) Xeon(R) 6975P-C"}, {"name": "stream-pattern-onebyte-runs", "rounds": 5}):
                (rec / "meta.json").write_text(json.dumps({**meta, **other}))
                with self.assertRaises(c.Failure, msg=other):
                    c.readback(args)
            (rec / "meta.json").write_text(json.dumps(meta))
            c.readback(args)
            got = json.loads(Path(tmp, "out", "2027-01-01-stream-wikidata-9.9.9", "meta.json").read_text())
            self.assertEqual(got["evidence"], "p@s")
            with self.assertRaises(c.Failure):
                c.readback(args)

    def test_a_failed_run_is_bundled(self):
        """In a process of its own: `run` takes over its output."""
        with tempfile.TemporaryDirectory() as tmp:
            code = f"""
import argparse, sys
sys.path.insert(0, {str(Path(c.__file__).parent)!r})
from pathlib import Path
import competitors as c
real, c.ROOT = c.ROOT, Path({tmp!r})
(c.ROOT / "bench").mkdir()
(c.ROOT / "bench/bundle.sh").write_text((real / "bench/bundle.sh").read_text())
def timed(a, work, out):
    raise c.Failure("the check failed")
c.timed = timed
c.run(argparse.Namespace(name="stream-wikidata", release="v9"))
"""
            said = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True)
            self.assertNotEqual(said.returncode, 0)
            bundles = list(Path(tmp, "target/competitors").glob("*.tar.gz"))
            self.assertEqual(len(bundles), 1, said.stderr)
            listed = subprocess.run(["tar", "-tzf", bundles[0]], capture_output=True, text=True, check=True).stdout
            self.assertIn("failure.txt", listed)
            self.assertIn("console.log", listed)


class Reuse(unittest.TestCase):
    """0.5.41's own bench-release-scaling record."""

    def test_only_an_equal_contract(self):
        d = sorted(c.SCALING.glob("*-0.5.41"))[-1]
        meta = json.loads((d / "meta.json").read_text())
        args = ["0.5.41", meta["cpu"], meta["files"]["wikidata"]["sha256"], "2.5", 2]
        self.assertEqual(c.reusable(*args), (d.name, [1, 2, 4, 8, 10, 12, 16, 20]))
        for i, other in enumerate(["0.5.999", "another CPU", "0" * 64, "2.6", 0]):
            self.assertEqual(c.reusable(*args[:i], other, *args[i + 1:]), (None, []))


if __name__ == "__main__":
    unittest.main()
