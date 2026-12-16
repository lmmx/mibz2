"""Unit tests for `score.py` decision boundaries, guard gates, and end-to-end `verify()`."""

import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score  # noqa: E402


def make_pairs(scales, *, rss_scales=None, wall_scales=None, n=16):
    rss_scales = rss_scales or {}
    wall_scales = wall_scales or {}
    pairs = []
    for i in range(n):
        jitter = 1.0 + 0.001 * ((i % 3) - 1)
        row = {}
        for arm in score.ARMS:
            api = 0.160 * scales.get(arm, 1.0) * jitter
            read_s = 0.012 * jitter
            verify_s = 0.088 * jitter
            wall = (read_s + api + verify_s) * wall_scales.get(arm, 1.0) + 0.002
            row[arm] = {
                "read_s": read_s,
                "api_s": api,
                "verify_s": verify_s,
                "wall": wall,
                "cpu": 1.35 * scales.get(arm, 1.0) * jitter,
                "rss_kb": 950_000 * rss_scales.get(arm, 1.0),
            }
        pairs.append(row)
    return pairs


def make_by_file(primary_scales, *, guard_scales=None, primary_wall=None, primary_rss=None, guard_rss=None):
    guard_scales = guard_scales or {}
    guard_rss = guard_rss or {}
    out = {
        score.PRIMARY_FILE: make_pairs(
            primary_scales, wall_scales=primary_wall, rss_scales=primary_rss
        )
    }
    for g in score.GUARD_FILES:
        out[g] = make_pairs(guard_scales.get(g, {}), rss_scales=guard_rss.get(g, {}))
    return out


def write_synthetic_bundle(root: Path, plan: dict, pin: str, *, mutate=None):
    """Create a complete cooperative final bundle using exact whole-output `ab` JSONL schema (no `last_byte_s`)."""
    reg_digest = score.coop.registration_digest(plan)
    attempt = f"{score.RECIPE}/20261216T220000Z-{pin[:12]}"
    m = plan["measure"]
    exes = {m["ab"]: "a" * 64, **m["builds"]}
    machine = {
        "host": "i9-test",
        "kernel": "6.8.0",
        "files": m["files"],
        "executables": exes,
        "env": {
            "cpus_allowed": "0-19",
            "cores": 10,
            "core_cpus": [[i, i + 10] for i in range(10)],
            "cpu_quota": {"state": "max", "cpus": None},
            "machine": {
                "cpufreq_driver": "intel_pstate",
                "governor": "performance",
                "epp": "performance",
                "turbo": 1,
            },
        },
    }
    identity = {
        "recipe": score.RECIPE,
        "pin": pin,
        "registration": reg_digest,
        "attempt": attempt,
    }
    for b in range(plan["batches"]):
        samples = []
        for r, path, threads, arm_spec, pos in score.cm.expected_cells(
            plan, score.cm.batch_rounds(plan, b)
        ):
            arm_name = arm_spec.split("@")[0]
            scale = {"stock": 1.0, "u_only": 0.97, "u_o": 0.96, "p_u_s_o": 0.94}[arm_name]
            stem = Path(path).stem
            jitter = 1.0 + 0.001 * ((r % 3) - 1)
            read_s = 0.012 * jitter
            api_s = 0.160 * scale * jitter
            verify_s = 0.088 * jitter
            samples.append(
                {
                    "round": r,
                    "position": pos,
                    "arm": arm_spec,
                    "threads": threads,
                    "file": path,
                    "read_s": read_s,
                    "api_s": api_s,
                    "verify_s": verify_s,
                    "wall": read_s + api_s + verify_s + 0.002,
                    "cpu": 1.35 * scale * jitter,
                    "rss_kb": 950_000,
                    "hash": score.EXPECTED_HASHES[stem],
                    "termination": "success",
                }
            )
        rec = {
            "index": b,
            "identity": identity,
            "effort_seconds": 180.0,
            "machine": machine,
            "samples": samples,
        }
        if mutate is not None:
            mutate(b, rec)
        raw = json.dumps(rec, sort_keys=True).encode()
        (root / f"batch-{b:04d}.json").write_bytes(raw)
        (root / f"batch-{b:04d}.sha256").write_text(score.coop.digest(raw))

    (root / "plan.json").write_text(json.dumps(plan, sort_keys=True))
    (root / "roles.json").write_text(json.dumps(plan["roles"], sort_keys=True))
    (root / "identity.json").write_text(json.dumps(identity, sort_keys=True))
    (root / "completeness.json").write_text(
        json.dumps(
            score.coop.completeness(attempt, reg_digest, plan["batches"] - 1, plan["batches"]),
            sort_keys=True,
        )
    )


