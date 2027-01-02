#!/usr/bin/env python3
"""Run paired interleaved four/five-arm comparisons using os.wait4 (wall, CPU, ru_maxrss)."""

import json
import math
import os
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

# Student-t 97.5% critical values (two-sided 95% CI) for df = n - 1.
T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
    6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
    11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131,
    16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
}


def arm_order(arms: list[str], r: int) -> list[str]:
    k = len(arms)
    rot = r % k
    seq = arms[rot:] + arms[:rot]
    if (r // k) % 2 == 1:
        seq = list(reversed(seq))
    return seq


def run_one(exe: str, mode: str, threads: int, infile: str, sim_cores: int | None) -> dict:
    cmd = [exe, mode, str(threads), infile]
    if sim_cores is not None:
        cmd.append(str(sim_cores))
    r_fd, w_fd = os.pipe()
    t0 = time.monotonic_ns()
    proc = subprocess.Popen(cmd, stdout=w_fd, stderr=subprocess.PIPE)
    os.close(w_fd)
    _, status, ru = os.wait4(proc.pid, 0)
    t1 = time.monotonic_ns()
    with os.fdopen(r_fd, "r") as f:
        out = f.read().strip()
    err = proc.stderr.read().decode("utf-8", errors="replace")
    proc.stderr.close()
    if status != 0:
        raise RuntimeError(f"{cmd} exited {status}: {err}")
    rec = json.loads(out)
    rec["proc_wall_s"] = (t1 - t0) / 1e9
    rec["wall_s"] = rec["wall_ns"] / 1e9
    rec["cpu_s"] = ru.ru_utime + ru.ru_stime
    rec["rss_kib"] = ru.ru_maxrss
    return rec


def paired_ratio(num: list[float], den: list[float]) -> tuple[float, float, float]:
    n = len(num)
    logs = [math.log(max(a, 1e-12) / max(b, 1e-12)) for a, b in zip(num, den)]
    mean = sum(logs) / n
    if n < 2:
        val = math.exp(mean)
        return val, val, val
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t = T95.get(n - 1, 1.96)
    return math.exp(mean), math.exp(mean - t * se), math.exp(mean + t * se)


def median(xs: list[float]) -> float:
    s = sorted(xs)
    m = len(s) // 2
    return s[m] if len(s) % 2 == 1 else 0.5 * (s[m - 1] + s[m])


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit("usage: run_screen.py CONFIG.json OUT.jsonl")
    cfg = json.loads(Path(sys.argv[1]).read_text())
    out_path = Path(sys.argv[2])
    out_path.parent.mkdir(parents=True, exist_ok=True)
    arms_map: dict[str, str] = cfg["arms"]
    arms = list(arms_map.keys())
    rounds: int = cfg["rounds"]
    corpora_dir = Path(cfg["corpora_dir"])
    cells: list[dict] = cfg["cells"]

    # Warmup / byte-exactness check across all arms and cells once before timing.
    expected_hashes: dict[str, tuple[int, str]] = {}
    with out_path.open("w") as out_f:
        for cell in cells:
            corpus = cell["corpus"]
            infile = str(corpora_dir / f"{corpus}.bz2")
            mode = cell["mode"]
            threads = cell["threads"]
            sim_cores = cell.get("sim_cores")
            cell_rounds = cell.get("rounds", rounds)
            # One untimed warmup round per arm.
            for arm in arms:
                rec = run_one(arms_map[arm], mode, threads, infile, sim_cores)
                key = (rec["bytes"], rec["hash"])
                if corpus not in expected_hashes:
                    expected_hashes[corpus] = key
                elif expected_hashes[corpus] != key:
                    raise RuntimeError(
                        f"HASH MISMATCH {corpus} {mode} T={threads} {arm}: got {key}, want {expected_hashes[corpus]}"
                    )
            # Timed interleaved rounds.
            for r in range(cell_rounds):
                for arm in arm_order(arms, r):
                    rec = run_one(arms_map[arm], mode, threads, infile, sim_cores)
                    key = (rec["bytes"], rec["hash"])
                    if key != expected_hashes[corpus]:
                        raise RuntimeError(
                            f"HASH MISMATCH {corpus} {mode} T={threads} r={r} {arm}: got {key}, want {expected_hashes[corpus]}"
                        )
                    row = {
                        "corpus": corpus,
                        "mode": mode,
                        "threads": threads,
                        "sim_cores": sim_cores,
                        "round": r,
                        "arm": arm,
                        **rec,
                    }
                    out_f.write(json.dumps(row) + "\n")
                    out_f.flush()
            print(f"done cell: {corpus} {mode} T={threads} sim={sim_cores} ({cell_rounds}r)", file=sys.stderr)


if __name__ == "__main__":
    main()
