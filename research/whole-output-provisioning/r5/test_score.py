#!/usr/bin/env python3
"""r5's scorer: r4's rules unchanged on r4's own rows, each new outcome, and each void condition."""

import copy
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "r4"))
import test_score as t4  # noqa: E402  (r4's: this file runs as __main__)

r4 = t4.score
_spec = importlib.util.spec_from_file_location("r5_score", HERE / "score.py")
score = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(score)
r4five = score.r4  # r4's module again, whose WANT the scorer may change


def rows(scale: dict | None = None, rss: dict | None = None) -> list[dict]:
    """r4's made-up rows, default build, less `bare` and `once`, with `api` and `reader` everywhere."""
    old = dict(r4.WANT)
    r4.WANT.update({c: ["0.5.35", "api", "into", "plain", "reader"] for c in old})
    try:
        out = [r for r in t4.rows(scale, rss) if r["build"] == "default"]
    finally:
        r4.WANT.update(old)
    out = [r for r in out if r["arm"] in score.WANT[r["cell"]]]
    for r in out:
        if r["arm"] == "reader":
            r["calls"] = [c | {"direct": 0, "warm": 0} for c in r["calls"]]
    return out


def classes(*a: dict, **k: dict) -> dict:
    return {q: c for q, c, _ in score.classify(r4five.group(rows(*a, **k)))}


class Rules(unittest.TestCase):
    def test_r4s_rules_give_r4s_answers(self) -> None:
        """Every shared question, class and reason, from the same rows by either scorer."""
        for scale in (
            {},
            {("x4, 4 threads", "plain", "first"): 3.18},
            {("text", "into", "later"): 1.2, ("random", "api", "later"): 1.3},
        ):
            all_rows = [r for r in t4.rows(scale) if r["build"] == "default"]
            full = {q: (c, w) for q, c, w in r4.classify(r4.group(all_rows))}
            less = [r for r in all_rows if r["arm"] not in ("bare", "once")]
            g = r4five.group(less)
            for cell in r4.FEW:  # (r4 had no `api` there)
                for (k, a), r in list(g["default", cell].items()):
                    if a == "0.5.35":
                        g["default", cell][k, "api"] = r
            for q, c, why in score.classify(g):
                if q not in full:
                    continue
                self.assertEqual(c, full[q][0], q)
                want = [w.split("; bare")[0] for w in full[q][1] if "made, used" not in w]
                self.assertEqual(why, want, q)

    def test_no_difference(self) -> None:
        c = classes({(w, "into", "later"): 0.85 for w in r4.WIKI})
        self.assertEqual(c["fallbacks"], "NO LOSS")
        self.assertEqual(c["decode_parallel, general route"], "UNCHANGED")

    def test_the_failure_that_r5_follows_is_still_one(self) -> None:
        c = classes({("x4, 4 threads", "plain", "first"): 1.05})
        self.assertEqual(c["fallbacks"], "SLOWER")

    def test_a_slower_general_route_of_the_existing_call(self) -> None:
        for cell in r4.FEW:
            for when in ("first", "later"):
                c = classes({(cell, "api", when): 1.05})
                self.assertEqual(c["decode_parallel, general route"], "SLOWER", (cell, when))
                self.assertEqual(c["decode_parallel"], "UNCHANGED")

    def test_the_reader_decides_nothing(self) -> None:
        for x in (0.5, 2.0):
            scale = {(c, "reader", w): x for c in score.WANT for w in ("first", "later")}
            self.assertEqual(classes(scale), classes())


class Void(unittest.TestCase):
    def judge(self, change: object) -> str:
        r = copy.deepcopy(rows())
        change(r)
        with tempfile.TemporaryDirectory() as d:
            p = Path(d)
            (p / "rows").write_text("\n".join(json.dumps(x) for x in r))
            (p / "want").write_text(json.dumps(t4.EXPECT))
            said = subprocess.run(
                [sys.executable, "-B", HERE / "score.py", "judge", p / "rows", p / "want"],
                capture_output=True, text=True, check=False,
            )  # fmt: skip
        self.assertEqual(said.stderr, "")
        return said.stdout

    def test_whole(self) -> None:
        said = self.judge(lambda r: None)
        self.assertNotIn("VOID", said)
        self.assertIn("ratio to the reader", said)

    def test_each_fault(self) -> None:
        def reader(r: list) -> dict:
            return next(x for x in r if x["arm"] == "reader")

        for change in (
            lambda r: reader(r)["calls"][0].update(hash="no"),
            lambda r: reader(r).update(workers=7),
            lambda r: reader(r).update(route="direct"),
            lambda r: r.remove(reader(r)),
            lambda r: r.pop(0),
            lambda r: r[2]["calls"][1].update(hash="no"),
            lambda r: r.extend([dict(r[0])]),
        ):
            self.assertTrue(self.judge(change).startswith("VOID"))


if __name__ == "__main__":
    unittest.main()
