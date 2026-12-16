"""Synthetic unit tests for `score.py` decision rules, bundle verification, and failure modes."""
from __future__ import annotations

import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import score as sc


def make_pairs(
    n: int = 12,
    *,
    ew_lent: float = 0.93,
    w_lent: float = 0.96,
    e_lent: float = 0.98,
    ew_whole: float = 0.94,
    w_whole: float = 0.97,
    e_whole: float = 0.99,
    ew_lent_rss: float = 1.00,
    ew_whole_rss: float = 1.00,
    guard_ew_lent: float = 1.00,
    guard_ew_whole: float = 1.00,
    guard_w_lent: float = 1.00,
    guard_w_whole: float = 1.00,
) -> dict[str, list[dict[str, dict]]]:
    def sample(api: float, wall_extra: float = 0.01, rss: float = 100_000.0) -> dict:
        return {
            "api_s": api,
            "wall": api + wall_extra,
            "cpu": api * 8.0,
            "rss_kb": rss,
        }

    wiki = []
    for i in range(n):
        j = 1.0 + 0.002 * ((i % 4) - 1.5)
        wiki.append(
            {
                "stock_lent": sample(0.140 * j, 0.008, 100_000.0),
                "w_lent": sample(0.140 * j * w_lent, 0.008, 100_000.0),
                "e_lent": sample(0.140 * j * e_lent, 0.008, 100_000.0),
                "ew_lent": sample(0.140 * j * ew_lent, 0.008, 100_000.0 * ew_lent_rss),
                "stock_whole": sample(0.171 * j, 0.012, 950_000.0),
                "w_whole": sample(0.171 * j * w_whole, 0.012, 950_000.0),
                "e_whole": sample(0.171 * j * e_whole, 0.012, 950_000.0),
                "ew_whole": sample(0.171 * j * ew_whole, 0.012, 950_000.0 * ew_whole_rss),
            }
        )
    out = {"wikidata": wiki}
    for g in sc.GUARDS:
        rows = []
        for i in range(n):
            j = 1.0 + 0.002 * ((i % 4) - 1.5)
            rows.append(
                {
                    "stock_lent": sample(0.020 * j, 0.002, 20_000.0),
                    "w_lent": sample(0.020 * j * guard_w_lent, 0.002, 20_000.0),
                    "e_lent": sample(0.020 * j, 0.002, 20_000.0),
                    "ew_lent": sample(0.020 * j * guard_ew_lent, 0.002, 20_000.0),
                    "stock_whole": sample(0.022 * j, 0.002, 22_000.0),
                    "w_whole": sample(0.022 * j * guard_w_whole, 0.002, 22_000.0),
                    "e_whole": sample(0.022 * j, 0.002, 22_000.0),
                    "ew_whole": sample(0.022 * j * guard_ew_whole, 0.002, 22_000.0),
                }
            )
        out[g] = rows
    return out


class ScoreDecisionTests(unittest.TestCase):
    def test_develop_ew_clear_win(self) -> None:
        self.assertEqual(sc.decision(make_pairs()), "DEVELOP-EW")

    def test_develop_ew_whole_only_win(self) -> None:
        self.assertEqual(
            sc.decision(make_pairs(ew_lent=0.99, w_lent=0.99, ew_whole=0.95, w_whole=0.985)),
            "DEVELOP-EW",
        )

    def test_w_only_attribution_blocks_false_develop_ew(self) -> None:
        # When EW merely matches W on both lent and whole (E adds 0%), must return DEVELOP-W-ONLY.
        self.assertEqual(
            sc.decision(make_pairs(ew_lent=0.96, w_lent=0.96, ew_whole=0.96, w_whole=0.96)),
            "DEVELOP-W-ONLY",
        )

    def test_guard_conflict_ew_lent_and_whole(self) -> None:
        self.assertEqual(sc.decision(make_pairs(guard_ew_lent=1.08)), "GUARD-CONFLICT")
        self.assertEqual(sc.decision(make_pairs(guard_ew_whole=1.08)), "GUARD-CONFLICT")

    def test_memory_conflict_lent_and_whole(self) -> None:
        self.assertEqual(sc.decision(make_pairs(ew_lent_rss=1.08)), "MEMORY-CONFLICT")
        self.assertEqual(sc.decision(make_pairs(ew_whole_rss=1.08)), "MEMORY-CONFLICT")

    def test_whole_conflict(self) -> None:
        self.assertEqual(sc.decision(make_pairs(ew_whole=1.02, w_whole=1.02)), "WALL-OR-WHOLE-CONFLICT")

    def test_develop_w_only_fallback(self) -> None:
        self.assertEqual(
            sc.decision(make_pairs(ew_lent=0.99, w_lent=0.95, ew_whole=0.99, w_whole=0.96)),
            "DEVELOP-W-ONLY",
        )

    def test_develop_w_only_guard_conflict_lent_and_whole(self) -> None:
        self.assertEqual(
            sc.decision(
                make_pairs(ew_lent=0.99, w_lent=0.95, ew_whole=0.99, w_whole=0.96, guard_w_lent=1.08)
            ),
            "GUARD-CONFLICT",
        )
        self.assertEqual(
            sc.decision(
                make_pairs(ew_lent=0.99, w_lent=0.95, ew_whole=0.99, w_whole=0.96, guard_w_whole=1.08)
            ),
            "GUARD-CONFLICT",
        )

    def test_retire_when_all_null(self) -> None:
        self.assertEqual(
            sc.decision(make_pairs(ew_lent=1.005, w_lent=1.005, ew_whole=1.005, w_whole=1.005)),
            "RETIRE",
        )