class ScoreTests(unittest.TestCase):
    def test_develop_pq_composed(self):
        bf = make_by_file({"stock": 1.0, "u_only": 0.985, "u_o": 0.975, "p_u_s_o": 0.950})
        self.assertEqual(score.decision(bf), "DEVELOP-PQ-COMPOSED")

    def test_develop_composed_when_tied_with_uo(self):
        bf = make_by_file({"stock": 1.0, "u_only": 0.985, "u_o": 0.960, "p_u_s_o": 0.960})
        self.assertEqual(score.decision(bf), "DEVELOP-COMPOSED")

    def test_develop_uo(self):
        bf = make_by_file({"stock": 1.0, "u_only": 0.985, "u_o": 0.965, "p_u_s_o": 0.995})
        self.assertEqual(score.decision(bf), "DEVELOP-U-O")

    def test_develop_uninit_only(self):
        bf = make_by_file({"stock": 1.0, "u_only": 0.970, "u_o": 0.995, "p_u_s_o": 0.995})
        self.assertEqual(score.decision(bf), "DEVELOP-UNINIT-ONLY")

    def test_retire_composition(self):
        bf = make_by_file({"stock": 1.0, "u_only": 0.995, "u_o": 1.002, "p_u_s_o": 1.005})
        self.assertEqual(score.decision(bf), "RETIRE-COMPOSITION")

    def test_memory_conflict(self):
        bf = make_by_file(
            {"stock": 1.0, "u_only": 0.995, "u_o": 0.995, "p_u_s_o": 0.950},
            primary_rss={"p_u_s_o": 1.12},
        )
        self.assertEqual(score.decision(bf), "MEMORY-CONFLICT")

    def test_wall_conflict(self):
        bf = make_by_file(
            {"stock": 1.0, "u_only": 0.995, "u_o": 0.995, "p_u_s_o": 0.950},
            primary_wall={"p_u_s_o": 1.08},
        )
        self.assertEqual(score.decision(bf), "WALL-CONFLICT")

    def test_guard_conflict(self):
        bf = make_by_file(
            {"stock": 1.0, "u_only": 0.995, "u_o": 0.995, "p_u_s_o": 0.950},
            guard_scales={"text": {"p_u_s_o": 1.08}},
        )
        self.assertEqual(score.decision(bf), "GUARD-CONFLICT")

    def test_verify_whole_output_without_last_byte_s(self):
        plan = json.loads(score.REG.read_text())
        pin = "1" * 40
        with tempfile.TemporaryDirectory() as td:
            write_synthetic_bundle(Path(td), plan, pin)
            by_file = score.verify(Path(td), plan, pin)
            self.assertEqual(score.decision(by_file), "DEVELOP-PQ-COMPOSED")

    def test_verify_rejects_wrong_hash_and_impossible_timing(self):
        plan = json.loads(score.REG.read_text())
        pin = "2" * 40
        with tempfile.TemporaryDirectory() as td:
            def bad_hash(_b, rec):
                for s in rec["samples"]:
                    if Path(s["file"]).stem == score.PRIMARY_FILE:
                        s["hash"] = "deadbeef00000000"

            write_synthetic_bundle(Path(td), plan, pin, mutate=bad_hash)
            with self.assertRaisesRegex(ValueError, "wrong hash"):
                score.verify(Path(td), plan, pin)
        with tempfile.TemporaryDirectory() as td:
            write_synthetic_bundle(
                Path(td),
                plan,
                pin,
                mutate=lambda b, rec: rec["samples"][0].__setitem__("wall", 0.01)
                if b == 0
                else None,
            )
            with self.assertRaisesRegex(ValueError, "impossible timing"):
                score.verify(Path(td), plan, pin)


if __name__ == "__main__":
    unittest.main()
