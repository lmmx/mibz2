#!/usr/bin/env python3
"""Unit tests for score.py and counters_rfo.py (synthetic fixtures only)."""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import counters_rfo  # noqa: E402
import score  # noqa: E402


def make_rows(
    block_mult=None,
    chunk_mult=None,
    rss_mult=None,
    wall_mult=None,
    thp="madvise",
    forced=None,
    override=None,
):
    block_mult = block_mult or {}
    chunk_mult = chunk_mult or {}
    rss_mult = rss_mult or {}
    wall_mult = wall_mult or {}
    rows = []
    for c in score.ORDER:
        digest, size, big = score.KNOWN[c]
        for rnd in range(score.ROUNDS):
            jitter = 1.0 + 0.002 * ((rnd % 3) - 1)
            for arm in score.ARMS:
                mult = 1.0
                wmult = 1.0
                rmult = 1.0
                if arm == score.BLOCK:
                    mult = block_mult.get(c, 0.96 if big else 1.0)
                    wmult = wall_mult.get((c, arm), 0.97 if big else 1.0)
                    rmult = rss_mult.get((c, arm), 1.0)
                elif arm == score.CHUNK:
                    mult = chunk_mult.get(c, 0.92 if big else 1.0)
                    wmult = wall_mult.get((c, arm), 0.94 if big else 1.0)
                    rmult = rss_mult.get((c, arm), 1.0)
                calls = 0
                pbytes = 0
                if arm == score.BLOCK and big:
                    calls = 900 if c.startswith("wikidata") else 70
                    pbytes = size
                elif arm == score.CHUNK and big:
                    calls = 6500 if c.startswith("wikidata") else 490
                    pbytes = size
                api_s = 0.100 * mult * jitter
                wall = 0.130 * wmult * jitter
                row = {
                    "corpus": c,
                    "arm": arm,
                    "round": rnd,
                    "threads": score.THREADS,
                    "hash": digest,
                    "out": size,
                    "used_direct": True,
                    "forced_workers": forced,
                    "arm_mode": score.MODE[arm],
                    "provision_calls": calls,
                    "provision_bytes": pbytes,
                    "provision_failed": 0,
                    "provision_errno": 0,
                    "thp": thp,
                    "api_s": api_s,
                    "wall": wall,
                    "cpu": 0.85 * mult * jitter,
                    "rss_kb": int(1_000_000 * rmult),
                    "call_user_s": 0.70,
                    "call_sys_s": 0.10 * (0.6 if arm != score.PLAIN else 1.0),
                    "call_minflt": 200_000,
                    "anon_huge_kib": 0,
                    "others_busy": 0.01,
                    "err": "",
                    "termination": "success",
                }
                if override:
                    override(row)
                rows.append(row)
    return rows


def run_judge(default_rows, jcc_rows, extra=()):
    with tempfile.TemporaryDirectory() as td:
        d = Path(td) / "default.jsonl"
        j = Path(td) / "jcc32.jsonl"
        d.write_text("\n".join(json.dumps(r) for r in default_rows) + "\n")
        j.write_text("\n".join(json.dumps(r) for r in jcc_rows) + "\n")
        return subprocess.run(
            [sys.executable, str(HERE / "score.py"), "judge", str(d), str(j), *extra],
            capture_output=True,
            text=True,
        )


