"""Balanced paired benchmark runner for Experiments 1-3 of simd-cert-adaptive-two-lane-entropy."""

import os
import resource
import subprocess
import sys
import time
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "simd-cert-2l"
CORPUS_DIR = OUT / "corpus"
RES_DIR = PROBE_DIR / "results"
RES_DIR.mkdir(parents=True, exist_ok=True)


def run_measured(cmd):
    """Run subprocess and capture stdout + child rusage user/sys CPU ms and maxrss."""
    r0 = resource.getrusage(resource.RUSAGE_CHILDREN)
    t0 = time.perf_counter()
    p = subprocess.run(cmd, capture_output=True, text=True, check=True)
    wall_s = time.perf_counter() - t0
    r1 = resource.getrusage(resource.RUSAGE_CHILDREN)
    utime_ms = (r1.ru_utime - r0.ru_utime) * 1000.0
    stime_ms = (r1.ru_stime - r0.ru_stime) * 1000.0
    line = p.stdout.strip().splitlines()[-1]
    kv = dict(tok.split("=", 1) for tok in line.split("\t") if "=" in tok)
    kv["ru_utime_ms"] = f"{utime_ms:.3f}"
    kv["ru_stime_ms"] = f"{stime_ms:.3f}"
    kv["ru_cpu_ms"] = f"{utime_ms + stime_ms:.3f}"
    kv["py_wall_ms"] = f"{wall_s * 1000.0:.3f}"
    return kv


def rotate_order(items, r):
    n = len(items)
    rot = items[r % n :] + items[: r % n]
    return rot if (r % 2 == 0) else list(reversed(rot))


def run_verify():
    out_lines = []
    for variant in ["stock", "ft"]:
        exe = OUT / f"driver_{variant}"
        print(f"=== VERIFY {variant} ===", flush=True)
        p = subprocess.run([str(exe), "verify", str(CORPUS_DIR)], capture_output=True, text=True, check=True)
        print(p.stdout, end="", flush=True)
        out_lines.append(f"=== {variant} ===\n" + p.stdout)
    (RES_DIR / "verify.txt").write_text("\n".join(out_lines))


