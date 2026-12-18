"""Synthetic completeness and falsification tests for the registered pool screen."""

from __future__ import annotations

import random
import unittest
from copy import deepcopy

import analyse
import study


def grid(cell="vm"):
    count = study.BLOCKS[cell]
    admitted = count // 2
    raw, norm = [], []
    for rnd in range(study.ROUNDS[cell]):
        arms = list(study.ARMS)
        random.Random(study.SEED * 1000 + rnd).shuffle(arms)
        for order, arm in enumerate(arms):
            workers = study.THREADS[cell] - 1
            if arm == "paid-whole":
                workers = 0
            elif arm == "paid-stream":
                workers = 8 if cell == "i9" else 3
            row = dict(
                round=rnd,
                order=order,
                position=len(raw),
                arm=arm,
                observed=arm,
                termination="success",
                requested_threads=study.THREADS[cell],
                workers=workers,
                window=workers * 4,
                loans=count if arm.endswith("-lend") or "D" in arm else 0,
                hash=study.INPUTS[cell][3],
                out=study.INPUTS[cell][2],
                wall={"wake-read": 0.99, "C": 0.96, "E": 0.9, "CE": 0.8}.get(arm, 1.0),
                user_s=3.0,
                sys_s=0.25,
                maxrss_kib=34000,
                perf=None,
            )
            if cell == "i9":
                row["perf"] = {
                    "scope": "timed-pass",
                    "events": {
                        key: {"value": 100, "enabled_pct": 100}
                        for key in ("cycles", "ref-cycles", "instructions", "LLC-load-misses")
                    },
                }
            if arm in study.SCREEN:
                copy = "C" in arm and "E" not in arm
                recorded = [admitted + 1, 0, 0, admitted, 1]
                routes = [admitted - 1, 1, 0, 0]
                row.update(
                    blocks=count,
                    stores=[100, 200, 300, 400, 500],
                    distinct=[10, 15, 20, 12],
                    emitted_bytes=500,
                    record_routes=routes.copy(),
                    routes=[0, 0, 0, admitted] if "E" in arm else routes,
                    record_c=recorded.copy(),
                    construction=[0, admitted, 1, 0, 0] if "C" in arm else recorded,
                    real_smr=[count if p not in arm else 0 for p in "SMR"],
                    replay_smr=[count if p in arm else 0 for p in "SMR"],
                    locks_scm=[0, 0, 0],
                    phase_ns=[0 if "C" in arm else 10, 0 if "C" in arm else 2, 8, 1 if copy else 0],
                    edge_bytes=1024 if copy else 0,
                )
                norm.append(
                    {
                        "round": rnd,
                        "ideal": list(arm) if arm != "none" else [],
                        **{k: row[k] for k in ("wall", "termination", "hash", "out")},
                    }
                )
            raw.append(row)
    return raw, norm


class Audit(unittest.TestCase):
    def test_pairs_and_paid(self):
        vm = analyse.report("vm", *grid())
        self.assertEqual(vm["direct"], ["C", "E"])
        self.assertEqual(vm["complementary"], ["CE"])
        self.assertEqual(vm["prioritise"], "CE")
        self.assertEqual(len(vm["pair_log_contrasts"]), 15)
        self.assertFalse(vm["advance_wake_to_production_comparison"])
        result = analyse.report("i9", *grid("i9"))
        self.assertTrue(result["advance_wake_to_production_comparison"])

    def test_missing_duplicate_and_normalized_drift(self):
        raw, norm = grid()
        for broken in (raw[:-1], raw + [raw[0]], [raw[0], *raw[:-1]], raw[::-1]):
            with self.assertRaises(ValueError):
                analyse.report("vm", broken, norm)
        with self.assertRaises(ValueError):
            analyse.report("vm", raw, norm[:-1])
        norm[1]["wall"] *= 2
        with self.assertRaises(ValueError):
            analyse.report("vm", raw, norm)

    def test_output_ownership_and_measurement(self):
        raw, norm = grid()
        for key, bad in (
            ("out", 1),
            ("hash", "wrong"),
            ("termination", "timeout"),
            ("wall", True),
            ("wall", float("nan")),
            ("wall", 0),
            ("wall", -1),
            ("requested_threads", 10),
            ("observed", "none"),
            ("workers", 4),
            ("window", 1),
            ("loans", 0),
            ("user_s", -1),
            ("maxrss_kib", 0),
            ("maxrss_kib", True),
            ("round", False),
        ):
            sample = deepcopy(raw)
            next(r for r in sample if r["arm"] == "wake-lend")[key] = bad
            with self.subTest(key=key, value=bad), self.assertRaises(ValueError):
                analyse.report("vm", sample, norm)

    def test_phase_accounting(self):
        raw, norm = grid()
        for arm, key, value in (
            ("E", "routes", [215, 0, 0, 0]),
            ("C", "routes", [215, 0, 0, 0]),
            ("C", "edge_bytes", 0),
            ("C", "locks_scm", [0, 1, 0]),
            ("C", "phase_ns", [4, 0, 1, 1]),
            ("C", "construction", [0, 215, 0, 0, 0]),
            ("CE", "edge_bytes", 1024),
            ("S", "replay_smr", [430, 0, 0]),
            ("M", "real_smr", [431, 1, 431]),
            ("R", "distinct", [10, 15, 20, 13]),
            ("D", "stores", [100, 200, 300, 400, 499]),
        ):
            sample = deepcopy(raw)
            next(r for r in sample if r["arm"] == arm)[key] = value
            with self.subTest(arm=arm, key=key), self.assertRaises(ValueError):
                analyse.report("vm", sample, norm)

    def test_physical_counter_guards(self):
        raw, norm = grid("i9")
        for key, bad in (("enabled_pct", 99.8), ("value", None), ("value", 0)):
            sample = deepcopy(raw)
            sample[0]["perf"]["events"]["instructions"][key] = bad
            with self.assertRaises(ValueError):
                analyse.report("i9", sample, norm)
        sample = deepcopy(raw)
        sample[0]["perf"]["events"].pop("cycles")
        with self.assertRaises(ValueError):
            analyse.report("i9", sample, norm)
        sample = deepcopy(raw)
        sample[0]["perf"]["scope"] = "whole-process"
        with self.assertRaises(ValueError):
            analyse.report("i9", sample, norm)
        for row in raw:
            if row["arm"] == "C":
                row["perf"]["events"]["cycles"]["value"] = 106
        with self.assertRaises(ValueError):
            analyse.report("i9", raw, norm)

    def test_physical_control_and_memory(self):
        raw, norm = grid("i9")
        for row in raw:
            if row["arm"] == "wake-read":
                row["maxrss_kib"] *= 2
        self.assertFalse(analyse.report("i9", raw, norm)["advance_wake_to_production_comparison"])
        for row in raw:
            if row["arm"] == "real-default":
                row["wall"] = 0.9
        with self.assertRaises(ValueError):
            analyse.report("i9", raw, norm)


if __name__ == "__main__":
    unittest.main()
