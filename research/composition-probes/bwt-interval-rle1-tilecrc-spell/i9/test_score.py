"""Unit and end-to-end bundle tests for i9/score.py (whole-output contract, no last_byte_s)."""
import json
from pathlib import Path
import tempfile
import unittest

import score


def _make_sample(api_s, wall, cpu, rss_kb, read_s=0.01, verify_s=0.01):
    return {
        "api_s": api_s,
        "read_s": read_s,
        "verify_s": verify_s,
        "wall": wall,
        "cpu": cpu,
        "rss_kb": rss_kb,
        "termination": "success",
        "err": "",
    }


def _make_grid(fused_mul=0.94, qbase_mul=1.0, qearly_mul=1.0, guard_mul=None):
    guard_mul = guard_mul or {}
    by_file = {}
    for stem in (score.PRIMARY_FILE, *score.GUARD_FILES):
        pairs = []
        for r in range(16):
            jitter = 1.0 + ((r % 4) - 1.5) * 0.002
            gm = guard_mul.get(stem, {})
            fu = gm.get("fused", fused_mul if stem == score.PRIMARY_FILE else 1.0)
            qb = gm.get("qbase", qbase_mul if stem == score.PRIMARY_FILE else 1.0)
            qe = gm.get("qearly", qearly_mul if stem == score.PRIMARY_FILE else 1.0)
            pairs.append(
                {
                    "stock": _make_sample(0.170 * jitter, 0.210 * jitter, 1.20 * jitter, 900_000),
                    "fused": _make_sample(0.170 * fu * jitter, 0.210 * fu * jitter, 1.20 * fu * jitter, 900_000),
                    "qbase": _make_sample(0.170 * qb * jitter, 0.210 * qb * jitter, 1.20 * qb * jitter, 895_000),
                    "qearly": _make_sample(0.170 * qe * jitter, 0.210 * qe * jitter, 1.20 * qe * jitter, 894_000),
                }
            )
        by_file[stem] = pairs
    return by_file


def build_synthetic_bundle(root_dir, plan, pin, templates_by_arm=None, mutate=None):
    """Build a complete schema-2 cooperative bundle using whole-output child samples (no last_byte_s)."""
    bundle = Path(root_dir)
    reg_digest = score.coop.registration_digest(plan)
    attempt = f"{score.RECIPE}/20261216T220000Z-{pin[:12]}"
    identity = {
        "pin": pin,
        "registration": reg_digest,
        "host": "test-i9",
        "machine": "x86_64",
        "kernel": "6.8.0",
        "affinity": list(range(10)),
        "python": "3.12",
    }
    m = plan["measure"]
    executables = {m["ab"]: "a" * 64, **m["builds"]}
    machine = {
        "host": "test-i9",
        "kernel": "6.8.0",
        "machine": "x86_64",
        "executables": executables,
        "files": dict(m["files"]),
        "env": {
            "cpus_allowed": "0-9",
            "cores": 10,
            "core_cpus": [[i] for i in range(10)],
            "cpu_quota": {"state": "max", "cpus": None},
            "machine": {
                "cpufreq_driver": "intel_pstate",
                "governor": "performance",
                "epp": "performance",
                "turbo": True,
            },
        },
    }
    (bundle / "plan.json").write_text(json.dumps(plan))
    (bundle / "identity.json").write_text(json.dumps(identity))
    (bundle / "roles.json").write_text(json.dumps(plan["roles"]))
    (bundle / "completeness.json").write_text(
        json.dumps(score.coop.completeness(attempt, reg_digest, plan["batches"] - 1, plan["batches"]))
    )
    for b in range(plan["batches"]):
        rounds = score.cm.batch_rounds(plan, b)
        samples = []
        for rnd, path, threads, arm_spec, pos in score.cm.expected_cells(plan, rounds):
            arm_name = arm_spec.split("@")[0]
            stem = Path(path).stem
            jitter = 1.0 + ((rnd % 4) - 1.5) * 0.002
            mul = {"stock": 1.0, "fused": 0.94, "qbase": 0.96, "qearly": 0.92}[arm_name]
            if templates_by_arm and arm_name in templates_by_arm:
                base = dict(templates_by_arm[arm_name])
                base.pop("last_byte_s", None)
                sample = {
                    **base,
                    "round": rnd,
                    "file": path,
                    "threads": threads,
                    "arm": arm_spec,
                    "position": pos,
                    "hash": score.EXPECTED_HASHES[stem],
                    "termination": "success",
                    "err": "",
                }
            else:
                api_s = round(0.170 * (mul if stem == score.PRIMARY_FILE else 1.0) * jitter, 6)
                read_s = 0.008
                verify_s = 0.012
                wall = round(read_s + api_s + verify_s + 0.004, 4)
                sample = {
                    "round": rnd,
                    "file": path,
                    "threads": threads,
                    "arm": arm_spec,
                    "position": pos,
                    "api_s": api_s,
                    "read_s": read_s,
                    "verify_s": verify_s,
                    "wall": wall,
                    "cpu": round(1.2 * mul * jitter, 4),
                    "rss_kb": 900_000,
                    "hash": score.EXPECTED_HASHES[stem],
                    "termination": "success",
                    "err": "",
                }
            samples.append(sample)
        row = {
            "index": b,
            "identity": identity,
            "machine": machine,
            "effort_seconds": 450.0,
            "overran": False,
            "samples": samples,
        }
        if mutate is not None:
            mutate(b, row)
        raw = json.dumps(row).encode()
        (bundle / f"batch-{b:04d}.json").write_bytes(raw)
        (bundle / f"batch-{b:04d}.sha256").write_text(score.coop.digest(raw))
    return bundle