class TestScore(unittest.TestCase):
    def test_gain_and_128k_beats_block(self):
        p = run_judge(make_rows(), make_rows())
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertIn("VERDICT_128K: GAIN", p.stdout)
        self.assertIn("VERDICT_BLOCK: GAIN", p.stdout)
        self.assertIn("HEAD_TO_HEAD: 128K-BEATS-BLOCK", p.stdout)

    def test_slower_on_distinct(self):
        rows = make_rows(chunk_mult={"wikidata-distinct-1200": 1.05})
        p = run_judge(rows, make_rows())
        self.assertEqual(p.returncode, 0, p.stdout)
        self.assertIn("VERDICT_128K: SLOWER", p.stdout)

    def test_not_established_when_x4_reaches_one(self):
        rows = make_rows(chunk_mult={"wikidata-x4": 1.00})
        p = run_judge(rows, make_rows())
        self.assertEqual(p.returncode, 0, p.stdout)
        self.assertIn("VERDICT_128K: NOT ESTABLISHED", p.stdout)

    def test_guards_on_rss_and_random_and_wall(self):
        rows = make_rows(
            rss_mult={("wikidata-x4", score.CHUNK): 1.02},
            chunk_mult={"random": 1.08},
            wall_mult={("wikidata-x4", score.CHUNK): 1.01},
        )
        p = run_judge(rows, make_rows())
        self.assertEqual(p.returncode, 0, p.stdout)
        self.assertIn("VERDICT_128K: GAIN WITH GUARDS", p.stdout)
        self.assertIn("peak RSS", p.stdout)
        self.assertIn("random is 1.080", p.stdout)
        self.assertIn("process wall does not confirm", p.stdout)

    def test_void_on_err_field(self):
        def bad(r):
            if r["corpus"] == "text" and r["round"] == 0 and r["arm"] == score.CHUNK:
                r["err"] = "boom"

        p = run_judge(make_rows(override=bad), make_rows())
        self.assertEqual(p.returncode, 2)
        self.assertIn("VOID:", p.stdout)

    def test_void_on_forced_workers(self):
        p = run_judge(make_rows(forced=4), make_rows())
        self.assertEqual(p.returncode, 2)
        self.assertIn("forced workers", p.stdout)

    def test_void_on_not_direct(self):
        def bad(r):
            r["used_direct"] = False

        p = run_judge(make_rows(override=bad), make_rows())
        self.assertEqual(p.returncode, 2)
        self.assertIn("not the direct route", p.stdout)

    def test_void_on_chunk_count_not_distinct_from_block(self):
        def bad(r):
            if r["arm"] == score.CHUNK and r["corpus"] == score.X4:
                r["provision_calls"] = 900

        p = run_judge(make_rows(override=bad), make_rows())
        self.assertEqual(p.returncode, 2)
        self.assertIn("not > 3x block calls", p.stdout)

    def test_void_on_thp_drift(self):
        p = run_judge(make_rows(thp="madvise"), make_rows(thp="always"))
        self.assertEqual(p.returncode, 2)
        self.assertIn("huge-page policy changed", p.stdout)

    def test_counters_parser_and_summarizer(self):
        csv = "\n".join(
            [
                "1000000,,cycles,1000,100.00,,",
                "2000000,,instructions,1000,100.00,,",
                "50000,,l2_miss,1000,100.00,,",
                "20000,,l2_rfo_miss,1000,100.00,,",
                "100000,,l2_all_rfo,1000,100.00,,",
                "1500,,page-faults,1000,100.00,,",
            ]
        )
        counts, en, missing = counters_rfo.parse_perf_csv(csv, counters_rfo.GROUPS["l2_rfo"])
        self.assertEqual(missing, [])
        self.assertEqual(counts["l2_rfo_miss"], 20000.0)
        self.assertEqual(en["l2_miss"], 100.0)

        with tempfile.TemporaryDirectory() as td:
            cf = Path(td) / "counters.jsonl"
            lines = [json.dumps({"kind": "meta", "build": "default", "perf_available": True})]
            for arm, rfo_miss in [(score.PLAIN, 1000), (score.BLOCK, 900), (score.CHUNK, 700)]:
                lines.append(
                    json.dumps(
                        {
                            "kind": "sample",
                            "build": "default",
                            "corpus": score.X4,
                            "rep": 0,
                            "arm": arm,
                            "group": "l2_rfo",
                            "ok": True,
                            "out": score.KNOWN[score.X4][1],
                            "counts": {
                                "l2_miss": rfo_miss * 2,
                                "l2_rfo_miss": rfo_miss,
                                "l2_all_rfo": 2000,
                            },
                        }
                    )
                )
            cf.write_text("\n".join(lines) + "\n")
            txt = counters_rfo.summarize_file(cf)
            self.assertIn("l2_rfo_miss", txt)
            self.assertIn("0.7778", txt)  # 700 / 900
            self.assertIn("l2_rfo_hit_rate", txt)


if __name__ == "__main__":
    unittest.main()
