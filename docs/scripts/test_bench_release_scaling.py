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


def write_run(
    root: Path, name: str, new: str, old: str, walls: dict, cpu="CPU A", date="2026-11-01"
):
    """A run of three arms; walls maps an arm's label to its wall time per thread count."""
    d = root / name
    d.mkdir()
    old_arm = f"mibz2@/build-v{old}/ab"
    arms = {"mibz2": new, old_arm: old, "lbzip2": ANCHOR}
    meta = {
        "date": date,
        "cpu": cpu,
        "cpus": 4,
        "cores": 4,
        "ref": "mibz2",
        "arms": arms,
        "rounds": len(NOISE),
        "threads": sorted(walls[new]),
    }
    (d / "meta.json").write_text(json.dumps(meta))
    lines = []
    for k, (arm, label) in enumerate(arms.items()):
        for t, w in walls[label].items():
            for i, e in enumerate(NOISE):
                wall = w * math.exp(NOISE[(i + 3 * k) % len(NOISE)])
                lines.append(
                    json.dumps(
                        {
                            "round": i,
                            "corpus": "c",
                            "threads": t,
                            "arm": arm,
                            "wall": wall,
                            "out": 1e8,
                            "hash": "h",
                            "err": "",
                        }
                    )
                )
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
            write_run(
                self.root,
                "a",
                "0.2.0",
                "0.1.0",
                {"0.2.0": walls("0.2.0"), "0.1.0": walls("0.1.0"), ANCHOR: lb},
            ),
            write_run(
                self.root,
                "b",
                "0.3.0",
                "0.2.0",
                {"0.3.0": walls("0.3.0"), "0.2.0": drifted, ANCHOR: lb},
                date="2026-11-02",
            ),
            # another machine: never combined with the first
            write_run(
                self.root,
                "c",
                "0.3.0",
                "0.2.0",
                {"0.3.0": walls("0.3.0"), "0.2.0": walls("0.2.0"), ANCHOR: lb},
                cpu="CPU B",
            ),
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
            self.assertEqual(
                names, ["2026-11-21-cpu-0.5.10", "2026-11-21-cpu-0.5.9", "2026-11-19-cpu-0.5.8"]
            )

    def test_a_run_recovered_late_does_not_displace_the_newest_release(self):
        # 0.5.29's runs were recorded on 16 December, after 0.5.30's on the 15th: the view
        # opens on the newest release, never on the most recently dated run
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            walls = {v: {1: 1.0} for v in ("0.5.27", "0.5.28", "0.5.29", "0.5.30")} | {
                ANCHOR: {1: 2.0}
            }
            write_run(root, "2026-12-15-cpu-0.5.30", "0.5.30", "0.5.29", walls, date="2026-12-15")
            write_run(root, "2026-12-16-cpu-0.5.29", "0.5.29", "0.5.28", walls, date="2026-12-16")
            write_run(root, "2026-12-15-cpu-0.5.28", "0.5.28", "0.5.27", walls, date="2026-12-15")
            names = [d.name for d in brs.newest_first(list(root.iterdir()))]
            self.assertEqual(
                names, ["2026-12-15-cpu-0.5.30", "2026-12-16-cpu-0.5.29", "2026-12-15-cpu-0.5.28"]
            )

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
        g = next(
            (g for g in brs.lineage(dirs) if "i9-10900K" in g["cpu"] and g["corpus"] == "wikidata"),
            None,
        )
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
        self.assertEqual(
            meta["source"]["sha256"],
            "2027a69e50df858b8fc6b59fc5d0c7587e6f70f983513ae13efa35be1d925e91",
        )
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

    def test_recorded_0526_feeds_the_hero(self):
        """The hero's decode_parallel view reads the 0.5.26 record with the scorer's figures."""
        d = brs.DP_RUNS / "2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.26"
        if not d.exists():
            self.skipTest("the 0.5.26 decode_parallel record is not here")
        r = brs.dp_data(d)
        self.assertEqual((r["new"], r["old"], r["kind"]), ("0.5.26", "0.5.25", "in-binary"))
        self.assertEqual(list(r["corpora"]), ["wikidata", "text", "random"])
        w = r["corpora"]["wikidata"]
        self.assertEqual(w["mbps"]["0.5.26"]["10"], 2409.0)
        self.assertEqual(w["mbps"]["0.5.25"]["10"], 1860.7)
        self.assertEqual(w["change"]["10"], [-21.54, -23.76, -19.25])
        self.assertTrue(w["same_bytes"])
        self.assertNotIn("api", w)  # recorded before the harness's spans
        self.assertEqual(
            r["source"]["sha256"],
            "2027a69e50df858b8fc6b59fc5d0c7587e6f70f983513ae13efa35be1d925e91",
        )

    def test_release_run_record_chains_onto_an_ab_record(self):
        """A release-against-release run (runs.jsonl) reads like a scored A/B and chains onto it."""
        src = brs.DP_RUNS / "2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.26"
        if not src.exists():
            self.skipTest("the 0.5.26 decode_parallel record is not here")
        import shutil

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            shutil.copytree(src, root / src.name)
            d = root / "2026-12-20-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.27"
            d.mkdir()
            old_arm = "mibz2-whole@/build-v0.5.26/ab"
            meta = {
                "date": "2026-12-20",
                "cpu": "Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz",
                "cpus": 20,
                "cores": 10,
                "ref": "mibz2-whole",
                "arms": {"mibz2-whole": "0.5.27", old_arm: "0.5.26"},
                "rounds": len(NOISE),
            }
            (d / "meta.json").write_text(json.dumps(meta))
            lines = []
            for t in (2, 10):
                for i, e in enumerate(NOISE):
                    for k, (arm, wall) in enumerate(((old_arm, 0.1), ("mibz2-whole", 0.08))):
                        w = wall * math.exp(NOISE[(i + 3 * k) % len(NOISE)])
                        lines.append(
                            json.dumps(
                                {
                                    "round": i,
                                    "corpus": "wikidata",
                                    "threads": t,
                                    "arm": arm,
                                    "wall": w,
                                    "cpu": w * t,
                                    "rss_kb": 300000 + 1024 * k,
                                    "api_s": w - 0.03,
                                    "verify_s": 0.02,
                                    "out": 2e8,
                                    "hash": "h",
                                    "err": "",
                                }
                            )
                        )
            (d / "runs.jsonl").write_text("\n".join(lines) + "\n")
            saved = brs.DP_RUNS
            brs.DP_RUNS = root
            try:
                recs = brs.dp_records()
                runs = [brs.dp_data(x) for x in recs]
                section = brs.dp_section(d)
            finally:
                brs.DP_RUNS = saved
        self.assertEqual([r["new"] for r in runs], ["0.5.27", "0.5.26"])  # newest first
        r = runs[0]
        self.assertEqual((r["old"], r["kind"]), ("0.5.26", "releases"))
        w = r["corpora"]["wikidata"]
        self.assertEqual(w["threads"], [2, 10])
        self.assertAlmostEqual(w["mbps"]["0.5.27"]["10"], 2e8 / 0.08 / 1e6, delta=30)
        self.assertLess(w["change"]["10"][2], 0)  # faster, its interval below zero
        self.assertAlmostEqual(w["rss_delta_mib"]["10"], 1.0)
        self.assertIn("| 10 |", section)
        # the harness's spans, in both releases: decode_parallel's call alone, and the check
        self.assertAlmostEqual(w["api"]["mbps"]["0.5.27"]["10"], 2e8 / 0.05 / 1e6, delta=150)
        self.assertEqual(w["api"]["verify_ms"]["0.5.26"]["10"], 20.0)
        self.assertLess(w["api"]["change"]["10"][0], w["change"]["10"][0])
        g = next(g for g in brs.dp_lineage(runs) if g["corpus"] == "wikidata")
        self.assertEqual(g["releases"], ["0.5.25", "0.5.26", "0.5.27"])
        self.assertEqual(sorted(g["per_thread"], key=int), ["2", "10"])  # threads both records ran
        p = g["per_thread"]["10"]
        # throughput since 0.5.25: the two links' wall ratios multiplied, inverted
        expect = 1 / ((1 + w["change"]["10"][0] / 100) * (1 - 0.2154)) - 1
        self.assertAlmostEqual(p[2]["since"][0] / 100, expect, places=3)
        self.assertLess(p[2]["since"][1], p[2]["since"][0])
        # each release's MB/s from the newest record that ran it
        self.assertEqual(p[1]["from"], d.name)
        self.assertEqual(p[0]["mb"], 1860.7)

    def test_gap_ends_the_chain(self):
        """Records that do not follow on (a release missing between them) are not chained."""
        a = {
            "id": "a",
            "cpu": "X",
            "new": "0.3.0",
            "old": "0.2.0",
            "rounds": 10,
            "corpora": {
                "c": {
                    "threads": [1],
                    "mbps": {"0.3.0": {"1": 2.0}, "0.2.0": {"1": 1.0}},
                    "change": {"1": [-50.0, -51.0, -49.0]},
                }
            },
        }
        b = {
            "id": "b",
            "cpu": "X",
            "new": "0.1.5",
            "old": "0.1.0",
            "rounds": 10,
            "corpora": {
                "c": {
                    "threads": [1],
                    "mbps": {"0.1.5": {"1": 1.0}, "0.1.0": {"1": 1.0}},
                    "change": {"1": [0.0, -1.0, 1.0]},
                }
            },
        }
        g = brs.dp_lineage([a, b])
        self.assertEqual([x["releases"] for x in g], [["0.2.0", "0.3.0"]])
        self.assertAlmostEqual(g[0]["per_thread"]["1"][1]["since"][0], 100.0)

    def test_asset_carries_decode_parallel_apart(self):
        """The hero's asset keeps decode_parallel in its own section, never among the streaming runs."""
        brs.main()
        asset = json.loads(brs.ASSET.read_text())
        dp = asset["decode_parallel"]
        self.assertEqual(bool(dp["runs"]), bool(brs.dp_records()))
        # each section from its own directory (a record's id is its directory's name there)
        self.assertEqual({r["id"] for r in dp["runs"]}, {p.name for p in brs.dp_records()})
        self.assertTrue(all((brs.RUNS / r["id"] / "runs.jsonl").exists() for r in asset["runs"]))
        self.assertFalse([r for r in asset["runs"] if any("whole" in a for a in r["arms"])])

    def test_dp_record_is_not_a_release_scaling_run(self):
        """No decode_parallel record sits in bench/release-scaling/, whose runs feed the curves."""
        self.assertFalse([p for p in brs.RUNS.glob("*/") if (p / "cells.json").exists()])

    def test_in_memory_record_feeds_its_own_view(self):
        """The in-memory reader's records sit in their own asset section with every arm and both
        deliveries' changes; the milestone is the screen's 6.30 GB/s cell; nothing leaks elsewhere."""
        brs.main()
        asset = json.loads(brs.ASSET.read_text())
        im = asset["in_memory"]["runs"]
        self.assertEqual({r["id"] for r in im}, {p.name for p in brs.im_records()})
        screen = next(r for r in im if r["kind"] == "screen")
        x4 = screen["corpora"]["wikidata-x4"]
        self.assertEqual(x4["bytes"], 838_800_784)
        self.assertEqual(set(x4["mbps"]), {"inmem", "inmem_lent", "mem", "mem_lent"})
        ms = screen["milestone"]
        self.assertAlmostEqual(x4["mbps"][ms["arm"]][str(ms["threads"])] / 1000, 6.30, places=2)
        self.assertLess(x4["change"]["lent"]["10"][2], 0)  # faster beyond noise
        # IDs are directory names within a view. All three jobs can finish on
        # the same host and date at the same release, giving the same name.
        self.assertEqual(im, [brs.im_data(p) for p in brs.im_records()])
        for r in asset["runs"] + asset["decode_parallel"]["runs"]:
            self.assertNotIn("release", r)  # only in-memory records name one release
            for corpus in r["corpora"].values():
                self.assertTrue(set(brs.IM_ARMS).isdisjoint(corpus["mbps"]))
        self.assertIn("838,800,784 bytes of output", brs.IM_OUT.read_text())


if __name__ == "__main__":
    unittest.main()
