#!/usr/bin/env python3
"""Paired measurement harness & statistical scorer for monoid-direct (#3503 follow-up).

Runs fresh processes pinned to `taskset -c 0-3` (caller runs inside MIBZ2_HEAVY_LOCK),
collects exact API time, wall time, wait4 user/sys/CPU, peak RSS, minor/major faults,
context switches, exercised width, length, and output fold checksum.
"""
from __future__ import annotations

import argparse
import datetime as dt
import math
import os
import statistics
import subprocess as sp
import time
from pathlib import Path

from stage_monoid import ARMS, DEST, ROOT, WIKI, X4, sha

GUARD_CORPORA = {
    "text-x8": ROOT / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2",
    "runs": ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    "records": ROOT / "research/pooled-division/corpora/records.bz2",
    "random": ROOT / "research/pooled-division/corpora/random.bz2",
}

# Two-sided 95% Student-t critical values for df = 1..30
T_CRIT_95 = {
    1: 12.7062, 2: 4.3027, 3: 3.1824, 4: 2.7764, 5: 2.5706,
    6: 2.4469, 7: 2.3646, 8: 2.3060, 9: 2.2622, 10: 2.2281,
    11: 2.2010, 12: 2.1788, 13: 2.1604, 14: 2.1448, 15: 2.1314,
    16: 2.1199, 17: 2.1098, 18: 2.1009, 19: 2.0930, 20: 2.0860,
}

HEADER = [
    "cell", "round", "order_idx", "arm", "route", "width",
    "api_ns", "wall_ns", "user_ns", "sys_ns", "cpu_ns",
    "maxrss_kb", "minflt", "majflt", "nvcsw", "nivcsw",
    "out_len", "fold_hex", "bin_sha256", "utc", "load1",
]


def loadavg1() -> str:
    return Path("/proc/loadavg").read_text().split()[0]


def run_one(exe: Path, corpus: Path, route: str, cpus: str) -> dict[str, str | int]:
    cmd = ["taskset", "-c", cpus, str(exe), str(corpus), route, "time"]
    t0 = time.monotonic_ns()
    p = sp.Popen(cmd, stdout=sp.PIPE, stderr=sp.PIPE)
    assert p.stdout is not None and p.stderr is not None
    out = p.stdout.read().decode().strip()
    err = p.stderr.read().decode().strip()
    _, status, ru = os.wait4(p.pid, 0)
    wall_ns = time.monotonic_ns() - t0
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"Child failed ({cmd}): status={status} stderr={err}")
    width_s, api_ns_s, out_len_s, fold_hex = out.split("\t")
    user_ns = int(round(ru.ru_utime * 1e9))
    sys_ns = int(round(ru.ru_stime * 1e9))
    return {
        "width": int(width_s),
        "api_ns": int(api_ns_s),
        "wall_ns": wall_ns,
        "user_ns": user_ns,
        "sys_ns": sys_ns,
        "cpu_ns": user_ns + sys_ns,
        "maxrss_kb": int(ru.ru_maxrss),
        "minflt": int(ru.ru_minflt),
        "majflt": int(ru.ru_majflt),
        "nvcsw": int(ru.ru_nvcsw),
        "nivcsw": int(ru.ru_nivcsw),
        "out_len": int(out_len_s),
        "fold_hex": fold_hex,
        "utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "load1": loadavg1(),
    }


