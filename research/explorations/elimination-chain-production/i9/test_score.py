"""score.py's rule on synthetic attempts: python3 test_score.py"""

import json
import tempfile
import unittest
from pathlib import Path

import score


def attempt(d: Path, ratio=None, rss=None, sf=None, drop=None, bad_hash=None, exact=True):
    """A complete attempt: `ratio[(flavour, cell)]` cand/base wall (default 0.97 at wikidata/1T,
    1.0 elsewhere), `rss` likewise for cand's peak RSS factor, `sf[flavour]` the
    store_forward factor (0.5 by default; None leaves the event out)"""
    ratio, rss = ratio or {}, rss or {}
    sf = {"default": 0.5, "jcc32": 0.5} if sf is None else sf
    with open(d / "exactness.jsonl", "w") as fh:
        for i in range(16):
            fh.write(json.dumps({"ok": exact or i != 3}) + "\n")
    for f in score.FLAVOURS:
        for corpus, t, rounds in score.CELLS:
            key = f"{corpus}-{t}t"
            r = ratio.get((f, key), 0.97 if key == "wikidata-1t" else 1.0)
            lines = []
            for k in range(rounds):
                if drop == (f, key) and k == 5:
                    continue
                base = 1.0 + 0.01 * (k % 3)
                for arm, wall, kb in (("mibz2@/x/ab", base, 1000), ("mibz2", base * r, 1000 * rss.get((f, key), 1.0))):
                    h = "bad" if bad_hash == (f, key) and arm == "mibz2" and k == 0 else "h"
                    lines.append(json.dumps({"round": k, "arm": arm, "wall": wall, "cpu": wall, "rss_kb": kb,
                                             "hash": h, "out": 10, "termination": "success", "err": ""}))
            (d / f"runs-{f}-{key}.jsonl").write_text("\n".join(lines) + "\n")
    p = d / "perf"
    p.mkdir()
    for f in score.FLAVOURS:
        for arm in ("base", "cand"):
            for r in range(1, 6):
                rows = ["# started", "", "1000,,cycles,1,100.00,,", "<not counted>,,branch-misses,0,0,,"]
                if sf.get(f) is not None:
                    rows.append(f"{100 * (sf[f] if arm == 'cand' else 1)},,ld_blocks.store_forward,1,100.00,,")
                (p / f"{f}-{arm}-{r}.csv").write_text("\n".join(rows) + "\n")


class Rule(unittest.TestCase):
    def verdict(self, **kw):
        with tempfile.TemporaryDirectory() as t:
            attempt(Path(t), **kw)
            return score.score(Path(t))[1]

    def test_confirmed(self):
        v = self.verdict()
        self.assertTrue(v.startswith("CONFIRMED"), v)
        self.assertIn("store_forward cand/base default 0.500", v)

    def test_boundaries(self):
        self.assertTrue(self.verdict(ratio={("jcc32", "wikidata-1t"): 0.980}).startswith("CONFIRMED"))
        self.assertTrue(self.verdict(ratio={("jcc32", "wikidata-1t"): 0.983}).startswith("INCONCLUSIVE"))
        self.assertTrue(self.verdict(ratio={("jcc32", "wikidata-1t"): 0.985}).startswith("INCONCLUSIVE"))
        self.assertTrue(self.verdict(ratio={("default", "wikidata-1t"): 0.986}).startswith("STOP"))

    def test_store_forward_must_fall(self):
        self.assertTrue(self.verdict(sf={"default": 1.0, "jcc32": 0.5}).startswith("STOP: ld_blocks"))
        # unmeasured: the wall decides
        v = self.verdict(sf={})
        self.assertTrue(v.startswith("CONFIRMED") and "not measured" in v, v)

    def test_guards(self):
        v = self.verdict(ratio={("jcc32", "text-10t"): 1.006})
        self.assertTrue(v.startswith("GUARD FAILED") and "jcc32 text-10t" in v, v)
        self.assertTrue(self.verdict(ratio={("default", "wikidata-6t"): 1.005}).startswith("CONFIRMED"))
        v = self.verdict(rss={("default", "wikidata-1t"): 1.02})
        self.assertTrue(v.startswith("GUARD FAILED") and "peak RSS" in v, v)
        self.assertTrue(self.verdict(rss={("default", "text-1t"): 1.01}).startswith("CONFIRMED"))
        v = self.verdict(rss={("jcc32", "wikidata-10t"): 1.06})
        self.assertTrue(v.startswith("GUARD FAILED") and "peak RSS" in v, v)
        self.assertTrue(self.verdict(rss={("default", "wikidata-6t"): 1.05}).startswith("CONFIRMED"))

    def test_void(self):
        self.assertTrue(self.verdict(drop=("default", "text-1t")).startswith("VOID"))
        self.assertTrue(self.verdict(bad_hash=("jcc32", "wikidata-6t")).startswith("VOID"))
        self.assertTrue(self.verdict(exact=False).startswith("VOID: exactness"))

    def test_paired_median(self):
        with tempfile.TemporaryDirectory() as t:
            attempt(Path(t), ratio={("default", "wikidata-1t"): 0.9})
            rep, _ = score.score(Path(t))
            self.assertAlmostEqual(rep["cells"]["default"]["wikidata-1t"]["wall_ratio"], 0.9)


if __name__ == "__main__":
    unittest.main()
