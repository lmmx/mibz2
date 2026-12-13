"""Run exactness verification, paired benchmark grids, guard checks, and traced attribution."""

import os
import random
import subprocess
import sys
import time
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
BIN_DIR = ROOT / "target" / "caller-participative-streaming-reader"
CORPUS_DIR = ROOT / "target" / "corpus"
WIKIDATA = CORPUS_DIR / "wikidata.bz2"
RES_DIR = PROBE_DIR / "results"
RES_DIR.mkdir(parents=True, exist_ok=True)

EXPECTED_BYTES_X4 = 838_800_784
EXPECTED_BLOCKS_X4 = 1_724
EXPECTED_FOLD_X4 = 2207528678264994632


def run_child_rusage(cmd):
    """Run child process via os.fork/os.execv + os.wait4 for exact per-process rusage."""
    r_fd, w_fd = os.pipe()
    t0 = time.perf_counter()
    pid = os.fork()
    if pid == 0:
        os.close(r_fd)
        os.dup2(w_fd, 1)
        os.close(w_fd)
        os.execv(str(cmd[0]), [str(x) for x in cmd])
    os.close(w_fd)
    chunks = []
    with os.fdopen(r_fd, "rb") as f:
        while True:
            b = f.read(65536)
            if not b:
                break
            chunks.append(b)
    _, status, ru = os.wait4(pid, 0)
    proc_wall_ms = (time.perf_counter() - t0) * 1000.0
    out = b"".join(chunks).decode("utf-8", "replace")
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"command failed (status={status}): {cmd}\n{out}")
    return out, {
        "proc_wall_ms": proc_wall_ms,
        "utime_ms": ru.ru_utime * 1000.0,
        "stime_ms": ru.ru_stime * 1000.0,
        "cpu_ms": (ru.ru_utime + ru.ru_stime) * 1000.0,
        "maxrss_kib": ru.ru_maxrss,
        "minflt": ru.ru_minflt,
        "nvcsw": ru.ru_nvcsw,
        "nivcsw": ru.ru_nivcsw,
    }


def parse_kv(line: str) -> dict:
    d = {}
    for tok in line.split()[1:]:
        if "=" in tok:
            k, v = tok.split("=", 1)
            d[k] = v
    return d