def collect_cell(
    cell: str,
    corpus: Path,
    route: str,
    arms: list[str],
    rounds: int,
    cpus: str,
    warmup: bool,
    out_fh,
) -> None:
    exes = {a: DEST / a / "probe" for a in arms}
    shas = {a: sha(exes[a]) for a in arms}
    expected_len = None
    expected_fold = None
    if warmup:
        for a in arms:
            r = run_one(exes[a], corpus, route, cpus)
            expected_len = r["out_len"] if expected_len is None else expected_len
            expected_fold = r["fold_hex"] if expected_fold is None else expected_fold
            assert r["out_len"] == expected_len and r["fold_hex"] == expected_fold
    for rd in range(rounds):
        rot = rd % len(arms)
        order = arms[rot:] + arms[:rot]
        if rd % 2 == 1:
            order = list(reversed(order))
        for idx, a in enumerate(order):
            r = run_one(exes[a], corpus, route, cpus)
            if expected_len is None:
                expected_len, expected_fold = r["out_len"], r["fold_hex"]
            assert r["out_len"] == expected_len, (cell, a, r["out_len"], expected_len)
            assert r["fold_hex"] == expected_fold, (cell, a, r["fold_hex"], expected_fold)
            row = [
                cell, str(rd), str(idx), a, route, str(r["width"]),
                str(r["api_ns"]), str(r["wall_ns"]), str(r["user_ns"]), str(r["sys_ns"]), str(r["cpu_ns"]),
                str(r["maxrss_kb"]), str(r["minflt"]), str(r["majflt"]), str(r["nvcsw"]), str(r["nivcsw"]),
                str(r["out_len"]), str(r["fold_hex"]), shas[a], str(r["utc"]), str(r["load1"]),
            ]
            out_fh.write("\t".join(row) + "\n")
            out_fh.flush()


def paired_ratio(xs: list[float], ys: list[float]) -> tuple[float, float, float, int]:
    assert len(xs) == len(ys) and len(xs) >= 2
    logs = [math.log(x / y) for x, y in zip(xs, ys)]
    mean = statistics.fmean(logs)
    sd = statistics.stdev(logs)
    se = sd / math.sqrt(len(logs))
    t = T_CRIT_95[len(logs) - 1]
    wins = sum(1 for x, y in zip(xs, ys) if x < y)
    return math.exp(mean), math.exp(mean - t * se), math.exp(mean + t * se), wins