class ScoreTests(unittest.TestCase):
    def test_advance_qearly_beats_fused(self):
        grid = _make_grid(fused_mul=0.95, qbase_mul=0.97, qearly_mul=0.92)
        self.assertEqual(score.decision(grid), "ADVANCE-QEARLY-BEATS-FUSED")

    def test_advance_qearly_vs_stock_when_slower_than_fused(self):
        grid = _make_grid(fused_mul=0.92, qbase_mul=0.97, qearly_mul=0.94)
        self.assertEqual(score.decision(grid), "ADVANCE-QEARLY-VS-STOCK")

    def test_advance_qbase_when_qearly_fails_guard(self):
        grid = _make_grid(
            fused_mul=0.94, qbase_mul=0.96, qearly_mul=0.94, guard_mul={"text-x8": {"qearly": 1.08}}
        )
        self.assertEqual(score.decision(grid), "ADVANCE-QBASE")

    def test_hold_when_neither_beats_2pct_threshold(self):
        grid = _make_grid(fused_mul=0.94, qbase_mul=0.99, qearly_mul=0.985)
        self.assertEqual(score.decision(grid), "HOLD")

    def test_hold_when_both_regress_guard(self):
        grid = _make_grid(
            fused_mul=0.94,
            qbase_mul=0.95,
            qearly_mul=0.93,
            guard_mul={"random": {"qbase": 1.09, "qearly": 1.09}},
        )
        self.assertEqual(score.decision(grid), "HOLD")

    def test_verify_end_to_end_without_last_byte_s(self):
        plan = json.loads(score.REG.read_bytes())
        pin = "1" * 40
        with tempfile.TemporaryDirectory() as td:
            bundle = build_synthetic_bundle(td, plan, pin)
            by_file = score.verify(bundle, plan, pin)
            text = score.report(by_file)
            self.assertIn("VERDICT: ADVANCE-QEARLY-BEATS-FUSED", text)
            self.assertIn("qearly/fused=", text)
            self.assertIn("fused/stock=", text)

    def test_verify_rejects_missing_api_s(self):
        plan = json.loads(score.REG.read_bytes())
        pin = "2" * 40

        def drop_api(b, row):
            if b == 0:
                del row["samples"][0]["api_s"]

        with tempfile.TemporaryDirectory() as td:
            bundle = build_synthetic_bundle(td, plan, pin, mutate=drop_api)
            with self.assertRaises(ValueError):
                score.verify(bundle, plan, pin)

    def test_verify_rejects_impossible_timing(self):
        plan = json.loads(score.REG.read_bytes())
        pin = "3" * 40

        def bad_wall(b, row):
            if b == 0:
                row["samples"][0]["wall"] = 0.001

        with tempfile.TemporaryDirectory() as td:
            bundle = build_synthetic_bundle(td, plan, pin, mutate=bad_wall)
            with self.assertRaises(ValueError):
                score.verify(bundle, plan, pin)

    def test_verify_rejects_hash_mismatch(self):
        plan = json.loads(score.REG.read_bytes())
        pin = "4" * 40

        def bad_hash(b, row):
            if b == 0:
                row["samples"][0]["hash"] = "0000000000000000"

        with tempfile.TemporaryDirectory() as td:
            bundle = build_synthetic_bundle(td, plan, pin, mutate=bad_hash)
            with self.assertRaises(ValueError):
                score.verify(bundle, plan, pin)

    def test_verify_rejects_batch_overrun(self):
        plan = json.loads(score.REG.read_bytes())
        pin = "5" * 40

        def overrun(b, row):
            if b == 0:
                row["effort_seconds"] = plan["batch_seconds"] + 1.0

        with tempfile.TemporaryDirectory() as td:
            bundle = build_synthetic_bundle(td, plan, pin, mutate=overrun)
            with self.assertRaises(ValueError):
                score.verify(bundle, plan, pin)


if __name__ == "__main__":
    unittest.main()
