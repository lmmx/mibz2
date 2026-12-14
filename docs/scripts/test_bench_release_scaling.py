"""The release lineage (bench_release_scaling.lineage): every release against every other,
from pairwise release-scaling runs with lbzip2 as the anchor in each.

    python3 docs/scripts/test_bench_release_scaling.py
"""

import json
import math
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_release_scaling as brs  # noqa: E402

ANCHOR = "lbzip2 2.5"
# each round's multiplicative noise, the same pattern in every arm but shifted per arm
NOISE = [0.01, -0.01, 0.02, -0.02, 0.0, 0.015, -0.015, 0.005, -0.005, 0.0]


def write_run(root: Path, name: str, new: str, old: str, walls: dict, cpu="CPU A", date="2026-11-01"):
    """A run of three arms; walls maps an arm's label to its wall time per thread count."""
    d = root / name
    d.mkdir()
    old_arm = f"mibz2@/build-v{old}/ab"
    arms = {"mibz2": new, old_arm: old, "lbzip2": ANCHOR}
    meta = {"date": date, "cpu": cpu, "cpus": 4, "cores": 4, "ref": "mibz2", "arms": arms,
            "rounds": len(NOISE), "threads": sorted(walls[new])}
    (d / "meta.json").write_text(json.dumps(meta))
    lines = []
    for k, (arm, label) in enumerate(arms.items()):
        for t, w in walls[label].items():
            for i, e in enumerate(NOISE):
                wall = w * math.exp(NOISE[(i + 3 * k) % len(NOISE)])
                lines.append(json.dumps({"round": i, "corpus": "c", "threads": t, "arm": arm,
                                         "wall": wall, "out": 1e8, "hash": "h", "err": ""}))
    (d / "runs.jsonl").write_text("\n".join(lines) + "\n")
    return d