def run_primary_grid(rounds: int = 5):
    """Primary Wikidata x4 paired alternating grid across S and FT kernels."""
    arms = [
        # (label, kernel, route, threads, window)
        ("seq_1", "S", "seq", 1, 0),
        ("seq_1", "FT", "seq", 1, 0),
        ("bz_w1_s4", "S", "bz", 1, 4),
        ("bz_w1_s4", "FT", "bz", 1, 4),
        ("bz_w2_s8", "S", "bz", 2, 8),
        ("bz_w2_s8", "FT", "bz", 2, 8),
        ("bz_w3_s12", "S", "bz", 3, 12),
        ("bz_w3_s12", "FT", "bz", 3, 12),
        ("bz_w8_s32", "S", "bz", 8, 32),
        ("bz_w8_s32", "FT", "bz", 8, 32),
        ("bz_w8_s16", "S", "bz", 8, 16),
        ("bz_w8_s16", "FT", "bz", 8, 16),
        ("pool_t2", "S", "pool", 2, 4),
        ("pool_t2", "FT", "pool", 2, 4),
        ("pool_t3", "S", "pool", 3, 8),
        ("pool_t3", "FT", "pool", 3, 8),
        ("pool_t8", "S", "pool", 8, 28),
        ("pool_t8", "FT", "pool", 8, 28),
        ("cp_idle_t2_w4", "S", "cp_idle", 2, 4),
        ("cp_idle_t2_w4", "FT", "cp_idle", 2, 4),
        ("cp_idle_t3_w6", "S", "cp_idle", 3, 6),
        ("cp_idle_t3_w6", "FT", "cp_idle", 3, 6),
        ("cp_idle_t8_w16", "S", "cp_idle", 8, 16),
        ("cp_idle_t8_w16", "FT", "cp_idle", 8, 16),
        ("cp_base_t2_w4", "S", "cp_base", 2, 4),
        ("cp_base_t2_w4", "FT", "cp_base", 2, 4),
        ("cp_full_t1_w2", "S", "cp_full", 1, 2),
        ("cp_full_t1_w2", "FT", "cp_full", 1, 2),
        ("cp_full_t2_w4", "S", "cp_full", 2, 4),
        ("cp_full_t2_w4", "FT", "cp_full", 2, 4),
        ("cp_full_t3_w6", "S", "cp_full", 3, 6),
        ("cp_full_t3_w6", "FT", "cp_full", 3, 6),
        ("cp_full_t8_w16", "S", "cp_full", 8, 16),
        ("cp_full_t8_w16", "FT", "cp_full", 8, 16),
        ("cp_full_t8_w32", "S", "cp_full", 8, 32),
        ("cp_full_t8_w32", "FT", "cp_full", 8, 32),
        ("cp_staged_t2_w4", "S", "cp_staged", 2, 4),
        ("cp_staged_t2_w4", "FT", "cp_staged", 2, 4),
        ("cp_staged_t3_w6", "S", "cp_staged", 3, 6),
        ("cp_staged_t3_w6", "FT", "cp_staged", 3, 6),
        ("cp_staged_t8_w16", "S", "cp_staged", 8, 16),
        ("cp_staged_t8_w16", "FT", "cp_staged", 8, 16),
    ]

    bin_map = {"S": BIN_DIR / "stock", "FT": BIN_DIR / "flat"}
    out_path = RES_DIR / "primary_wikidata_x4.tsv"
    header = [
        "round",
        "order_idx",
        "label",
        "kernel",
        "route",
        "threads",
        "window",
        "wall_ms",
        "utime_ms",
        "stime_ms",
        "cpu_ms",
        "maxrss_kib",
        "minflt",
        "nvcsw",
        "nivcsw",
        "bytes",
        "blocks",
        "fold",
        "caller_base",
        "caller_full",
        "caller_yield",
        "caller_stg_done",
        "workers",
        "wkr_from_yield",
        "seams",
        "fp_skip",
    ]
    rng = random.Random(20261212)
    with out_path.open("w") as f:
        f.write("\t".join(header) + "\n")
        for r in range(1, rounds + 1):
            order = list(arms)
            rng.shuffle(order)
            print(f"=== Primary round {r}/{rounds} ({len(order)} arms) ===", flush=True)
            for idx, (label, kernel, route, threads, window) in enumerate(order):
                cmd = [
                    bin_map[kernel],
                    "run",
                    route,
                    WIKIDATA,
                    "4",
                    str(threads),
                    str(window),
                ]
                out, ru = run_child_rusage(cmd)
                res_kv = {}
                cp_kv = {}
                for line in out.splitlines():
                    if line.startswith("RESULT "):
                        res_kv = parse_kv(line)
                    elif line.startswith("CPMETA "):
                        cp_kv = parse_kv(line)
                assert int(res_kv["bytes"]) == EXPECTED_BYTES_X4
                assert int(res_kv["fold"]) == EXPECTED_FOLD_X4
                row = [
                    str(r),
                    str(idx),
                    label,
                    kernel,
                    route,
                    str(threads),
                    str(window),
                    res_kv["wall_ms"],
                    f"{ru['utime_ms']:.3f}",
                    f"{ru['stime_ms']:.3f}",
                    f"{ru['cpu_ms']:.3f}",
                    str(ru["maxrss_kib"]),
                    str(ru["minflt"]),
                    str(ru["nvcsw"]),
                    str(ru["nivcsw"]),
                    res_kv["bytes"],
                    res_kv["blocks"],
                    res_kv["fold"],
                    cp_kv.get("caller_base", "0"),
                    cp_kv.get("caller_full", "0"),
                    cp_kv.get("caller_yield", "0"),
                    cp_kv.get("caller_stg_done", "0"),
                    cp_kv.get("workers", "0"),
                    cp_kv.get("wkr_from_yield", "0"),
                    cp_kv.get("seams", "0"),
                    cp_kv.get("fp_skip", "0"),
                ]
                f.write("\t".join(row) + "\n")
                f.flush()
    print(f"wrote {out_path}", flush=True)


