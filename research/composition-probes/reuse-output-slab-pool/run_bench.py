#!/usr/bin/env python3
"""Paired alternating fresh-process benchmark runner for
decoder-composition--reuse-output-slab-pool.

Runs 7 arms across 5 paired alternating rounds in fresh OS subprocesses on BOTH:
  - Builds: default release, 32-byte branch-aligned release (-x86-branches-within-32B-boundaries)
  - Corpora: wikidata (209.7 MB decoded, exact pinned SHA-256), text_x4 (127.0 MB decoded, 4x repo text)

Usage:
  python3 run_bench.py --mode wikidata
  python3 run_bench.py --mode text_x4
  python3 run_bench.py --mode k4
  python3 run_bench.py --mode summarize
"""

import argparse
import hashlib
import json
import statistics
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
DATA_DIR = PROBE_DIR / "data"
WORK_DIR = Path("/tmp/mibz2-reuse-slab-data")

BIN_DEFAULT = PROBE_DIR / "target" / "release" / "reuse-output-slab-pool"
BIN_JCC32B = PROBE_DIR / "target-jcc32b" / "release" / "reuse-output-slab-pool"

ARMS = [
    "B0_baseline_par",
    "B1_fresh_direct",
    "O_slice_4k",
    "O_slice_thp",
    "P_slab_4k_madv_free",
    "P_slab_thp_madv_free",
    "P_slab_thp_warm",
]

ROUNDS = 5
CALLS = 5
THREADS = 4


