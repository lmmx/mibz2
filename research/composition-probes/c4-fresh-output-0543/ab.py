#!/usr/bin/env python3
"""Paired interleaved A/B runner for c4_fresh_probe v2 binaries.

- Computes (expect_len, expect_hash) ONCE per corpus in a standalone `ref` process.
- `fresh` and `public`: each paired round spawns ONE single-call child for A and
  ONE single-call child for B (alternating A-B / B-A across --rounds). Zero
  warmup, zero reference decode inside measurement children, unmasked ru_maxrss.
- `reuse`: explicit separately labelled reused-storage control using
  --reuse-inner and --reuse-warmup per child process.

Reports geometric mean wall ratio (B / A) with 95% Student-t CI, median
wall/user/sys/minflt, BOTH median and max peak RSS (KB), and fallback counts.
"""
import argparse
import math
import statistics
import subprocess
from pathlib import Path

T95 = {
    2: 12.706, 3: 4.303, 4: 3.182, 5: 2.776, 6: 2.571, 7: 2.447, 8: 2.365,
    9: 2.306, 10: 2.262, 11: 2.228, 12: 2.201, 13: 2.179, 14: 2.160, 15: 2.145,
    16: 2.131, 18: 2.101, 20: 2.093, 24: 2.069, 30: 2.045,
}


def t_crit(df: int) -> float:
    if df <= 0:
        return 0.0
    if df in T95:
        return T95[df]
    for k in sorted(T95):
        if df < k:
            return T95[k]
    return 1.960


def get_expected(exe: str, path: str) -> tuple[str, str]:
    res = subprocess.run([exe, "ref", path], capture_output=True, text=True, check=True)
    length, digest = res.stdout.strip().split("\t")
    return length, digest


def run_child(
    exe: str,
    path: str,
    w: int,
    mode: str,
    expect_len: str,
    expect_hash: str,
    reuse_inner: int,
    reuse_warmup: int,
) -> dict:
    if mode in ("fresh", "public"):
        cmd = [exe, mode, path, str(w), expect_len, expect_hash]
    else:
        cmd = [exe, "reuse", path, str(w), str(reuse_inner), str(reuse_warmup), expect_len, expect_hash]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    rows = [l.split("\t") for l in res.stdout.strip().splitlines()[1:]]
    assert rows, f"no output rows from {cmd}"
    return {
        "wall": statistics.median(float(r[2]) for r in rows),
        "user": statistics.median(float(r[3]) for r in rows),
        "sys": statistics.median(float(r[4]) for r in rows),
        "minflt": statistics.median(int(r[5]) for r in rows),
        "maxrss": max(int(r[6]) for r in rows),
        "nvcsw": statistics.median(int(r[7]) for r in rows),
        "len": int(rows[0][8]),
        "fb": sum(int(r[9]) for r in rows),
        "hash": rows[0][10],
    }


def geomean_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(r) for r in ratios if r > 0]
    if not logs:
        return 1.0, 1.0, 1.0
    m = statistics.mean(logs)
    if len(logs) < 2:
        return math.exp(m), math.exp(m), math.exp(m)
    sd = statistics.stdev(logs)
    half = t_crit(len(logs) - 1) * sd / math.sqrt(len(logs))
    return math.exp(m), math.exp(m - half), math.exp(m + half)


