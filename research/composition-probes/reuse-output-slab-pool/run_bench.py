#!/usr/bin/env python3
"""Paired alternating fresh-process benchmark runner for
decoder-composition--reuse-output-slab-pool.

Runs 7 arms across 5 paired alternating rounds in fresh OS subprocesses on BOTH:
  - Builds: default release, 32-byte branch-aligned release (-x86-branches-within-32B-boundaries)
  - Corpora: wikidata (209.7 MB decoded, exact pinned SHA-256), text_x8 (127.0 MB decoded, 8x repo text)

Measures Call 0 (first decode, charging setup + allocation + first faults + drop) and
Calls 1..4 (repeat decodes, charging decode + drop) separately, plus a 10-repeat
MADV_FREE stress check (K4).

Run under `flock /tmp/mibz2-heavy.lock` when other peers share the VM.
"""

import hashlib
import json
import os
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


def med_iqr(vals: list[float]) -> tuple[float, float, float]:
    s = sorted(vals)
    n = len(s)
    med = statistics.median(s)
    q1 = s[n // 4]
    q3 = s[(3 * n) // 4]
    return (round(med, 3), round(q1, 3), round(q3, 3))


def run_json(cmd: list[str]) -> dict:
    out = subprocess.check_output(cmd, text=True)
    return json.loads(out.strip().splitlines()[-1])


def ensure_corpora() -> dict[str, Path]:
    WORK_DIR.mkdir(parents=True, exist_ok=True)
    wikidata_bz2 = WORK_DIR / "wikidata.bz2"
    text_x8_bz2 = WORK_DIR / "text_x8.bz2"

    spec = json.loads((ROOT / "bench" / "wikidata.json").read_text())
    if not wikidata_bz2.exists() or hashlib.sha256(wikidata_bz2.read_bytes()).hexdigest() != spec["corpus_sha256"]:
        print("Building pinned wikidata.bz2...", flush=True)
        subprocess.run(
            ["cargo", "build", "--example", "windows"],
            cwd=ROOT,
            check=True,
        )
        win_exe = ROOT / "target" / "debug" / "examples" / "windows"
        subprocess.run(
            [
                sys.executable,
                str(ROOT / "bench" / "wikidata.py"),
                "build",
                str(ROOT / "bench" / "wikidata.json"),
                str(WORK_DIR / "windows" / "wikidata-20261019"),
                str(win_exe),
                str(wikidata_bz2),
            ],
            cwd=ROOT,
            check=True,
        )
    got_sha = hashlib.sha256(wikidata_bz2.read_bytes()).hexdigest()
    assert got_sha == spec["corpus_sha256"], f"wikidata SHA-256 mismatch: {got_sha}"
    print(f"Verified wikidata.bz2 ({wikidata_bz2.stat().st_size} B, sha256 {got_sha[:16]}...)", flush=True)

    if not text_x8_bz2.exists():
        print("Building pinned text_x8.bz2 (8x repo text corpus)...", flush=True)
        subprocess.run(
            ["cargo", "build", "--release", "--example", "ab"],
            cwd=ROOT,
            check=True,
        )
        ab_exe = ROOT / "target" / "release" / "examples" / "ab"
        gen_dir = WORK_DIR / "ab-corpora"
        gen_dir.mkdir(parents=True, exist_ok=True)
        subprocess.run([str(ab_exe), "gen", str(gen_dir)], cwd=ROOT, check=True)
        text_1x = (gen_dir / "text.bz2").read_bytes()
        with open(text_x8_bz2, "wb") as f:
            for _ in range(8):
                f.write(text_1x)
    print(f"Ready text_x8.bz2 ({text_x8_bz2.stat().st_size} B)", flush=True)

    return {"wikidata": wikidata_bz2, "text_x8": text_x8_bz2}


def main() -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    corpora = ensure_corpora()

    assert BIN_DEFAULT.exists(), f"Missing {BIN_DEFAULT}"
    assert BIN_JCC32B.exists(), f"Missing {BIN_JCC32B}"

    # Compute exact reference byte length and FNV-64 via mibz2::decode
    refs: dict[str, dict] = {}
    for cname, cpath in corpora.items():
        refs[cname] = run_json([str(BIN_DEFAULT), "--reference", str(cpath)])
        print(f"Reference {cname}: {refs[cname]}", flush=True)

    raw_rows: list[dict] = []
    builds = [("default", BIN_DEFAULT), ("jcc32b", BIN_JCC32B)]

    for cname, cpath in corpora.items():
        ref = refs[cname]
        for bname, bpath in builds:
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
                    raw_rows.append(row)
                    print(
                        f"[{cname}/{bname} r{r}] {arm:20s} "
                        f"call0={row['call0_total_ms']:6.1f}ms (flt={row['call0_minflt']:6d}) "
                        f"rep={row['repeat_total_ms']:6.1f}ms (dec={row['repeat_decode_ms']:6.1f} drop={row['repeat_drop_ms']:4.1f} flt={row['repeat_minflt']:5d}) "
                        f"rss={row['peak_rss_kb']/1024:5.1f}MB thp={row['anon_huge_kb']/1024:5.1f}MB lazy={row['lazy_free_kb']/1024:5.1f}MB",
                        flush=True,
                    )

    # K4 dedicated 10-repeat MADV_FREE verification on wikidata (default build)
    print("\nRunning K4 10-repeat MADV_FREE verification on wikidata...", flush=True)
    k4_run = run_json([
        str(BIN_DEFAULT),
        "--corpus", str(corpora["wikidata"]),
        "--arm", "P_slab_thp_madv_free",
        "--threads", str(THREADS),
        "--calls", "11",
        "--expected-bytes", str(refs["wikidata"]["bytes"]),
        "--expected-fnv", refs["wikidata"]["fnv64"],
    ])
    print(f"K4 10-repeat run: {json.dumps(k4_run)}", flush=True)

    with open(DATA_DIR / "results.jsonl", "w") as f:
        for row in raw_rows:
            f.write(json.dumps(row) + "\n")

    # Aggregate summary
    summary: dict = {"refs": refs, "k4_10repeat": k4_run, "tables": {}}
    for cname in corpora:
        summary["tables"][cname] = {}
        for bname, _ in builds:
            cell: dict = {}
            for arm in ARMS:
                rows = [x for x in raw_rows if x["corpus"] == cname and x["build"] == bname and x["arm"] == arm]
                c0_tot = med_iqr([x["call0_total_ms"] for x in rows])
                c0_dec = med_iqr([x["call0_decode_ms"] for x in rows])
                rep_tot = med_iqr([x["repeat_total_ms"] for x in rows])
                rep_dec = med_iqr([x["repeat_decode_ms"] for x in rows])
                rep_drop = med_iqr([x["repeat_drop_ms"] for x in rows])
                cell[arm] = {
                    "call0_total_ms": c0_tot,
                    "call0_decode_ms": c0_dec,
                    "repeat_total_ms": rep_tot,
                    "repeat_decode_ms": rep_dec,
                    "repeat_drop_ms": rep_drop,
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
            # Compute paired ratios vs B0 and B1
            b0_rep = cell["B0_baseline_par"]["repeat_total_ms"][0]
            b1_rep = cell["B1_fresh_direct"]["repeat_total_ms"][0]
            b1_c0 = cell["B1_fresh_direct"]["call0_total_ms"][0]
            for arm in ARMS:
                cell[arm]["repeat_vs_B0"] = round(cell[arm]["repeat_total_ms"][0] / b0_rep, 4)
                cell[arm]["repeat_vs_B1"] = round(cell[arm]["repeat_total_ms"][0] / b1_rep, 4)
                cell[arm]["call0_vs_B1"] = round(cell[arm]["call0_total_ms"][0] / b1_c0, 4)
            summary["tables"][cname][bname] = cell

    (DATA_DIR / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"\nWrote {DATA_DIR / 'summary.json'}", flush=True)


if __name__ == "__main__":
    main()