class VerifyBundleTests(unittest.TestCase):
    def _write_bundle(
        self,
        root: Path,
        *,
        bad_wiki_hash: bool = False,
        bad_timing: bool = False,
        effort: float = 450.0,
    ) -> tuple[dict, str]:
        plan = json.loads(sc.REG.read_text(encoding="utf-8"))
        pin = "a" * 40
        reg_digest = sc.coop.registration_digest(plan)
        identity = {"registration": reg_digest, "pin": pin}
        final = sc.coop.completeness(
            sc.RECIPE + "/fixture", reg_digest, plan["batches"] - 1, plan["batches"]
        )
        m = plan["measure"]
        for name, rec in (
            ("identity", identity),
            ("plan", plan),
            ("roles", plan["roles"]),
            ("completeness", final),
        ):
            (root / f"{name}.json").write_text(json.dumps(rec), encoding="utf-8")

        efforts = effort if isinstance(effort, (list, tuple)) else [effort] * plan["batches"]
        for b in range(plan["batches"]):
            machine = {
                "files": dict(m["files"]),
                "executables": {m["ab"]: "b" * 64, **m["builds"]},
                "host": "fixture",
                "kernel": "test",
                "machine": "x86_64",
            }
            samples = []
            for r, f, t, arm, pos in sc.cm.expected_cells(plan, sc.cm.batch_rounds(plan, b)):
                stem = Path(f).stem
                short = arm.split("@")[0]
                api = 0.140 if stem == "wikidata" else 0.020
                if stem == "wikidata":
                    if short == "ew_lent":
                        api *= 0.93
                    elif short == "w_lent":
                        api *= 0.96
                    elif short == "ew_whole":
                        api *= 0.94
                    elif short == "w_whole":
                        api *= 0.97
                h = (
                    "deadbeef00000000"
                    if bad_wiki_hash and stem == "wikidata"
                    else (sc.WIKIDATA_EXPECTED_HASH if stem == "wikidata" else f"{stem:0>16}"[:16])
                )
                read_s = 0.004
                verify_s = 0.008
                wall = (
                    (api - 0.001)
                    if bad_timing and stem == "wikidata"
                    else (read_s + api + verify_s + 0.002)
                )
                rec = {
                    "round": r,
                    "position": pos,
                    "arm": arm,
                    "threads": t,
                    "file": f,
                    "wall": wall,
                    "cpu": api * 8.0,
                    "rss_kb": 100_000,
                    "hash": h,
                    "termination": "success",
                    "read_s": read_s,
                    "api_s": api,
                }
                if short in sc.WHOLE_ARMS:
                    rec["verify_s"] = verify_s
                samples.append(rec)
            row = {
                "index": b,
                "identity": identity,
                "effort_seconds": efforts[b],
                "machine": machine,
                "samples": samples,
            }
            raw = json.dumps(row).encode("utf-8")
            p = root / f"batch-{b:04d}.json"
            p.write_bytes(raw)
            p.with_suffix(".sha256").write_text(hashlib.sha256(raw).hexdigest(), encoding="utf-8")
        return plan, pin

    def test_verify_and_decide_synthetic_bundle(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            plan, pin = self._write_bundle(Path(tmp))
            by_corpus = sc.verify(Path(tmp), plan, pin)
            self.assertEqual(sc.decision(by_corpus), "DEVELOP-EW")

    def test_verify_rejects_bad_wikidata_hash(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            plan, pin = self._write_bundle(Path(tmp), bad_wiki_hash=True)
            with self.assertRaisesRegex(ValueError, "wrong wikidata hash"):
                sc.verify(Path(tmp), plan, pin)

    def test_verify_rejects_impossible_timing(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            plan, pin = self._write_bundle(Path(tmp), bad_timing=True)
            with self.assertRaisesRegex(ValueError, "impossible timing"):
                sc.verify(Path(tmp), plan, pin)

    def test_verify_rejects_batch_overrun(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            plan_raw = json.loads(sc.REG.read_text(encoding="utf-8"))
            efforts = [plan_raw["batch_seconds"] + 10.0] + [10.0] * (plan_raw["batches"] - 1)
            plan, pin = self._write_bundle(Path(tmp), effort=efforts)
            with self.assertRaisesRegex(ValueError, "batch overrun"):
                sc.verify(Path(tmp), plan, pin)


if __name__ == "__main__":
    unittest.main()
