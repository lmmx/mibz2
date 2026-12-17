#!/usr/bin/env python3
"""Paired alternating A/B runner and scorer for Investigation B:
Deferred Interval Tour (#3612) in BzReader::parallel_in_memory.

Collects per-child wall_ms (in-memory reader span), wait4 CPU ms (user+sys),
and wait4 peak RSS KiB, verifies exact byte count and hash parity on every run,
and computes paired geometric mean ratios with 95% Student-t CIs vs C0.
"""

import argparse
import json
import math
import os
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

# Two-sided 95% Student-t critical values for df = 1..30
T_CRIT_95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
    6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
    11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131,
    16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
    25: 2.060, 30: 2.042,
}


def t_crit(df: int) -> float:
    if df <= 0:
        return float("nan")
    if df in T_CRIT_95:
        return T_CRIT_95[df]
    return 1.96


def geo_ci(ratios: list[float]) -> tuple[float, float, float]:
    n = len(ratios)
    logs = [math.log(r) for r in ratios]
    mean = sum(logs) / n
    if n < 2:
        g = math.exp(mean)
        return g, g, g
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    half = t_crit(n - 1) * se
    return math.exp(mean), math.exp(mean - half), math.exp(mean + half)


def run_child(exe: str, args: list[str]) -> dict:
    p = subprocess.Popen(
        [exe, *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    out, err = p.communicate()
    # Wait via Popen already reaped child; to get per-child rusage cleanly, use os.wait4 directly.
    raise RuntimeError("unreachable")


def run_child_wait4(exe: str, args: list[str]) -> dict:
    r_fd, w_fd = os.pipe()
    err_r, err_w = os.pipe()
    pid = os.fork()
    if pid == 0:
        os.close(r_fd)
        os.close(err_r)
        os.dup2(w_fd, 1)
        os.dup2(err_w, 2)
        os.close(w_fd)
        os.close(err_w)
        os.execv(exe, [exe, *args])
    os.close(w_fd)
    os.close(err_w)
    out_chunks = []
    while True:
        chunk = os.read(r_fd, 65536)
        if not chunk:
            break
        out_chunks.append(chunk)
    os.close(r_fd)
    err_chunks = []
    while True:
        chunk = os.read(err_r, 65536)
        if not chunk:
            break
        err_chunks.append(chunk)
    os.close(err_r)
    _, status, ru = os.wait4(pid, 0)
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        err_txt = b"".join(err_chunks).decode("utf-8", "replace")
        raise RuntimeError(f"child failed (status={status}): {exe} {args}\n{err_txt}")
    line = b"".join(out_chunks).decode("utf-8").strip().splitlines()[-1]
    rec = json.loads(line)
    rec["cpu_ms"] = (ru.ru_utime + ru.ru_stime) * 1e3
    rec["user_ms"] = ru.ru_utime * 1e3
    rec["sys_ms"] = ru.ru_stime * 1e3
    rec["rss_kb"] = ru.ru_maxrss
    return rec


def run_cell(
    exe_map: dict[str, tuple[str, str]],
    arms: list[str],
    corpus_name: str,
    corpus_path: str,
    consume: str,
    workers: int,
    threads: int,
    rounds: int,
    tsv_rows: list[dict],
) -> None:
    by_arm = defaultdict(dict)
    ref_bytes = None
    ref_hash = None
    for rnd in range(rounds):
        order = arms if rnd % 2 == 0 else list(reversed(arms))
        for arm in order:
            exe, mode_arg = exe_map[arm]
            rec = run_child_wait4(
                exe,
                ["bench", mode_arg, consume, str(workers), str(threads), corpus_path],
            )
            if ref_bytes is None:
                ref_bytes = rec["bytes"]
                ref_hash = rec["hash"]
            else:
                if rec["bytes"] != ref_bytes or rec["hash"] != ref_hash:
                    raise RuntimeError(
                        f"PARITY FAILURE on {corpus_name} {consume} w={workers} arm={arm} r={rnd}: "
                        f"got ({rec['bytes']}, {rec['hash']}) vs ref ({ref_bytes}, {ref_hash})"
                    )
            row = {
                "corpus": corpus_name,
                "consume": consume,
                "workers": workers,
                "threads": threads,
                "round": rnd,
                "arm": arm,
                "wall_ms": rec["wall_ms"],
                "cpu_ms": rec["cpu_ms"],
                "user_ms": rec["user_ms"],
                "sys_ms": rec["sys_ms"],
                "rss_kb": rec["rss_kb"],
                "bytes": rec["bytes"],
                "hash": rec["hash"],
            }
            tsv_rows.append(row)
            by_arm[arm][rnd] = row

    ref_arm = arms[0]
    print(f"\n=== {corpus_name} | {consume} | w={workers} (t={threads}) | {rounds} rounds | {ref_bytes:,} B | hash={ref_hash} ===")
    print(f"{'Arm':<14} {'Wall ms':>9} {'MB/s':>8} {'Wall/Ref [95% CI]':>24} {'Wins':>5} {'CPU ms':>9} {'CPU/Ref [95% CI]':>24} {'RSS MiB':>8} {'RSS/Ref':>8}")
    for arm in arms:
        rows = [by_arm[arm][r] for r in range(rounds)]
        med_w = statistics.median(x["wall_ms"] for x in rows)
        med_c = statistics.median(x["cpu_ms"] for x in rows)
        med_r = statistics.median(x["rss_kb"] for x in rows) / 1024.0
        mbps = (ref_bytes / (med_w / 1e3)) / 1e6
        if arm == ref_arm:
            print(f"{arm:<14} {med_w:9.2f} {mbps:8.1f} {'1.0000 (ref)':>24} {'-':>5} {med_c:9.2f} {'1.0000 (ref)':>24} {med_r:8.2f} {'1.0000':>8}")
        else:
            w_ratios = [by_arm[arm][r]["wall_ms"] / by_arm[ref_arm][r]["wall_ms"] for r in range(rounds)]
            c_ratios = [by_arm[arm][r]["cpu_ms"] / by_arm[ref_arm][r]["cpu_ms"] for r in range(rounds)]
            r_ratios = [by_arm[arm][r]["rss_kb"] / by_arm[ref_arm][r]["rss_kb"] for r in range(rounds)]
            wg, wlo, whi = geo_ci(w_ratios)
            cg, clo, chi = geo_ci(c_ratios)
            rg, _, _ = geo_ci(r_ratios)
            wins = sum(1 for x in w_ratios if x < 1.0)
            print(
                f"{arm:<14} {med_w:9.2f} {mbps:8.1f} "
                f"{wg:.4f} [{wlo:.4f},{whi:.4f}] {wins:>2}/{rounds:<2} "
                f"{med_c:9.2f} {cg:.4f} [{clo:.4f},{chi:.4f}] {med_r:8.2f} {rg:8.4f}"
            )
    sys.stdout.flush()


def write_tsv(path: Path, rows: list[dict]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    cols = ["corpus", "consume", "workers", "threads", "round", "arm", "wall_ms", "cpu_ms", "user_ms", "sys_ms", "rss_kb", "bytes", "hash"]
    with path.open("w") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join(
                f"{r[c]:.4f}" if isinstance(r[c], float) else str(r[c])
                for c in cols
            ) + "\n")


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--exe", required=True)
    p.add_argument("--v0532-exe", default=None)
    p.add_argument("--stage", required=True, choices=["screen", "confirm", "guards", "v0532-anchor"])
    p.add_argument("--corpora-dir", required=True)
    p.add_argument("--out-tsv", required=True)
    p.add_argument("--arms", default=None, help="Comma-separated arms override")
    p.add_argument("--rounds", type=int, default=None)
    p.add_argument("--consumes", default=None, help="Comma-separated consume modes for confirm")
    p.add_argument("--workers", default=None, help="Comma-separated w:t pairs for confirm (e.g. 1:1,3:4,4:4)")
    args = p.parse_args()

    cdir = Path(args.corpora_dir)
    exe_map = {
        "C0": (args.exe, "C0"),
        "A": (args.exe, "A"),
        "B": (args.exe, "B"),
        "B2": (args.exe, "B2"),
        "C": (args.exe, "C"),
        "C2": (args.exe, "C2"),
        "D": (args.exe, "D"),
    }
    if args.v0532_exe:
        exe_map["v0.5.32"] = (args.v0532_exe, "C0")

    rows: list[dict] = []

    if args.stage == "screen":
        arms = args.arms.split(",") if args.arms else ["C0", "A", "B", "B2", "C", "D"]
        rounds = args.rounds or 5
        x1 = str(cdir / "wikidata-x1.bz2")
        for w, t in [(1, 1), (3, 4)]:
            for consume in ["lent", "read"]:
                run_cell(exe_map, arms, "wikidata-x1", x1, consume, w, t, rounds, rows)

    elif args.stage == "confirm":
        arms = args.arms.split(",") if args.arms else ["C0", "B", "B2", "C", "D"]
        rounds = args.rounds or 7
        consumes = args.consumes.split(",") if args.consumes else ["lent", "read"]
        if args.workers:
            grid = [tuple(int(x) for x in item.split(":")) for item in args.workers.split(",")]
        else:
            grid = [(1, 1), (3, 4), (4, 4)]
        x4 = str(cdir / "wikidata-x4.bz2")
        for w, t in grid:
            for consume in consumes:
                run_cell(exe_map, arms, "wikidata-x4", x4, consume, w, t, rounds, rows)

    elif args.stage == "guards":
        arms = args.arms.split(",") if args.arms else ["C0", "B", "C2"]
        rounds = args.rounds or 3
        guards = [
            ("text-x8", cdir / "text-x8.bz2"),
            ("text-x4", cdir / "text-x4.bz2"),
            ("records-x4", cdir / "records-x4.bz2"),
            ("random-x4", cdir / "random-x4.bz2"),
            ("runs-x32", cdir / "runs-x32.bz2"),
            ("pattern-x32", cdir / "pattern-x32.bz2"),
            ("onebyte-x32", cdir / "onebyte-x32.bz2"),
        ]
        for name, path in guards:
            run_cell(exe_map, arms, name, str(path), "lent", 3, 4, rounds, rows)

    elif args.stage == "v0532-anchor":
        assert args.v0532_exe, "--v0532-exe required"
        arms = args.arms.split(",") if args.arms else ["v0.5.32", "C0", "B", "C", "D"]
        rounds = args.rounds or 7
        x4 = str(cdir / "wikidata-x4.bz2")
        for w, t in [(1, 1), (3, 4)]:
            run_cell(exe_map, arms, "wikidata-x4", x4, "lent", w, t, rounds, rows)

    write_tsv(Path(args.out_tsv), rows)
    print(f"\nSaved {len(rows)} rows to {args.out_tsv}")


if __name__ == "__main__":
    main()