class Lineage(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_recovers_ratios_chain_and_closure(self):
        # true walls relative to lbzip2 at 1 thread: 2.0, 1.6, 1.0; at 2: 1.8, 1.2, 0.9
        rel = {"0.1.0": {1: 2.0, 2: 1.8}, "0.2.0": {1: 1.6, 2: 1.2}, "0.3.0": {1: 1.0, 2: 0.9}}
        lb = {1: 1.0, 2: 0.5}
        walls = lambda r: {t: rel[r][t] * lb[t] for t in lb}  # noqa: E731
        # 0.2.0 drifts by 2% between its two runs, at 1 thread only
        drifted = {1: walls("0.2.0")[1] * 1.02, 2: walls("0.2.0")[2]}
        dirs = [
            write_run(self.root, "a", "0.2.0", "0.1.0", {"0.2.0": walls("0.2.0"), "0.1.0": walls("0.1.0"), ANCHOR: lb}),
            write_run(self.root, "b", "0.3.0", "0.2.0", {"0.3.0": walls("0.3.0"), "0.2.0": drifted, ANCHOR: lb}, date="2026-11-02"),
            # another machine: never combined with the first
            write_run(self.root, "c", "0.3.0", "0.2.0", {"0.3.0": walls("0.3.0"), "0.2.0": walls("0.2.0"), ANCHOR: lb}, cpu="CPU B"),
        ]
        out = brs.lineage(dirs)
        self.assertEqual(len(out), 1, "a machine with only two releases makes no lineage")
        g = out[0]
        self.assertEqual(g["cpu"], "CPU A")
        self.assertEqual(g["releases"], ["0.1.0", "0.2.0", "0.3.0"])
        self.assertEqual([r["id"] for r in g["runs"]], ["a", "b"])
        p1, p2 = g["per_thread"]["1"], g["per_thread"]["2"]
        # x is log(release wall / lbzip2 wall); the oldest over the newest
        self.assertAlmostEqual(math.exp(p2["x"][0] - p2["x"][2]), 2.0, places=5)
        self.assertAlmostEqual(math.exp(p1["x"][0] - p1["x"][2]), 2.0, places=5)
        self.assertEqual(p1["n"], [1, 2, 1])
        # 0.2.0 is pooled from its two runs: between 1.6 and 1.6 * 1.02
        self.assertTrue(math.log(1.6) < p1["x"][1] < math.log(1.6 * 1.02))
        # the chain multiplies the direct pairs: 1.6/1.0 then 1.6*1.02/1.0
        self.assertAlmostEqual(math.exp(p1["chain"][2]), 2.0 / 1.0 * 1.02, places=5)
        self.assertAlmostEqual(math.exp(p2["chain"][2]), 2.0, places=5)
        # the closure residual is the drift, later run minus earlier
        (c1,), (c2,) = p1["closure"], p2["closure"]
        self.assertEqual((c1["release"], c1["runs"]), ("0.2.0", ["a", "b"]))
        self.assertAlmostEqual(c1["d"], math.log(1.02), places=5)
        self.assertAlmostEqual(c2["d"], 0.0, places=5)
        self.assertAlmostEqual(p2["anchor_mbps"], 1e8 / 0.5 / 1e6, places=0)

    def test_newest_first_orders_versions_numerically(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            walls = {v: {1: 1.0} for v in ("0.5.8", "0.5.9", "0.5.10")} | {ANCHOR: {1: 2.0}}
            for new, old in (("0.5.9", "0.5.8"), ("0.5.10", "0.5.9")):
                write_run(root, f"2026-11-21-cpu-{new}", new, old, walls, date="2026-11-21")
            write_run(root, "2026-11-19-cpu-0.5.8", "0.5.8", "0.5.9", walls, date="2026-11-19")
            names = [d.name for d in brs.newest_first(list(root.iterdir()))]
            self.assertEqual(names, ["2026-11-21-cpu-0.5.10", "2026-11-21-cpu-0.5.9", "2026-11-19-cpu-0.5.8"])

    def test_recorded_runs(self):
        """The recorded i9 runs reproduce the coordinator's figures for 0.2.1 over 0.3.0.

        The figures come from the runs up to and including 0.3.0's. A later run pools further
        readings of the same releases and so moves the estimates; it is left out, so that this
        stays a reproduction of those exact figures.
        """
        upto = "2026-11-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.3.0"
        dirs = sorted(
            p for p in brs.RUNS.glob("*/") if (p / "meta.json").exists() and p.name <= upto
        )
        g = next((g for g in brs.lineage(dirs) if "i9-10900K" in g["cpu"] and g["corpus"] == "wikidata"), None)
        if g is None or not {"0.2.1", "0.3.0"} <= set(g["releases"]):
            self.skipTest("the i9 runs are not recorded here")
        i, j = g["releases"].index("0.2.1"), g["releases"].index("0.3.0")
        anchor = {1: 1.319, 4: 1.406, 10: 1.329, 20: 1.311}
        chain = {1: 1.335, 4: 1.403, 10: 1.303, 20: 1.240}
        for t in anchor:
            p = g["per_thread"][str(t)]
            self.assertAlmostEqual(math.exp(p["x"][i] - p["x"][j]), anchor[t], places=3)
            self.assertAlmostEqual(math.exp(p["chain"][j] - p["chain"][i]), chain[t], places=3)



class DecodeParallel(unittest.TestCase):
    """The whole-output decode_parallel record, kept apart from the streaming reader's runs."""

    def test_recorded_0526_matches_its_bundle(self):
        d = brs.DP_RUNS / "2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.26"
        if not d.exists():
            self.skipTest("the 0.5.26 decode_parallel record is not here")
        import json
        meta = json.loads((d / "meta.json").read_text())
        self.assertEqual(meta["source"]["sha256"],
                         "2027a69e50df858b8fc6b59fc5d0c7587e6f70f983513ae13efa35be1d925e91")
        cells = {(c["corpus"], c["threads"]): c for c in json.loads((d / "cells.json").read_text())}
        self.assertEqual(len(cells), 18)
        # the scorer's figures (frontier/deltas/2026-12-14-release-0-5-26-decode-parallel-fail.md)
        self.assertEqual(cells[("wikidata", 10)]["wall_ratio"], [0.7846, 0.7624, 0.8075])
        self.assertEqual(cells[("text", 2)]["wall_ratio"], [1.0322, 1.0086, 1.0564])
        samples = (d / "samples.jsonl").read_text().splitlines()
        self.assertEqual(len(samples), 576)
        section = brs.dp_section(d)
        self.assertIn("in-binary A/B", section)
        self.assertIn("| 10 | 1,861 | 2,409 |", section)

    def test_hero_whole_section_keeps_the_scorers_figures(self):
        """The hero's Whole-output mode shows the 0.5.26 A/B as scored, labelled in-binary."""
        d = brs.DP_RUNS / "2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.26"
        if not d.exists():
            self.skipTest("the 0.5.26 decode_parallel record is not here")
        r = brs.dp_run_data(d)
        self.assertEqual((r["ref"], r["arms"], r["kind"]), ("0.5.26", ["0.5.26", "0.5.25"], "in-binary"))
        w = r["corpora"]["wikidata"]
        self.assertEqual(w["threads"], [2, 4, 8, 10, 12, 20])
        self.assertEqual((w["mbps"]["0.5.26"][10], w["mbps"]["0.5.25"][10]), (2409.0, 1860.7))
        # 0.5.25's wall against 0.5.26's: the inverse of the scored 0.7846 [0.7624, 0.8075]
        est, lo, hi = w["change"]["0.5.25"][10]
        self.assertAlmostEqual(est, (1 / 0.7846 - 1) * 100, places=1)
        self.assertTrue(lo < est < hi)
        self.assertAlmostEqual(lo, (1 / 0.8075 - 1) * 100, places=1)
        self.assertTrue(w["same_bytes"])
        self.assertIn("in-binary A/B", r["note"])

    def test_recorded_whole_runs_form_their_own_lineage(self):
        """A recorded whole-output run is read as a streaming run is, and only such runs chain."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            walls = {"0.5.26": {4: 1.0, 10: 0.5}, "0.5.27": {4: 0.9, 10: 0.4},
                     "0.5.28": {4: 0.8, 10: 0.35}, ANCHOR: {4: 0.6, 10: 0.3}}
            a = write_run(root, "a", "0.5.27", "0.5.26", walls, date="2026-12-15")
            b = write_run(root, "b", "0.5.28", "0.5.27", walls, date="2026-12-20")
            # a screen's in-binary A/B beside them: carried, never in a lineage
            screen = brs.DP_RUNS / "2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.26"
            old_runs = brs.DP_RUNS
            try:
                if screen.exists():
                    import shutil
                    shutil.copytree(screen, root / screen.name)
                brs.DP_RUNS = root
                dirs = brs.dp_dirs()
                self.assertEqual(dirs[:2], [b, a])
                r = brs.dp_run_data(b)
                self.assertEqual((r["ref"], r["kind"]), ("0.5.28", "releases"))
                self.assertIn("hash pass", r["timed"])
                lin = brs.lineage([d for d in dirs if (d / "runs.jsonl").exists()])
                self.assertEqual(len(lin), 1)
                self.assertEqual(lin[0]["releases"], ["0.5.26", "0.5.27", "0.5.28"])
                self.assertNotIn(screen.name, [x["id"] for x in lin[0]["runs"]])
            finally:
                brs.DP_RUNS = old_runs

    def test_dp_record_is_not_a_release_scaling_run(self):
        """No decode_parallel record sits in bench/release-scaling/, whose runs feed the curves."""
        self.assertFalse([p for p in brs.RUNS.glob("*/") if (p / "cells.json").exists()])


if __name__ == "__main__":
    unittest.main()
