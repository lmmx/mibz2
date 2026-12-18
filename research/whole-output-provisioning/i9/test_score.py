#!/usr/bin/env python3
"""Synthetic unit tests for bench-direct-prefault-i9 score.py. No measured samples."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import score
from score import cm, coop


class TestDirectPrefaultScore(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name)
        self.plan = p = json.loads(score.REG.read_text())
        self.pin = "1" * 40
        self.identity = {"registration": coop.registration_digest(p), "pin": self.pin}
        self.final = coop.completeness(
            score.RECIPE + "/fixture",
            self.identity["registration"],
            p["batches"] - 1,
            p["batches"],
        )
        self.rows = self._build_rows(wikidata_scale=0.92)

    def _build_rows(
        self,
        *,
        wikidata_scale: float = 0.92,
        used_direct_override: dict[tuple[str, str], bool] | None = None,
        mpw_override: dict[str, int] | None = None,
    ) -> list[dict]:
        used_direct_override = used_direct_override or {}
        mpw_override = mpw_override or {}
        p = self.plan
        m = p["measure"]
        out = []
        for b in range(p["batches"]):
            machine = dict(
                files=m["files"].copy(),
                executables={m["ab"]: "b" * 64, **m["builds"]},
                host="fixture",
                kernel="test",
                machine="x86_64",
            )
            samples = []
            raw = []
            for r, f, t, a, pos in cm.expected_cells(p, cm.batch_rounds(p, b)):
                name = Path(f).stem
                short = score.arm_short(a)
                is_mpw = short in score.MPW_ARMS
                used_direct = used_direct_override.get((name, short), True)
                if name == "wikidata":
                    base_api = 0.146 * (1.0 + 0.002 * (r % 3))
                    api = base_api * wikidata_scale if is_mpw else base_api
                    sys_s = 0.25 if is_mpw else 0.36
                    minflt = 210_000
                    vm_peak = 1200 * 1024
                    rss = 871 * 1024
                else:
                    api = 0.050 * (1.0 + 0.002 * (r % 3))
                    sys_s = 0.04 if is_mpw else 0.05
                    minflt = 15_000
                    vm_peak = 300 * 1024
                    rss = 80 * 1024

                srec = dict(
                    round=r,
                    file=f,
                    threads=t,
                    arm=a,
                    position=pos,
                    termination="success",
                    hash=score.EXPECT_HASH[name],
                    cpu=1.40 if is_mpw else 1.52,
                    wall=api + 0.025,
                    read_s=0.004,
                    api_s=api,
                    verify_s=0.015,
                    rss_kb=rss,
                )
                rrec = dict(
                    round=r,
                    corpus=name,
                    threads=t,
                    arm=a,
                    out=score.EXPECT_BYTES[name],
                    hash=score.EXPECT_HASH[name],
                    wall=srec["wall"],
                    cpu=srec["cpu"],
                    rss_kb=rss,
                    user_s=srec["cpu"] - sys_s,
                    sys_s=sys_s,
                    minflt=minflt,
                    majflt=0,
                    vm_hwm_kib=rss,
                    vm_peak_kib=vm_peak,
                    anon_huge_kib=0,
                    thp_enabled="madvise",
                    thp_defrag="madvise",
                    glibc_tunables="",
                    used_direct=used_direct,
                    mpw_min_cap=mpw_override.get(short, score.MPW_ARMS.get(short, 0)),
                )
                samples.append(srec)
                raw.append(rrec)
            out.append(
                dict(
                    index=b,
                    identity=self.identity,
                    effort_seconds=300,
                    machine=machine,
                    samples=samples,
                    raw=raw,
                )
            )
        return out

    def run_verify(self, rows: list[dict] | None = None) -> dict:
        rows = self.rows if rows is None else rows
        for name, record in (
            ("identity", self.identity),
            ("plan", self.plan),
            ("roles", self.plan["roles"]),
            ("completeness", self.final),
        ):
            (self.path / f"{name}.json").write_text(json.dumps(record))
        for b, row in enumerate(rows):
            data = json.dumps(row).encode()
            path = self.path / f"batch-{b:04d}.json"
            path.write_bytes(data)
            path.with_suffix(".sha256").write_text(hashlib.sha256(data).hexdigest())
        return score.verify(self.path, self.plan, self.pin)

    def test_established_gain(self) -> None:
        coop.validate(self.plan)
        self.assertFalse(cm.validate_measure(self.plan))
        res = self.run_verify()
        status, _ = score.classify_contrast(res["contrasts"][score.CONTRAST])
        self.assertEqual(status, "ESTABLISHED-GAIN")

    def test_slower(self) -> None:
        res = self.run_verify(self._build_rows(wikidata_scale=1.06))
        status, _ = score.classify_contrast(res["contrasts"][score.CONTRAST])
        self.assertEqual(status, "SLOWER")

    def test_not_established(self) -> None:
        res = self.run_verify(self._build_rows(wikidata_scale=1.0))
        status, _ = score.classify_contrast(res["contrasts"][score.CONTRAST])
        self.assertEqual(status, "NOT-ESTABLISHED")

    def test_refused_direct_on_primary_fails_closed(self) -> None:
        rows = self._build_rows(
            used_direct_override={
                ("wikidata", "direct-plain"): False,
                ("wikidata", "direct-worker-mpw"): False,
            }
        )
        with self.assertRaises(ValueError):
            self.run_verify(rows)

    def test_wrong_mpw_min_cap_fails_closed(self) -> None:
        rows = self._build_rows(mpw_override={"direct-worker-mpw": 0})
        with self.assertRaises(ValueError):
            self.run_verify(rows)


if __name__ == "__main__":
    unittest.main()
