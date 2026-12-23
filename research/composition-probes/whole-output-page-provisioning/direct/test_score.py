#!/usr/bin/env python3
"""Synthetic unit tests for bench-direct-output-hugetlb-i9 score.py. No measured samples."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import score
from score import cm, coop


class TestDirectOutputHugetlbScore(unittest.TestCase):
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
        self.rows = []
        m = p["measure"]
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
                is_huge = short in score.HUGETLB_ARMS
                used_direct = name in ("wikidata", "text-x8")
                if name == "wikidata":
                    api = {"direct-plain": 0.146, "direct-hugetlb": 0.131}[short]
                    sys_s = 0.30 if is_huge else 1.35
                    minflt = 7000 if is_huge else 210000
                    vm_peak = 1500 * 1024
                    anon_huge = 800 * 1024 if is_huge else 0
                    rss = 920 * 1024
                else:
                    api = 0.050
                    sys_s = 0.02 if is_huge else 0.05
                    minflt = 1200 if is_huge else 15000
                    vm_peak = 300 * 1024
                    anon_huge = 20 * 1024 if is_huge else 0
                    rss = 80 * 1024

                srec = dict(
                    round=r,
                    file=f,
                    threads=t,
                    arm=a,
                    position=pos,
                    termination="success",
                    hash=score.EXPECT_HASH[name],
                    cpu=3.5 if is_huge else 5.0,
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
                    anon_huge_kib=anon_huge,
                    thp_enabled="madvise",
                    thp_defrag="madvise",
                    glibc_tunables="glibc.malloc.hugetlb=1" if is_huge else "",
                    used_direct=used_direct,
                )
                samples.append(srec)
                raw.append(rrec)
            self.rows.append(
                dict(
                    index=b,
                    identity=self.identity,
                    effort_seconds=300,
                    machine=machine,
                    samples=samples,
                    raw=raw,
                )
            )

    def run_verify(self) -> dict:
        for name, record in (
            ("identity", self.identity),
            ("plan", self.plan),
            ("roles", self.plan["roles"]),
            ("completeness", self.final),
        ):
            (self.path / f"{name}.json").write_text(json.dumps(record))
        for b, row in enumerate(self.rows):
            data = json.dumps(row).encode()
            path = self.path / f"batch-{b:04d}.json"
            path.write_bytes(data)
            path.with_suffix(".sha256").write_text(hashlib.sha256(data).hexdigest())
        return score.verify(self.path, self.plan, self.pin)

    def test_valid_bundle_and_contrasts(self) -> None:
        coop.validate(self.plan)
        self.assertFalse(cm.validate_measure(self.plan))
        res = self.run_verify()
        self.assertEqual(res["thp_enabled"], "madvise")
        status, _ = score.classify_contrast(res["contrasts"][score.CONTRAST])
        self.assertEqual(status, "ESTABLISHED-GAIN")
        p = res["contrasts"][score.CONTRAST][score.PRIMARY]
        self.assertLess(p["minflt"]["point"], 0.05)
        self.assertIn("us per fault removed", score.trap_split(p))

    def test_rejects_wrong_tunable_or_dispatch_or_thp_drift(self) -> None:
        r0 = self.rows[0]["raw"][0]
        # Flip GLIBC_TUNABLES on one arm
        old = r0["glibc_tunables"]
        r0["glibc_tunables"] = "glibc.malloc.hugetlb=1" if old == "" else ""
        with self.assertRaises(ValueError):
            self.run_verify()
        r0["glibc_tunables"] = old

        # Route differs between the two arms of one pair (any file)
        old_p = r0["used_direct"]
        r0["used_direct"] = not old_p
        with self.assertRaises(ValueError):
            self.run_verify()
        r0["used_direct"] = old_p

        # Direct route refused on the primary cell in both arms of a pair
        prim = [
            r
            for r in self.rows[0]["raw"]
            if (r["corpus"], r["threads"]) == score.PRIMARY and r["round"] == r0["round"]
        ]
        self.assertEqual(len(prim), 2)
        for r in prim:
            r["used_direct"] = False
        with self.assertRaises(ValueError):
            self.run_verify()
        for r in prim:
            r["used_direct"] = True

        # Drift THP policy mid-run
        r0["thp_enabled"] = "always"
        with self.assertRaises(ValueError):
            self.run_verify()
        r0["thp_enabled"] = "madvise"

    def test_rejects_invalid_faults_or_byte_count(self) -> None:
        r0 = self.rows[0]["raw"][0]
        old_out = r0["out"]
        r0["out"] = old_out - 1
        with self.assertRaises(ValueError):
            self.run_verify()
        r0["out"] = old_out

        old_f = r0["minflt"]
        r0["minflt"] = -1
        with self.assertRaises(ValueError):
            self.run_verify()
        r0["minflt"] = old_f

    def test_rejects_partial_or_overrun(self) -> None:
        self.final["completeness"] = "partial"
        with self.assertRaises(ValueError):
            self.run_verify()
        self.final["completeness"] = "final"

        self.rows[1]["effort_seconds"] = self.plan["batch_seconds"] + 1
        with self.assertRaises(ValueError):
            self.run_verify()
        self.rows[1]["effort_seconds"] = 300

    def test_guard_classifications(self) -> None:
        res = self.run_verify()
        cells = res["contrasts"][score.CONTRAST]
        # Null primary -> NOT-ESTABLISHED
        cells[score.PRIMARY]["api_s"].update(point=0.99, lo=0.97, hi=1.01)
        self.assertEqual(score.classify_contrast(cells)[0], "NOT-ESTABLISHED")
        # Slower primary -> SLOWER
        cells[score.PRIMARY]["api_s"].update(point=1.05, lo=1.02, hi=1.08)
        self.assertEqual(score.classify_contrast(cells)[0], "SLOWER")
        # Restore primary gain, trigger random >10% guard
        cells[score.PRIMARY]["api_s"].update(point=0.84, lo=0.82, hi=0.86)
        cells["random", 10]["api_s"].update(point=1.12, lo=1.10, hi=1.14)
        self.assertIn("OWNER-RANDOM", score.classify_contrast(cells)[0])


if __name__ == "__main__":
    unittest.main()