def compare(
    exe_a: str,
    exe_b: str,
    path: str,
    w: int,
    mode: str,
    rounds: int,
    expect_len: str,
    expect_hash: str,
    reuse_inner: int,
    reuse_warmup: int,
):
    ra, rb = [], []
    for i in range(rounds):
        if i % 2 == 0:
            a = run_child(exe_a, path, w, mode, expect_len, expect_hash, reuse_inner, reuse_warmup)
            b = run_child(exe_b, path, w, mode, expect_len, expect_hash, reuse_inner, reuse_warmup)
        else:
            b = run_child(exe_b, path, w, mode, expect_len, expect_hash, reuse_inner, reuse_warmup)
            a = run_child(exe_a, path, w, mode, expect_len, expect_hash, reuse_inner, reuse_warmup)
        assert (a["len"], a["hash"]) == (b["len"], b["hash"]), f"mismatch round {i}"
        assert (str(a["len"]), a["hash"]) == (expect_len, expect_hash), f"ref mismatch round {i}"
        ra.append(a)
        rb.append(b)
    ratios = [b["wall"] / max(1e-6, a["wall"]) for a, b in zip(ra, rb)]
    gm, lo, hi = geomean_ci(ratios)

    def med(rs, k):
        return statistics.median(r[k] for r in rs)

    return {
        "gm": gm, "lo": lo, "hi": hi,
        "a_wall": med(ra, "wall"), "b_wall": med(rb, "wall"),
        "a_user": med(ra, "user"), "b_user": med(rb, "user"),
        "a_sys": med(ra, "sys"), "b_sys": med(rb, "sys"),
        "a_flt": med(ra, "minflt"), "b_flt": med(rb, "minflt"),
        "a_rss_med": med(ra, "maxrss"), "b_rss_med": med(rb, "maxrss"),
        "a_rss_max": max(r["maxrss"] for r in ra), "b_rss_max": max(r["maxrss"] for r in rb),
        "a_fb": sum(r["fb"] for r in ra), "b_fb": sum(r["fb"] for r in rb),
        "len": ra[0]["len"], "hash": ra[0]["hash"],
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("label_a")
    ap.add_argument("exe_a")
    ap.add_argument("label_b")
    ap.add_argument("exe_b")
    ap.add_argument("--rounds", type=int, default=10)
    ap.add_argument("--reuse-inner", type=int, default=3)
    ap.add_argument("--reuse-warmup", type=int, default=1)
    ap.add_argument("--cases", required=True)
    ap.add_argument("--modes", default="fresh,reuse")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    out_lines = [
        "corpus\tworkers\tmode\tratio_gm\tci_lo\tci_hi\ta_wall\tb_wall\ta_user\tb_user\ta_sys\tb_sys\ta_flt\tb_flt\ta_rss_med\tb_rss_med\ta_rss_max\tb_rss_max\ta_fb\tb_fb\tout_len\thash"
    ]
    print(f"=== {args.label_b} / {args.label_a} (rounds={args.rounds}, fresh=1call/0warm, reuse={args.reuse_inner}in/{args.reuse_warmup}w) ===", flush=True)
    ref_cache = {}
    for item in args.cases.split(";"):
        name, path, ws = item.split(":")
        if path not in ref_cache:
            ref_cache[path] = get_expected(args.exe_a, path)
        expect_len, expect_hash = ref_cache[path]
        for w in [int(x) for x in ws.split(",")]:
            for mode in args.modes.split(","):
                s = compare(
                    args.exe_a, args.exe_b, path, w, mode, args.rounds,
                    expect_len, expect_hash, args.reuse_inner, args.reuse_warmup,
                )
                out_lines.append(
                    f"{name}\t{w}\t{mode}\t{s['gm']:.4f}\t{s['lo']:.4f}\t{s['hi']:.4f}\t"
                    f"{s['a_wall']:.2f}\t{s['b_wall']:.2f}\t{s['a_user']:.2f}\t{s['b_user']:.2f}\t"
                    f"{s['a_sys']:.2f}\t{s['b_sys']:.2f}\t{s['a_flt']:.0f}\t{s['b_flt']:.0f}\t"
                    f"{s['a_rss_med']:.0f}\t{s['b_rss_med']:.0f}\t{s['a_rss_max']}\t{s['b_rss_max']}\t"
                    f"{s['a_fb']}\t{s['b_fb']}\t{s['len']}\t{s['hash']}"
                )
                print(
                    f"  {name:11s} {w:2d}W {mode:6s} {s['gm']:.4f} [{s['lo']:.4f}, {s['hi']:.4f}]  "
                    f"wall {s['a_wall']:6.1f}->{s['b_wall']:6.1f}  "
                    f"usr {s['a_user']:6.1f}->{s['b_user']:6.1f}  "
                    f"sys {s['a_sys']:5.1f}->{s['b_sys']:5.1f}  "
                    f"flt {s['a_flt']:6.0f}->{s['b_flt']:6.0f}  "
                    f"rssM {s['b_rss_med']/max(1,s['a_rss_med']):.3f}x  "
                    f"rssX {s['b_rss_max']/max(1,s['a_rss_max']):.3f}x  fb {s['a_fb']}/{s['b_fb']}",
                    flush=True,
                )
    Path(args.out).write_text("\n".join(out_lines) + "\n")
    print(f"Wrote {args.out}")


if __name__ == "__main__":
    main()
