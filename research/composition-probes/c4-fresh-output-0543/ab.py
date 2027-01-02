#!/usr/bin/env python3
"""Paired interleaved A/B runner for c4_fresh_probe binaries.

Each round invokes A and B in alternating order as separate processes; each
process performs `warmup` discarded calls followed by `inner` measured calls
(fresh mode drops Vec<u8> between every call; reuse mode reuses a pre-faulted
buffer). Computes geometric mean ratio (B / A) with 95% Student-t CI over the
paired rounds, plus median user/sys CPU, minor faults, and peak RSS.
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


def run_batch(exe: str, path: str, w: int, mode: str, inner: int, warmup: int) -> dict:
    res = subprocess.run(
        [exe, path, str(w), str(inner), mode, str(warmup)],
        capture_output=True, text=True, check=True,
    )
    rows = [l.split("\t") for l in res.stdout.strip().splitlines()[1:]]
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
    m = statistics.mean(logs)
    if len(logs) < 2:
        return math.exp(m), math.exp(m), math.exp(m)
    sd = statistics.stdev(logs)
    half = t_crit(len(logs) - 1) * sd / math.sqrt(len(logs))
    return math.exp(m), math.exp(m - half), math.exp(m + half)


def compare(exe_a: str, exe_b: str, path: str, w: int, mode: str, rounds: int, inner: int, warmup: int):
    ra, rb = [], []
    for i in range(rounds):
        if i % 2 == 0:
            a = run_batch(exe_a, path, w, mode, inner, warmup)
            b = run_batch(exe_b, path, w, mode, inner, warmup)
        else:
            b = run_batch(exe_b, path, w, mode, inner, warmup)
            a = run_batch(exe_a, path, w, mode, inner, warmup)
        assert (a["len"], a["hash"]) == (b["len"], b["hash"]), f"mismatch round {i}"
        ra.append(a)
        rb.append(b)
    ratios = [b["wall"] / a["wall"] for a, b in zip(ra, rb)]
    gm, lo, hi = geomean_ci(ratios)
    def med(rs, k):
        return statistics.median(r[k] for r in rs)
    return {
        "gm": gm, "lo": lo, "hi": hi,
        "a_wall": med(ra, "wall"), "b_wall": med(rb, "wall"),
        "a_user": med(ra, "user"), "b_user": med(rb, "user"),
        "a_sys": med(ra, "sys"), "b_sys": med(rb, "sys"),
        "a_flt": med(ra, "minflt"), "b_flt": med(rb, "minflt"),
        "a_rss": max(r["maxrss"] for r in ra), "b_rss": max(r["maxrss"] for r in rb),
        "a_fb": sum(r["fb"] for r in ra), "b_fb": sum(r["fb"] for r in rb),
        "len": ra[0]["len"], "hash": ra[0]["hash"],
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("label_a")
    ap.add_argument("exe_a")
    ap.add_argument("label_b")
    ap.add_argument("exe_b")
    ap.add_argument("--rounds", type=int, default=6)
    ap.add_argument("--inner", type=int, default=3)
    ap.add_argument("--warmup", type=int, default=1)
    ap.add_argument("--cases", required=True)
    ap.add_argument("--modes", default="fresh,reuse")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    out_lines = [
        "corpus\tworkers\tmode\tratio_gm\tci_lo\tci_hi\ta_wall\tb_wall\ta_user\tb_user\ta_sys\tb_sys\ta_flt\tb_flt\ta_rss\tb_rss\ta_fb\tb_fb\tout_len\thash"
    ]
    print(f"=== {args.label_b} / {args.label_a} ({args.rounds}x{args.inner} paired) ===", flush=True)
    for item in args.cases.split(";"):
        name, path, ws = item.split(":")
        for w in [int(x) for x in ws.split(",")]:
            for mode in args.modes.split(","):
                s = compare(args.exe_a, args.exe_b, path, w, mode, args.rounds, args.inner, args.warmup)
                out_lines.append(
                    f"{name}\t{w}\t{mode}\t{s['gm']:.4f}\t{s['lo']:.4f}\t{s['hi']:.4f}\t"
                    f"{s['a_wall']:.2f}\t{s['b_wall']:.2f}\t{s['a_user']:.2f}\t{s['b_user']:.2f}\t"
                    f"{s['a_sys']:.2f}\t{s['b_sys']:.2f}\t{s['a_flt']:.0f}\t{s['b_flt']:.0f}\t"
                    f"{s['a_rss']}\t{s['b_rss']}\t{s['a_fb']}\t{s['b_fb']}\t{s['len']}\t{s['hash']}"
                )
                print(
                    f"  {name:11s} {w:2d}W {mode:5s}  {s['gm']:.4f} [{s['lo']:.4f}, {s['hi']:.4f}]  "
                    f"wall {s['a_wall']:6.1f}->{s['b_wall']:6.1f}  "
                    f"usr {s['a_user']:6.1f}->{s['b_user']:6.1f}  "
                    f"sys {s['a_sys']:5.1f}->{s['b_sys']:5.1f}  "
                    f"flt {s['a_flt']:6.0f}->{s['b_flt']:6.0f}  "
                    f"rss {s['b_rss']/max(1,s['a_rss']):.3f}x  fb {s['a_fb']}/{s['b_fb']}",
                    flush=True,
                )
    Path(args.out).write_text("\n".join(out_lines) + "\n")
    print(f"Wrote {args.out}")


if __name__ == "__main__":
    main()