def run_guard_grid(rounds: int = 5):
    """Secondary guard corpora (text, random, runs, multistream) at T=2 and T=3."""
    corpora = ["text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]
    arms = [
        ("seq_1", "seq", 1, 0),
        ("bz_w2_s8", "bz", 2, 8),
        ("pool_t2", "pool", 2, 4),
        ("cp_idle_t2_w4", "cp_idle", 2, 4),
        ("cp_full_t2_w4", "cp_full", 2, 4),
        ("cp_staged_t2_w4", "cp_staged", 2, 4),
        ("bz_w3_s12", "bz", 3, 12),
        ("pool_t3", "pool", 3, 8),
        ("cp_full_t3_w6", "cp_full", 3, 6),
        ("cp_staged_t3_w6", "cp_staged", 3, 6),
    ]
    out_path = RES_DIR / "guards.tsv"
    header = [
        "corpus",
        "round",
        "label",
        "route",
        "threads",
        "window",
        "wall_ms",
        "utime_ms",
        "stime_ms",
        "cpu_ms",
        "maxrss_kib",
        "minflt",
        "bytes",
        "fold",
    ]
    rng = random.Random(20261213)
    with out_path.open("w") as f:
        f.write("\t".join(header) + "\n")
        for cname in corpora:
            cpath = CORPUS_DIR / cname
            if not cpath.exists():
                continue
            ref_fold = None
            print(f"=== Guard corpus {cname} ({rounds} rounds) ===", flush=True)
            for r in range(1, rounds + 1):
                order = list(arms)
                rng.shuffle(order)
                for label, route, threads, window in order:
                    cmd = [
                        BIN_DIR / "stock",
                        "run",
                        route,
                        cpath,
                        "1",
                        str(threads),
                        str(window),
                    ]
                    out, ru = run_child_rusage(cmd)
                    res_kv = {}
                    for line in out.splitlines():
                        if line.startswith("RESULT "):
                            res_kv = parse_kv(line)
                    if ref_fold is None:
                        ref_fold = (res_kv["bytes"], res_kv["fold"])
                    else:
                        assert (res_kv["bytes"], res_kv["fold"]) == ref_fold, (
                            f"guard {cname} {label} fold mismatch"
                        )
                    row = [
                        cname,
                        str(r),
                        label,
                        route,
                        str(threads),
                        str(window),
                        res_kv["wall_ms"],
                        f"{ru['utime_ms']:.3f}",
                        f"{ru['stime_ms']:.3f}",
                        f"{ru['cpu_ms']:.3f}",
                        str(ru["maxrss_kib"]),
                        str(ru["minflt"]),
                        res_kv["bytes"],
                        res_kv["fold"],
                    ]
                    f.write("\t".join(row) + "\n")
                    f.flush()
    print(f"wrote {out_path}", flush=True)


def run_traced_diag(rounds: int = 3):
    """Per-thread schedstat + delivery wait latency attribution on traced binaries."""
    arms = [
        ("bz_w2_s8", "S", "bz", 2, 8),
        ("bz_w2_s8", "FT", "bz", 2, 8),
        ("bz_w8_s32", "S", "bz", 8, 32),
        ("bz_w8_s32", "FT", "bz", 8, 32),
        ("pool_t2", "S", "pool", 2, 4),
        ("pool_t2", "FT", "pool", 2, 4),
        ("pool_t8", "S", "pool", 8, 28),
        ("pool_t8", "FT", "pool", 8, 28),
        ("cp_idle_t2_w4", "FT", "cp_idle", 2, 4),
        ("cp_base_t2_w4", "FT", "cp_base", 2, 4),
        ("cp_full_t2_w4", "S", "cp_full", 2, 4),
        ("cp_full_t2_w4", "FT", "cp_full", 2, 4),
        ("cp_staged_t2_w4", "S", "cp_staged", 2, 4),
        ("cp_staged_t2_w4", "FT", "cp_staged", 2, 4),
        ("cp_full_t3_w6", "FT", "cp_full", 3, 6),
        ("cp_staged_t3_w6", "FT", "cp_staged", 3, 6),
        ("cp_full_t8_w16", "S", "cp_full", 8, 16),
        ("cp_full_t8_w16", "FT", "cp_full", 8, 16),
        ("cp_staged_t8_w16", "S", "cp_staged", 8, 16),
        ("cp_staged_t8_w16", "FT", "cp_staged", 8, 16),
    ]
    bin_map = {"S": BIN_DIR / "traced_stock", "FT": BIN_DIR / "traced_flat"}
    out_path = RES_DIR / "traced_attribution.tsv"
    header = [
        "round",
        "label",
        "kernel",
        "route",
        "threads",
        "window",
        "wall_ms",
        "maxrss_kib",
        "caller_exec_ms",
        "caller_delay_ms",
        "scanner_exec_ms",
        "scanner_delay_ms",
        "feeder_exec_ms",
        "worker_exec_sum_ms",
        "worker_delay_sum_ms",
        "bz_work_wait_ms",
        "caller_base",
        "caller_full",
        "caller_yield",
        "caller_stg_done",
        "workers",
        "wkr_from_yield",
        "seams",
        "finder_ms",
        "refill_ms",
        "wait_ms",
        "seam_ms",
        "deliv_p50_us",
        "deliv_p95_us",
        "deliv_p99_us",
        "deliv_max_us",
    ]
    with out_path.open("w") as f:
        f.write("\t".join(header) + "\n")
        for r in range(1, rounds + 1):
            print(f"=== Traced diag round {r}/{rounds} ===", flush=True)
            for label, kernel, route, threads, window in arms:
                cmd = [
                    bin_map[kernel],
                    "run",
                    route,
                    WIKIDATA,
                    "4",
                    str(threads),
                    str(window),
                ]
                out, ru = run_child_rusage(cmd)
                res_kv = {}
                cp_kv = {}
                bz_kv = {}
                role_exec = {}
                role_delay = {}
                for line in out.splitlines():
                    if line.startswith("RESULT "):
                        res_kv = parse_kv(line)
                    elif line.startswith("CPMETA "):
                        cp_kv = parse_kv(line)
                    elif line.startswith("BZSTAGE "):
                        bz_kv = parse_kv(line)
                    elif line.startswith("THREAD "):
                        kv = parse_kv(line)
                        role = kv["role"]
                        role_exec[role] = role_exec.get(role, 0.0) + float(kv["exec_ms"])
                        role_delay[role] = role_delay.get(role, 0.0) + float(kv["delay_ms"])
                wkr_exec = (
                    role_exec.get("worker", 0.0)
                    + role_exec.get("pool-worker", 0.0)
                    + role_exec.get("cp-worker", 0.0)
                )
                wkr_delay = (
                    role_delay.get("worker", 0.0)
                    + role_delay.get("pool-worker", 0.0)
                    + role_delay.get("cp-worker", 0.0)
                )
                row = [
                    str(r),
                    label,
                    kernel,
                    route,
                    str(threads),
                    str(window),
                    res_kv["wall_ms"],
                    str(ru["maxrss_kib"]),
                    f"{role_exec.get('caller', 0.0):.3f}",
                    f"{role_delay.get('caller', 0.0):.3f}",
                    f"{role_exec.get('scanner', 0.0):.3f}",
                    f"{role_delay.get('scanner', 0.0):.3f}",
                    f"{role_exec.get('feeder', 0.0):.3f}",
                    f"{wkr_exec:.3f}",
                    f"{wkr_delay:.3f}",
                    bz_kv.get("work_wait_ms", "0"),
                    cp_kv.get("caller_base", "0"),
                    cp_kv.get("caller_full", "0"),
                    cp_kv.get("caller_yield", "0"),
                    cp_kv.get("caller_stg_done", "0"),
                    cp_kv.get("workers", "0"),
                    cp_kv.get("wkr_from_yield", "0"),
                    cp_kv.get("seams", "0"),
                    cp_kv.get("finder_ms", "0"),
                    cp_kv.get("refill_ms", "0"),
                    cp_kv.get("wait_ms", "0"),
                    cp_kv.get("seam_ms", "0"),
                    cp_kv.get("deliv_p50_us", "0"),
                    cp_kv.get("deliv_p95_us", "0"),
                    cp_kv.get("deliv_p99_us", "0"),
                    cp_kv.get("deliv_max_us", "0"),
                ]
                f.write("\t".join(row) + "\n")
                f.flush()
    print(f"wrote {out_path}", flush=True)


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else "all"
    if mode in ("all", "primary"):
        run_primary_grid(rounds=5)
    if mode in ("all", "guards"):
        run_guard_grid(rounds=5)
    if mode in ("all", "traced"):
        run_traced_diag(rounds=3)


if __name__ == "__main__":
    main()