def score_tsv(path: Path) -> None:
    rows: list[dict[str, str]] = []
    with path.open() as f:
        hdr = f.readline().rstrip("\n").split("\t")
        for line in f:
            if not line.strip():
                continue
            rows.append(dict(zip(hdr, line.rstrip("\n").split("\t"))))

    cells = []
    for r in rows:
        if r["cell"] not in cells:
            cells.append(r["cell"])

    for cell in cells:
        crows = [r for r in rows if r["cell"] == cell]
        arms = []
        for r in crows:
            if r["arm"] not in arms:
                arms.append(r["arm"])
        rounds = sorted({int(r["round"]) for r in crows})
        print(f"\n=== CELL: {cell} (n={len(rounds)} paired rounds, route={crows[0]['route']}, width={crows[0]['width']}) ===")
        print(f"{'Arm':12s} {'API ms':>9s} {'Wall ms':>9s} {'CPU ms':>9s} {'User ms':>9s} {'Sys ms':>8s} {'RSS MiB':>8s} {'MinFlt':>9s}")
        by_arm: dict[str, dict[int, dict[str, str]]] = {a: {} for a in arms}
        for r in crows:
            by_arm[r["arm"]][int(r["round"])] = r
        for a in arms:
            rs = [by_arm[a][rd] for rd in rounds]
            med = lambda k, div: statistics.median(int(x[k]) / div for x in rs)
            print(
                f"{a:12s} {med('api_ns', 1e6):9.2f} {med('wall_ns', 1e6):9.2f} "
                f"{med('cpu_ns', 1e6):9.2f} {med('user_ns', 1e6):9.2f} {med('sys_ns', 1e6):8.2f} "
                f"{med('maxrss_kb', 1024.0):8.2f} {med('minflt', 1.0):9.0f}"
            )

        pairs = [
            ("spell", "stock"),
            ("project", "stock"),
            ("monoid", "stock"),
            ("monoid_sd", "stock"),
            ("monoid_sd", "spell"),
            ("monoid_sd", "project"),
            ("monoid_sd", "monoid"),
            ("monoid_sd_v2", "stock"),
            ("monoid_sd_v2", "spell"),
            ("monoid_sd_v2", "project"),
        ]
        print("\nPaired geometric mean ratios [95% Student-t CI] (wins/N):")
        print(f"{'Pair':22s} {'API ratio [95% CI]':>26s} {'W':>4s} {'Wall':>8s} {'CPU [95% CI]':>26s} {'User':>8s} {'Sys':>8s} {'RSS':>8s} {'Flt':>8s}")
        for num, den in pairs:
            if num not in by_arm or den not in by_arm:
                continue
            def vals(a: str, k: str) -> list[float]:
                return [max(1.0, float(by_arm[a][rd][k])) for rd in rounds]
            api_g, api_lo, api_hi, w = paired_ratio(vals(num, "api_ns"), vals(den, "api_ns"))
            wall_g, _, _, _ = paired_ratio(vals(num, "wall_ns"), vals(den, "wall_ns"))
            cpu_g, cpu_lo, cpu_hi, _ = paired_ratio(vals(num, "cpu_ns"), vals(den, "cpu_ns"))
            usr_g, _, _, _ = paired_ratio(vals(num, "user_ns"), vals(den, "user_ns"))
            sys_g, _, _, _ = paired_ratio(vals(num, "sys_ns"), vals(den, "sys_ns"))
            rss_g, _, _, _ = paired_ratio(vals(num, "maxrss_kb"), vals(den, "maxrss_kb"))
            flt_g, _, _, _ = paired_ratio(vals(num, "minflt"), vals(den, "minflt"))
            print(
                f"{num + '/' + den:22s} {api_g:6.4f} [{api_lo:.4f}, {api_hi:.4f}] "
                f"{w:2d}/{len(rounds):<1d} {wall_g:8.4f} "
                f"{cpu_g:6.4f} [{cpu_lo:.4f}, {cpu_hi:.4f}] "
                f"{usr_g:8.4f} {sys_g:8.4f} {rss_g:8.4f} {flt_g:8.4f}"
            )


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("collect")
    c.add_argument("--grid", choices=["primary", "native", "guards", "primary_v2", "native_v2", "guards_v2"], required=True)
    c.add_argument("--out", type=Path, required=True)
    c.add_argument("--cpus", default="0-3")
    s = sub.add_parser("score")
    s.add_argument("tsv", type=Path)
    args = ap.parse_args()

    if args.cmd == "score":
        score_tsv(args.tsv)
        return

    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w") as fh:
        fh.write("\t".join(HEADER) + "\n")
        if args.grid == "primary":
            collect_cell("wiki_x4_service10", X4, "service", ["stock", "spell", "project", "monoid", "monoid_sd"], 8, args.cpus, True, fh)
        elif args.grid == "native":
            collect_cell("wiki_x1_native4", WIKI, "native", ["stock", "spell", "project", "monoid", "monoid_sd"], 4, args.cpus, True, fh)
        elif args.grid == "guards":
            garms = ["stock", "spell", "monoid", "monoid_sd"]
            for name, path in GUARD_CORPORA.items():
                collect_cell(f"guard_{name}_service10", path, "service", garms, 4, args.cpus, True, fh)
        elif args.grid == "primary_v2":
            collect_cell("wiki_x4_service10_v2", X4, "service", ["stock", "spell", "project", "monoid_sd_v2"], 8, args.cpus, True, fh)
        elif args.grid == "native_v2":
            collect_cell("wiki_x1_native4_v2", WIKI, "native", ["stock", "spell", "project", "monoid_sd_v2"], 4, args.cpus, True, fh)
        elif args.grid == "guards_v2":
            garms = ["stock", "spell", "monoid_sd_v2"]
            for name, path in GUARD_CORPORA.items():
                collect_cell(f"guard_{name}_service10_v2", path, "service", garms, 4, args.cpus, True, fh)


if __name__ == "__main__":
    main()
