#!/usr/bin/env python3
"""Phase 2 paired A/B validation across diagnostic + genuinely held-out corpora."""
import json
import math
import statistics
import subprocess
import sys
from pathlib import Path

BASE_BIN = Path(sys.argv[1])
CAND_BIN = Path(sys.argv[2])
DIAG_DIR = Path(sys.argv[3])
HELDOUT_DIR = Path(sys.argv[4])
ROUNDS = int(sys.argv[5]) if len(sys.argv) > 5 else 5

CORPORA = [
    ("diag", "text", DIAG_DIR / "text.bz2"),
    ("diag", "text-x8", DIAG_DIR / "text-x8.bz2"),
    ("diag", "wikidata", DIAG_DIR / "wikidata.bz2"),
    ("held", "src_rs", HELDOUT_DIR / "heldout_src_rs.bz2"),
    ("held", "src_rs_x4", HELDOUT_DIR / "heldout_src_rs_x4.bz2"),
    ("held", "docs_md", HELDOUT_DIR / "heldout_docs_md.bz2"),
    ("held", "py_toml", HELDOUT_DIR / "heldout_py_toml.bz2"),
    ("held", "random", HELDOUT_DIR / "heldout_random.bz2"),
    ("held", "json_struct", HELDOUT_DIR / "heldout_json_struct.bz2"),
    ("held", "json_struct_x4", HELDOUT_DIR / "heldout_json_struct_x4.bz2"),
    ("held", "level1_rs", HELDOUT_DIR / "heldout_level1_rs.bz2"),
    ("held", "small_1blk", HELDOUT_DIR / "heldout_small_1blk.bz2"),
    ("held", "small_2blk", HELDOUT_DIR / "heldout_small_2blk.bz2"),
    ("held", "small_4blk", HELDOUT_DIR / "heldout_small_4blk.bz2"),
    ("held", "mixed", HELDOUT_DIR / "heldout_mixed.bz2"),
]

def run_one(exe: Path, arm: str, w: int, path: Path) -> dict:
    out = subprocess.check_output([str(exe), "run", arm, str(w), str(path)], text=True)
    return json.loads(out.strip())

def gmean_ratio(xs, ys):
    logs = [math.log(max(x, 1e-6) / max(y, 1e-6)) for x, y in zip(xs, ys)]
    return math.exp(statistics.mean(logs))

print(
    f"{'set':<4} {'corpus':<15} | {'base9_ms':>8} {'cand9_ms':>8} {'c/b_w':>6} | "
    f"{'strm8_ms':>8} {'c/s_w':>6} | {'b_cpu':>6} {'c_cpu':>6} {'c/b_c':>6} | "
    f"{'b_flt':>6} {'c_flt':>6} | {'b_rss':>6} {'c_rss':>6} {'dRSS':>6}"
)
print("-" * 130)

records = []
for group, cname, cpath in CORPORA:
    rb, rc, rs = [], [], []
    for r in range(ROUNDS):
        order = [(0, 1, 2), (1, 2, 0), (2, 0, 1)][r % 3]
        res = {}
        for idx in order:
            if idx == 0:
                res[0] = run_one(BASE_BIN, "pool_lent", 9, cpath)
            elif idx == 1:
                res[1] = run_one(CAND_BIN, "pool_lent", 9, cpath)
            else:
                res[2] = run_one(CAND_BIN, "stream_lent", 8, cpath)
        assert res[0]["bytes"] == res[1]["bytes"] == res[2]["bytes"], f"len mismatch {cname}"
        assert res[0]["hash"] == res[1]["hash"] == res[2]["hash"], f"hash mismatch {cname}"
        rb.append(res[0])
        rc.append(res[1])
        rs.append(res[2])
    wb = statistics.median(x["wall_ms"] for x in rb)
    wc = statistics.median(x["wall_ms"] for x in rc)
    ws = statistics.median(x["wall_ms"] for x in rs)
    cb = statistics.median(x["cpu_ms"] for x in rb)
    cc = statistics.median(x["cpu_ms"] for x in rc)
    fb = int(statistics.median(x["minflt"] for x in rb))
    fc = int(statistics.median(x["minflt"] for x in rc))
    rssb = statistics.median(x["vmhwm_kib"] for x in rb) / 1024.0
    rssc = statistics.median(x["vmhwm_kib"] for x in rc) / 1024.0
    wr_cb = gmean_ratio([x["wall_ms"] for x in rc], [x["wall_ms"] for x in rb])
    wr_cs = gmean_ratio([x["wall_ms"] for x in rc], [x["wall_ms"] for x in rs])
    cr_cb = gmean_ratio([x["cpu_ms"] for x in rc], [x["cpu_ms"] for x in rb])
    print(
        f"{group:<4} {cname:<15} | {wb:8.2f} {wc:8.2f} {wr_cb:6.3f} | "
        f"{ws:8.2f} {wr_cs:6.3f} | {cb:6.0f} {cc:6.0f} {cr_cb:6.3f} | "
        f"{fb:6d} {fc:6d} | {rssb:6.1f} {rssc:6.1f} {rssc - rssb:+6.1f}"
    )
    records.append({
        "group": group, "corpus": cname,
        "base9_wall_ms": round(wb, 3), "cand9_wall_ms": round(wc, 3), "stream8_wall_ms": round(ws, 3),
        "wall_cand_over_base": round(wr_cb, 4), "wall_cand_over_stream": round(wr_cs, 4),
        "base9_cpu_ms": round(cb, 1), "cand9_cpu_ms": round(cc, 1), "cpu_cand_over_base": round(cr_cb, 4),
        "base9_minflt": fb, "cand9_minflt": fc,
        "base9_rss_mib": round(rssb, 2), "cand9_rss_mib": round(rssc, 2),
    })

out_json = Path(__file__).resolve().parent / "phase2_results.json"
out_json.write_text(json.dumps(records, indent=2) + "\n")
print(f"\nSaved {out_json}")
