"""Hermetic tests for bench/stream_split.py's reading (multistream-head-split): no i9, no build."""

import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import stream_split as ss  # noqa: E402


def raw_lines(file, ratio_by_c, par_ms=100.0, sweep_ms=None, rounds=ss.ROUNDS, drop=None):
    """Synthetic --raw lines: split = ratio * parallel each round (ratio a list or a constant)."""
    out = []
    for c in ss.THREADS:
        ratios = ratio_by_c.get(c, 1.0)
        for r in range(rounds):
            q = ratios[r] if isinstance(ratios, list) else ratios
            for kind, ms in (("parallel", par_ms), ("split", par_ms * q)):
                if drop == (c, kind, r):
                    continue
                out.append(
                    json.dumps(
                        {
                            "file": file + ".bz2",
                            "kind": kind,
                            "threads": c,
                            "parallel_threads": c - 1,
                            "round": r,
                            "ms": ms,
                        }
                    )
                )
    for k in ss.SWEEP:
        for r in range(rounds):
            ms = (sweep_ms or {}).get(k, 100.0 + k)
            out.append(
                json.dumps(
                    {
                        "file": file + ".bz2",
                        "kind": "sweep",
                        "threads": k,
                        "parallel_threads": k,
                        "round": r,
                        "ms": ms,
                    }
                )
            )
    return out


FILES = ["textx4-ms400k", "textx4-ms900k"]


def results_for(r400, r900):
    lines = raw_lines(FILES[0], {10: r400}) + raw_lines(FILES[1], {10: r900})
    return ss.analyse(lines, FILES)


class Interval(unittest.TestCase):
    def test_order_statistics(self):
        iv = ss.order_interval([9, 1, 8, 2, 7, 3, 6, 4, 5])
        self.assertEqual((iv["lo"], iv["median"], iv["hi"]), (2, 5, 8))

    def test_wrong_count_is_void(self):
        with self.assertRaises(ss.InvalidRun):
            ss.order_interval([1.0] * 8)


class Verdict(unittest.TestCase):
    def test_pass_on_upper_bound(self):
        # nine ratios whose 8th smallest is 0.85: PASS; one outlier above it is tolerated
        r = [0.70, 0.72, 0.74, 0.76, 0.78, 0.80, 0.82, 0.85, 1.20]
        self.assertEqual(ss.verdict(results_for(r, 1.0))[0], "PASS")

    def test_upper_bound_just_above_is_not_pass(self):
        r = [0.70, 0.72, 0.74, 0.76, 0.78, 0.80, 0.82, 0.851, 1.20]
        self.assertEqual(ss.verdict(results_for(r, 1.0))[0], "NARROW")

    def test_stop_needs_both_text_files(self):
        hi = [0.94, 0.95, 0.96, 0.97, 0.98, 0.99, 1.0, 1.01, 1.02]
        self.assertEqual(ss.verdict(results_for(hi, hi))[0], "STOP")
        low = [0.90, 0.94, 0.96, 0.97, 0.98, 0.99, 1.0, 1.01, 1.02]
        self.assertEqual(ss.verdict(results_for(hi, low))[0], "NARROW")

    def test_ratio_is_paired_by_round(self):
        # the split is fast exactly when decode_parallel is slow: paired ratios are 1.0
        lines = []
        for f in FILES:
            for c in ss.THREADS:
                for r in range(ss.ROUNDS):
                    ms = 50.0 + 10 * r
                    for kind in ("parallel", "split"):
                        lines.append(
                            json.dumps(
                                {
                                    "file": f + ".bz2",
                                    "kind": kind,
                                    "threads": c,
                                    "parallel_threads": c - 1,
                                    "round": r,
                                    "ms": ms,
                                }
                            )
                        )
            lines += [x for x in raw_lines(f, {}) if '"sweep"' in x]
        res = ss.analyse(lines, FILES)
        self.assertEqual(res[FILES[0]]["cells"]["10"]["ratio"]["median"], 1.0)


class Analyse(unittest.TestCase):
    def test_missing_round_is_void(self):
        lines = raw_lines(FILES[0], {}, drop=(10, "split", 4))
        with self.assertRaises(ss.InvalidRun):
            ss.analyse(lines, FILES[:1])

    def test_best_shipped(self):
        sweep = {k: 200.0 for k in ss.SWEEP} | {6: 80.0}
        res = ss.analyse(raw_lines(FILES[0], {10: 0.9}, par_ms=100.0, sweep_ms=sweep), FILES[:1])
        self.assertEqual(res[FILES[0]]["best_shipped"], {"k": 6, "ms": 80.0})
        self.assertAlmostEqual(res[FILES[0]]["split_c10_over_best_shipped"], 90.0 / 80.0)


class Attribution(unittest.TestCase):
    def test_lifecycle_term(self):
        occ = {
            "results": [
                {
                    "threads": 9,
                    "timeline": {
                        "complete_rounds": 1,
                        "span_s": 0.1,
                        "s.reading": 0.3,
                        "w.decoding": 0.5,
                    },
                }
            ],
            "runs": [
                {"threads": 9, "mode": "off", "line": "wall=0.120 cpu=1 plan=teams2"},
                {"threads": 9, "mode": "off", "line": "wall=0.110 cpu=1 plan=teams2"},
                {"threads": 9, "mode": "off", "line": "wall=0.130 cpu=1 plan=teams2"},
            ],
        }
        import tempfile

        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
            json.dump(occ, f)
        (row,) = ss.occupancy_attribution(f.name, {9: 70.0})
        self.assertAlmostEqual(row["S_ms"], 30.0)
        self.assertAlmostEqual(row["W_over_k_ms"], 50.0)
        self.assertAlmostEqual(row["L_occupancy_ms"], 70.0)
        self.assertAlmostEqual(row["L_decode_parallel_ms"], 20.0)
        self.assertEqual(row["plan"], "teams2")


if __name__ == "__main__":
    unittest.main()
