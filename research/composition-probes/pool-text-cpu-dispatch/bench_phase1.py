#!/usr/bin/env python3
"""Phase 1 diagnostic benchmark: compare StreamDecoder vs Pool across worker counts and corpora."""
import json
import math
import statistics
import subprocess
import sys
from pathlib import Path

PROBE = Path(sys.argv[1])
CORPORA_DIR = Path(sys.argv[2])
ROUNDS = int(sys.argv[3]) if len(sys.argv) > 3 else 5

CORPORA = [
    ("text", CORPORA_DIR / "text.bz2"),
    ("text-x8", CORPORA_DIR / "text-x8.bz2"),
    ("wikidata", CORPORA_DIR / "wikidata.bz2"),
]

# Pairs of (label, arm_a, w_a, arm_b, w_b)
PAIRS = [
    ("1W_pool_vs_1W_stream", "stream_lent", 1, "pool_lent", 1),
    ("2W_pool_vs_2W_stream", "stream_lent", 2, "pool_lent", 2),
    ("3W_pool_vs_3W_stream", "stream_lent", 3, "pool_lent", 3),
    ("4W_pool_vs_4W_stream", "stream_lent", 4, "pool_lent", 4),
    ("9W_pool_vs_8W_stream", "stream_lent", 8, "pool_lent", 9),
    ("8W_pool_vs_8W_stream", "stream_lent", 8, "pool_lent", 8),
    ("4W_pool_into_vs_4W_sdir", "stream_direct", 4, "pool_into", 4),
    ("4W_pool_inc_vs_4W_sdir", "stream_direct", 4, "pool_inc", 4),
    ("9W_pool_into_vs_8W_sdir", "stream_direct", 8, "pool_into", 9),
]

def run_one(arm: str, w: int, path: Path) -> dict:
    out = subprocess.check_output([str(PROBE), "run", arm, str(w), str(path)], text=True)
    return json.loads(out.strip())

def gmean_ratio(xs, ys):
    logs = [math.log(max(x, 1e-6) / max(y, 1e-6)) for x, y in zip(xs, ys)]
    return math.exp(statistics.mean(logs))

print(f"{'corpus':<9} {'pair':<24} {'wall_A':>7} {'wall_B':>7} {'wB/wA':>6} | {'cpu_A':>7} {'cpu_B':>7} {'cB/cA':>6} | {'usrA/B':>13} {'sysA/B':>11} | {'fltA/B':>13} {'rssA/B_M':>11}")
print("-" * 130)

all_rows = []
for cname, cpath in CORPORA:
    # First measure finder alone at 4W and 9W
    for fw in (1, 4, 9):
        f_rows = [run_one("finder", fw, cpath) for _ in range(3)]
        mw = statistics.median(r["wall_ms"] for r in f_rows)
        mc = statistics.median(r["cpu_ms"] for r in f_rows)
        print(f"{cname:<9} finder({fw}W)               wall={mw:6.2f}ms  cpu={mc:6.1f}ms  cands={f_rows[0]['bytes']}")
    for label, arm_a, wa, arm_b, wb in PAIRS:
        ra, rb = [], []
        for r in range(ROUNDS):
            if r % 2 == 0:
                a = run_one(arm_a, wa, cpath)
                b = run_one(arm_b, wb, cpath)
            else:
                b = run_one(arm_b, wb, cpath)
                a = run_one(arm_a, wa, cpath)
            assert a["bytes"] == b["bytes"] and a["hash"] == b["hash"], f"mismatch {cname} {label}"
            ra.append(a)
            rb.append(b)
            all_rows.append({"corpus": cname, "pair": label, "round": r, "a": a, "b": b})
        wa_m = statistics.median(x["wall_ms"] for x in ra)
        wb_m = statistics.median(x["wall_ms"] for x in rb)
        ca_m = statistics.median(x["cpu_ms"] for x in ra)
        cb_m = statistics.median(x["cpu_ms"] for x in rb)
        ua_m = statistics.median(x["user_ms"] for x in ra)
        ub_m = statistics.median(x["user_ms"] for x in rb)
        sa_m = statistics.median(x["sys_ms"] for x in ra)
        sb_m = statistics.median(x["sys_ms"] for x in rb)
        fa_m = int(statistics.median(x["minflt"] for x in ra))
        fb_m = int(statistics.median(x["minflt"] for x in rb))
        rssa = statistics.median(x["vmhwm_kib"] for x in ra) / 1024.0
        rssb = statistics.median(x["vmhwm_kib"] for x in rb) / 1024.0
        wr = gmean_ratio([x["wall_ms"] for x in rb], [x["wall_ms"] for x in ra])
        cr = gmean_ratio([x["cpu_ms"] for x in rb], [x["cpu_ms"] for x in ra])
        print(
            f"{cname:<9} {label:<24} {wa_m:7.2f} {wb_m:7.2f} {wr:6.3f} | "
            f"{ca_m:7.1f} {cb_m:7.1f} {cr:6.3f} | "
            f"{ua_m:6.0f}/{ub_m:6.0f} {sa_m:5.0f}/{sb_m:5.0f} | "
            f"{fa_m:6d}/{fb_m:6d} {rssa:5.1f}/{rssb:5.1f}"
        )
    print("-" * 130)