def run_exp1(warm_rounds=9, cold_rounds=5):
    exe = OUT / "driver_stock"
    arms = ["M0_pooled", "M1_f4_block", "M2_swar_2b", "M3_avx2_2b", "M4_avx2_3b"]
    corpora = ["wikidata_x4.bz2", "text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]
    cols = [
        "mode", "round", "corpus", "arm", "bytes", "wall_ms", "exec_ms", "wait_ms",
        "ru_cpu_ms", "gb_s_exec", "gb_s_wall", "hits", "cold_checks", "hash",
    ]
    rows = ["\t".join(cols)]
    for mode, cold_mb, n_rounds in [("warm", 0, warm_rounds), ("cold64", 64, cold_rounds)]:
        for corpus in corpora:
            cpath = CORPUS_DIR / corpus
            for r in range(1, n_rounds + 1):
                for arm in rotate_order(arms, r):
                    kv = run_measured([str(exe), "exp1", str(cpath), arm, str(cold_mb)])
                    kv["mode"] = mode
                    kv["round"] = str(r)
                    kv["corpus"] = corpus
                    rows.append("\t".join(kv.get(c, "0") for c in cols))
            print(f"exp1 {mode} {corpus} done ({n_rounds} rounds)", flush=True)
    (RES_DIR / "exp1_discovery.tsv").write_text("\n".join(rows) + "\n")


def run_exp2(rounds=7):
    exe = OUT / "driver_stock"
    arms = [
        "E0_serial",
        "E1_cert_1l",
        "E2_cert_2l_all",
        "E3_cert_2l_adapt7",
        "E4_cert_2l_adapt6",
        "E5_cert_2l_adapt8",
    ]
    corpora = ["wikidata_x4.bz2", "text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]
    cols = [
        "round", "corpus", "arm", "wall_ms", "exec_ms", "wait_ms", "disc_ms",
        "ru_utime_ms", "ru_stime_ms", "ru_cpu_ms", "blocks", "syms", "pairs2l",
        "cpu_ticks", "rss_kib", "minflt", "hash",
    ]
    rows = ["\t".join(cols)]
    for corpus in corpora:
        cpath = CORPUS_DIR / corpus
        for r in range(1, rounds + 1):
            for arm in rotate_order(arms, r):
                kv = run_measured([str(exe), "exp2", str(cpath), arm])
                kv["round"] = str(r)
                kv["corpus"] = corpus
                rows.append("\t".join(kv.get(c, "0") for c in cols))
        print(f"exp2 {corpus} done ({rounds} rounds)", flush=True)
    (RES_DIR / "exp2_entropy.tsv").write_text("\n".join(rows) + "\n")


def run_exp3(rounds=5):
    cols = [
        "round", "backend", "corpus", "w", "arm", "wall_ms", "ru_utime_ms", "ru_stime_ms",
        "ru_cpu_ms", "pass_ticks", "rss_kib", "minflt", "nvcsw", "ttfc_ms", "disc_ms",
        "scan_ms", "work_exec_ms", "work_wait_ms", "work_idle_ms", "caller_exec_ms",
        "pairs2l", "runts", "helped", "fb", "open_tours", "flat_fb", "raw", "fold",
    ]
    rows = ["\t".join(cols)]

    # Grid 3A: Primary wikidata_x4 across {stock, ft} x W in {1, 2, 3, 8}
    wiki_arms_by_w = {
        1: ["BZ", "BZ2L", "P0", "CP1", "CP2"],
        2: ["BZ", "BZ_2W", "BZ2L", "P0", "CP1", "CP1_noassist", "CP1_f4", "CP2", "CP2_noassist"],
        3: ["BZ", "BZ2L", "P0", "CP1", "CP2"],
        8: ["BZ", "BZ_2W", "BZ2L", "P0", "CP1", "CP2"],
    }
    wiki_path = CORPUS_DIR / "wikidata_x4.bz2"
    for backend in ["stock", "ft"]:
        exe = OUT / f"driver_{backend}"
        for w, arms in wiki_arms_by_w.items():
            for r in range(1, rounds + 1):
                for arm in rotate_order(arms, r):
                    kv = run_measured([str(exe), "exp3", str(wiki_path), arm, str(w)])
                    kv["round"] = str(r)
                    kv["backend"] = backend
                    kv["corpus"] = "wikidata_x4.bz2"
                    rows.append("\t".join(kv.get(c, "0") for c in cols))
            print(f"exp3 {backend} wikidata_x4 w={w} done ({rounds} rounds)", flush=True)

    # Grid 3B: Secondary guard corpora on FT at W=2
    guard_arms = ["BZ", "BZ2L", "P0", "CP1", "CP2"]
    exe_ft = OUT / "driver_ft"
    for corpus in ["text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]:
        cpath = CORPUS_DIR / corpus
        for r in range(1, rounds + 1):
            for arm in rotate_order(guard_arms, r):
                kv = run_measured([str(exe_ft), "exp3", str(cpath), arm, "2"])
                kv["round"] = str(r)
                kv["backend"] = "ft"
                kv["corpus"] = corpus
                rows.append("\t".join(kv.get(c, "0") for c in cols))
        print(f"exp3 ft {corpus} w=2 done ({rounds} rounds)", flush=True)

    (RES_DIR / "exp3_e2e.tsv").write_text("\n".join(rows) + "\n")


if __name__ == "__main__":
    cmds = sys.argv[1:] or ["verify", "exp1", "exp2", "exp3"]
    for c in cmds:
        if c == "verify":
            run_verify()
        elif c == "exp1":
            run_exp1()
        elif c == "exp2":
            run_exp2()
        elif c == "exp3":
            run_exp3()
        else:
            sys.exit(f"unknown command: {c}")