def med_iqr(vals: list[float], digits: int = 3) -> list[float]:
    s = sorted(vals)
    n = len(s)
    med = statistics.median(s)
    q1 = s[n // 4]
    q3 = s[(3 * n) // 4]
    return [round(med, digits), round(q1, digits), round(q3, digits)]


def run_json(cmd: list[str]) -> dict:
    out = subprocess.check_output(cmd, text=True)
    return json.loads(out.strip().splitlines()[-1])


def ensure_corpus(name: str) -> Path:
    WORK_DIR.mkdir(parents=True, exist_ok=True)
    if name == "wikidata":
        p = WORK_DIR / "wikidata.bz2"
        spec = json.loads((ROOT / "bench" / "wikidata.json").read_text())
        assert p.exists(), f"Missing {p}"
        got_sha = hashlib.sha256(p.read_bytes()).hexdigest()
        assert got_sha == spec["corpus_sha256"], f"wikidata SHA-256 mismatch: {got_sha}"
        return p
    elif name == "text_x4":
        p = WORK_DIR / "text_x4.bz2"
        if not p.exists():
            t1 = (WORK_DIR / "ab-corpora" / "text.bz2").read_bytes()
            p.write_bytes(t1 * 4)
        return p
    else:
        raise ValueError(f"unknown corpus {name}")


def run_corpus(cname: str) -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    cpath = ensure_corpus(cname)
    ref = run_json([str(BIN_DEFAULT), "--reference", str(cpath)])
    print(f"Reference {cname}: {ref}", flush=True)
    (DATA_DIR / f"ref_{cname}.json").write_text(json.dumps(ref, indent=2) + "\n")

    rows: list[dict] = []
    out_path = DATA_DIR / f"{cname}.jsonl"
    with open(out_path, "w") as f:
        for bname, bpath in [("default", BIN_DEFAULT), ("jcc32b", BIN_JCC32B)]:
            for r in range(ROUNDS):
                order = ARMS if (r % 2 == 0) else list(reversed(ARMS))
                for arm in order:
                    row = run_json([
                        str(bpath),
                        "--corpus", str(cpath),
                        "--arm", arm,
                        "--threads", str(THREADS),
                        "--calls", str(CALLS),
                        "--expected-bytes", str(ref["bytes"]),
                        "--expected-fnv", ref["fnv64"],
                    ])
                    row["corpus"] = cname
                    row["build"] = bname
                    row["round"] = r
                    rows.append(row)
                    f.write(json.dumps(row) + "\n")
                    f.flush()
                    print(
                        f"[{cname}/{bname} r{r}] {arm:20s} "
                        f"call0={row['call0_total_ms']:6.1f}ms (flt={row['call0_minflt']:6d}) "
                        f"rep={row['repeat_total_ms']:6.1f}ms (dec={row['repeat_decode_ms']:6.1f} drop={row['repeat_drop_ms']:4.1f} flt={row['repeat_minflt']:5d}) "
                        f"rss={row['peak_rss_kb']/1024:5.1f}MB thp={row['anon_huge_kb']/1024:5.1f}MB lazy={row['lazy_free_kb']/1024:5.1f}MB",
                        flush=True,
                    )
    print(f"Saved {len(rows)} rows to {out_path}", flush=True)


def run_k4() -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    cpath = ensure_corpus("wikidata")
    ref = run_json([str(BIN_DEFAULT), "--reference", str(cpath)])
    res = {}
    for bname, bpath in [("default", BIN_DEFAULT), ("jcc32b", BIN_JCC32B)]:
        row = run_json([
            str(bpath),
            "--corpus", str(cpath),
            "--arm", "P_slab_thp_madv_free",
            "--threads", str(THREADS),
            "--calls", "11",
            "--expected-bytes", str(ref["bytes"]),
            "--expected-fnv", ref["fnv64"],
        ])
        res[bname] = row
        print(f"K4 10-repeat [{bname}]: {json.dumps(row)}", flush=True)
    (DATA_DIR / "k4_10repeat.json").write_text(json.dumps(res, indent=2) + "\n")


def summarize() -> None:
    summary: dict = {"tables": {}, "refs": {}}
    k4_path = DATA_DIR / "k4_10repeat.json"
    if k4_path.exists():
        summary["k4_10repeat"] = json.loads(k4_path.read_text())

    for cname in ["wikidata", "text_x4"]:
        jpath = DATA_DIR / f"{cname}.jsonl"
        if not jpath.exists():
            continue
        rpath = DATA_DIR / f"ref_{cname}.json"
        if rpath.exists():
            summary["refs"][cname] = json.loads(rpath.read_text())
        raw_rows = [json.loads(line) for line in jpath.read_text().splitlines() if line.strip()]
        summary["tables"][cname] = {}
        for bname in ["default", "jcc32b"]:
            cell: dict = {}
            brows = [x for x in raw_rows if x["build"] == bname]
            # Index by (round, arm) for paired ratios
            by_ra = {(x["round"], x["arm"]): x for x in brows}
            rounds = sorted({x["round"] for x in brows})
            for arm in ARMS:
                rows = [by_ra[(r, arm)] for r in rounds]
                paired_rep_b0 = [by_ra[(r, arm)]["repeat_total_ms"] / by_ra[(r, "B0_baseline_par")]["repeat_total_ms"] for r in rounds]
                paired_rep_b1 = [by_ra[(r, arm)]["repeat_total_ms"] / by_ra[(r, "B1_fresh_direct")]["repeat_total_ms"] for r in rounds]
                paired_dec_b0 = [by_ra[(r, arm)]["repeat_decode_ms"] / by_ra[(r, "B0_baseline_par")]["repeat_decode_ms"] for r in rounds]
                paired_c0_b1 = [by_ra[(r, arm)]["call0_total_ms"] / by_ra[(r, "B1_fresh_direct")]["call0_total_ms"] for r in rounds]
                paired_c0_b0 = [by_ra[(r, arm)]["call0_total_ms"] / by_ra[(r, "B0_baseline_par")]["call0_total_ms"] for r in rounds]
                paired_rep_vs_o4k = [by_ra[(r, arm)]["repeat_total_ms"] / by_ra[(r, "O_slice_4k")]["repeat_total_ms"] for r in rounds]
                cell[arm] = {
                    "call0_total_ms": med_iqr([x["call0_total_ms"] for x in rows], 1),
                    "call0_decode_ms": med_iqr([x["call0_decode_ms"] for x in rows], 1),
                    "repeat_total_ms": med_iqr([x["repeat_total_ms"] for x in rows], 1),
                    "repeat_decode_ms": med_iqr([x["repeat_decode_ms"] for x in rows], 1),
                    "repeat_drop_ms": med_iqr([x["repeat_drop_ms"] for x in rows], 1),
                    "paired_repeat_vs_B0": med_iqr(paired_rep_b0, 4),
                    "paired_repeat_vs_B1": med_iqr(paired_rep_b1, 4),
                    "paired_repeat_decode_vs_B0": med_iqr(paired_dec_b0, 4),
                    "paired_call0_vs_B0": med_iqr(paired_c0_b0, 4),
                    "paired_call0_vs_B1": med_iqr(paired_c0_b1, 4),
                    "paired_repeat_vs_O4k": med_iqr(paired_rep_vs_o4k, 4),
                    "call0_minflt": int(statistics.median([x["call0_minflt"] for x in rows])),
                    "repeat_minflt": int(statistics.median([x["repeat_minflt"] for x in rows])),
                    "call0_utime_ms": round(statistics.median([x["call0_utime_ms"] for x in rows]), 1),
                    "call0_stime_ms": round(statistics.median([x["call0_stime_ms"] for x in rows]), 1),
                    "repeat_utime_ms": round(statistics.median([x["repeat_utime_ms"] for x in rows]), 1),
                    "repeat_stime_ms": round(statistics.median([x["repeat_stime_ms"] for x in rows]), 1),
                    "peak_rss_mb": round(statistics.median([x["peak_rss_kb"] for x in rows]) / 1024.0, 1),
                    "anon_huge_mb": round(statistics.median([x["anon_huge_kb"] for x in rows]) / 1024.0, 1),
                    "lazy_free_mb": round(statistics.median([x["lazy_free_kb"] for x in rows]) / 1024.0, 1),
                    "fallbacks": sum(x["fallbacks"] for x in rows),
                }
            summary["tables"][cname][bname] = cell

    (DATA_DIR / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"Wrote {DATA_DIR / 'summary.json'}", flush=True)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", choices=["wikidata", "text_x4", "k4", "summarize"], required=True)
    args = ap.parse_args()
    if args.mode in ("wikidata", "text_x4"):
        run_corpus(args.mode)
    elif args.mode == "k4":
        run_k4()
    elif args.mode == "summarize":
        summarize()


if __name__ == "__main__":
    main()
