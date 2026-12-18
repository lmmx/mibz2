#!/usr/bin/env python3
"""Unit tests for bench-direct-prefault-i9 scorer and fail-closed verification."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import score


def _fake_bundle(
    root: Path,
    plan: dict,
    pin: str,
    *,
    api_scale: dict[str, float] | None = None,
    used_direct_override: dict[tuple[str, str], bool] | None = None,
    mpw_override: dict[str, int] | None = None,
) -> Path:
    api_scale = api_scale or {}
    used_direct_override = used_direct_override or {}
    mpw_override = mpw_override or {}

    reg_sha = score.coop.registration_digest(plan)
    attempt = f"{score.RECIPE}/20261218T230000Z-{pin[:12]}"
    bundle = root / "bundle"
    bundle.mkdir()
    (bundle / "plan.json").write_text(json.dumps(plan))
    (bundle / "roles.json").write_text(json.dumps(plan["roles"]))
    identity = {
        "recipe": score.RECIPE,
        "pin": pin,
        "registration": reg_sha,
        "attempt": attempt,
    }
    (bundle / "identity.json").write_text(json.dumps(identity))
    comp = score.coop.completeness(attempt, reg_sha, plan["batches"] - 1, plan["batches"])
    (bundle / "completeness.json").write_text(json.dumps(comp))

    m = plan["measure"]
    machine = {
        "files": m["files"],
        "executables": {
            m["ab"]: "0" * 64,
            **m["builds"],
        },
        "env": {
            "cpus_allowed": "0-19",
            "cores": 10,
            "core_cpus": "0-19",
            "cpu_quota": {"state": "max", "cpus": 20},
            "machine": {
                "cpufreq_driver": "intel_pstate",
                "governor": "performance",
                "epp": "performance",
                "turbo": 1,
            },
        },
    }

    batch_receipts = []
    for b in range(plan["batches"]):
        samples = []
        raw = []
        rounds = score.cm.batch_rounds(plan, b)
        for r in rounds:
            for file_path in m["files"]:
                name = Path(file_path).stem
                for arm in m["arms"]:
                    short = score.arm_short(arm)
                    scale = api_scale.get(name, 1.0) if short == "direct-worker-mpw" else 1.0
                    base_api = 0.140 if name == "wikidata" else 0.020
                    api_s = base_api * scale * (1.0 + 0.002 * (r % 3))
                    read_s = 0.005
                    verify_s = 0.015 if name == "wikidata" else 0.002
                    wall = read_s + api_s + verify_s + 0.001
                    sys_s = 0.250 if short == "direct-worker-mpw" else 0.350
                    user_s = 1.150
                    cpu = user_s + sys_s
                    rss_kb = 890_000 if name == "wikidata" else 80_000
                    s = {
                        "round": r,
                        "arm": arm,
                        "threads": 10,
                        "file": file_path,
                        "termination": "success",
                        "hash": score.EXPECT_HASH[name],
                        "read_s": read_s,
                        "api_s": api_s,
                        "verify_s": verify_s,
                        "wall": wall,
                        "cpu": cpu,
                        "rss_kb": rss_kb,
                    }
                    raw_row = {
                        "round": r,
                        "arm": arm,
                        "threads": 10,
                        "corpus": name,
                        "out": score.EXPECT_BYTES[name],
                        "user_s": user_s,
                        "sys_s": sys_s,
                        "minflt": 210_000 if name == "wikidata" else 12_000,
                        "majflt": 0,
                        "vm_hwm_kib": rss_kb,
                        "vm_peak_kib": rss_kb + 120_000,
                        "anon_huge_kib": 0,
                        "thp_enabled": "madvise",
                        "thp_defrag": "madvise",
                        "glibc_tunables": "",
                        "used_direct": used_direct_override.get((name, short), True),
                        "mpw_min_cap": mpw_override.get(
                            short, score.MPW_ARMS.get(short, 0)
                        ),
                    }
                    samples.append(s)
                    raw.append(raw_row)
        batch_obj = {
            "index": b,
            "registration": reg_sha,
            "machine": machine,
            "effort_seconds": 300.0,
            "samples": samples,
            "raw": raw,
        }
        bfile = f"batch-{b:04d}.json"
        bbytes = json.dumps(batch_obj).encode()
        (bundle / bfile).write_bytes(bbytes)
        batch_receipts.append(
            {
                "index": b,
                "registration": reg_sha,
                "file": bfile,
                "sha256": hashlib.sha256(bbytes).hexdigest(),
                "effort_seconds": 300.0,
                "overran": False,
            }
        )
    (bundle / "batches.json").write_text(json.dumps(batch_receipts))
    return bundle


class TestDirectPrefaultScore(unittest.TestCase):
    def setUp(self) -> None:
        self.plan = json.loads(score.REG.read_text())
        self.pin = self.plan["roles"]["candidate"]

    def test_established_gain(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            bundle = _fake_bundle(Path(td), self.plan, self.pin, api_scale={"wikidata": 0.92})
            res = score.verify(bundle, self.plan, self.pin)
            status, _ = score.classify_contrast(res["contrasts"][score.CONTRAST])
            self.assertEqual(status, "ESTABLISHED-GAIN")

    def test_slower(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            bundle = _fake_bundle(Path(td), self.plan, self.pin, api_scale={"wikidata": 1.06})
            res = score.verify(bundle, self.plan, self.pin)
            status, _ = score.classify_contrast(res["contrasts"][score.CONTRAST])
            self.assertEqual(status, "SLOWER")

    def test_not_established(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            bundle = _fake_bundle(Path(td), self.plan, self.pin, api_scale={"wikidata": 1.0})
            res = score.verify(bundle, self.plan, self.pin)
            status, _ = score.classify_contrast(res["contrasts"][score.CONTRAST])
            self.assertEqual(status, "NOT-ESTABLISHED")

    def test_refused_direct_on_primary_fails_closed(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            bundle = _fake_bundle(
                Path(td),
                self.plan,
                self.pin,
                used_direct_override={("wikidata", "direct-plain"): False, ("wikidata", "direct-worker-mpw"): False},
            )
            with self.assertRaises(ValueError):
                score.verify(bundle, self.plan, self.pin)

    def test_wrong_mpw_min_cap_fails_closed(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            bundle = _fake_bundle(
                Path(td),
                self.plan,
                self.pin,
                mpw_override={"direct-worker-mpw": 0},
            )
            with self.assertRaises(ValueError):
                score.verify(bundle, self.plan, self.pin)


if __name__ == "__main__":
    unittest.main()
