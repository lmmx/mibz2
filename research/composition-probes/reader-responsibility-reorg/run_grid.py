"""Run exactness/malformed verification, balanced paired regime/guard grids, and traced diagnostics."""

import os
import subprocess
import sys
import time
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
BIN_DIR = ROOT / "target" / "reader-responsibility-reorg"
CORPUS_DIR = ROOT / "target" / "corpus"
WIKIDATA = CORPUS_DIR / "wikidata.bz2"
GEN_DIR = CORPUS_DIR / "gen"
RES_DIR = PROBE_DIR / "results"
RES_DIR.mkdir(parents=True, exist_ok=True)

ARMS = ["BZ_4W", "BZ_2W", "POOL", "REORG_LEAN", "REORG_HELP", "REORG_CSCAN"]
GUARD_ARMS = ["BZ_4W", "POOL", "REORG_LEAN", "REORG_HELP", "REORG_CSCAN"]
WORKERS = [1, 2, 3, 8]
MODES = ["C", "FT"]

EXPECTED_BYTES_X4 = 838_800_784
EXPECTED_BLOCKS_X4 = 1_724
EXPECTED_FOLD_X4 = 2207528678264994632


def exe_for(mode: str, traced: bool = False) -> Path:
    if traced:
        return BIN_DIR / ("traced_flat" if mode == "FT" else "traced_expr")
    return BIN_DIR / ("flat" if mode == "FT" else "expr")


def run_child_rusage(cmd):
    """Run subprocess via fork/exec + os.wait4 to collect exact child rusage."""
    r_fd, w_fd = os.pipe()
    t0 = time.monotonic()
    pid = os.fork()
    if pid == 0:
        os.close(r_fd)
        os.dup2(w_fd, 1)
        os.close(w_fd)
        os.execv(str(cmd[0]), [str(x) for x in cmd])
    os.close(w_fd)
    chunks = []
    while True:
        b = os.read(r_fd, 65536)
        if not b:
            break
        chunks.append(b)
    os.close(r_fd)
    _, status, ru = os.wait4(pid, 0)
    wall_s = time.monotonic() - t0
    out = b"".join(chunks).decode("utf-8", errors="replace").strip()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"cmd failed ({status}): {cmd}\n{out}")
    return out, {
        "wall_ms": wall_s * 1000.0,
        "ru_utime_ms": ru.ru_utime * 1000.0,
        "ru_stime_ms": ru.ru_stime * 1000.0,
        "ru_cpu_ms": (ru.ru_utime + ru.ru_stime) * 1000.0,
        "ru_maxrss_kb": ru.ru_maxrss,
        "ru_minflt": ru.ru_minflt,
        "ru_majflt": ru.ru_majflt,
        "ru_nvcsw": ru.ru_nvcsw,
        "ru_nivcsw": ru.ru_nivcsw,
    }


def parse_kv(line: str) -> dict:
    d = {}
    for tok in line.split():
        if "=" in tok:
            k, v = tok.split("=", 1)
            d[k] = v
    return d


def do_verify():
    rows = []
    # 1. Wikidata x1 across all 6 arms + ShortReader across C and FT
    for mode in MODES:
        exe = exe_for(mode, traced=False)
        for arm in ARMS + ["REORG_LEAN_SHORT", "REORG_HELP_SHORT", "REORG_CSCAN_SHORT"]:
            w = 3 if arm.endswith("_SHORT") else 3
            out, _ = run_child_rusage([exe, "verify", mode, WIKIDATA, "1", arm, str(w)])
            kv = parse_kv(out)
            rows.append((mode, "wikidata_x1", arm, w, kv["bytes"], kv["blocks"], kv["sum"], "PASS"))
            print(out, flush=True)
        # Wikidata x4 at W=1, 2, 8 for all REORG arms + BZ_4W
        for w in [1, 2, 8]:
            for arm in ["BZ_4W", "REORG_LEAN", "REORG_HELP", "REORG_CSCAN"]:
                out, _ = run_child_rusage([exe, "verify", mode, WIKIDATA, "4", arm, str(w)])
                kv = parse_kv(out)
                assert int(kv["bytes"]) == EXPECTED_BYTES_X4
                assert int(kv["blocks"]) == EXPECTED_BLOCKS_X4
                assert int(kv["sum"]) == EXPECTED_FOLD_X4
                rows.append((mode, "wikidata_x4", arm, w, kv["bytes"], kv["blocks"], kv["sum"], "PASS"))
                print(out, flush=True)
        # Guards (text, random, runs, records)
        for g in ["text", "random", "runs", "records"]:
            gp = GEN_DIR / f"{g}.bz2"
            for arm in GUARD_ARMS:
                out, _ = run_child_rusage([exe, "verify", mode, gp, "1", arm, "3"])
                kv = parse_kv(out)
                rows.append((mode, g, arm, 3, kv["bytes"], kv["blocks"], kv["sum"], "PASS"))
                print(out, flush=True)
        # Malformed + run-bomb safety on BOTH untimed and traced builds
        for traced in [False, True]:
            mexe = exe_for(mode, traced=traced)
            out, _ = run_child_rusage([mexe, "malformed", mode, WIKIDATA, GEN_DIR / "runs.bz2"])
            print(f"traced={traced} mode={mode} {out}", flush=True)
            rows.append((mode, f"malformed_traced{int(traced)}", "ALL_REORG", 0, 0, 0, 0, out))

    p = RES_DIR / "verify.tsv"
    with p.open("w") as f:
        f.write("mode\tcorpus\tarm\tworkers\tbytes\tblocks\tsum\tstatus\n")
        for r in rows:
            f.write("\t".join(map(str, r)) + "\n")
    print(f"Wrote {len(rows)} verification records to {p}", flush=True)


def do_regime(r_start: int, r_end: int):
    p = RES_DIR / "regime_observations.tsv"
    header = (
        "round\tmode\tworkers\tarm\tinner_wall_ms\tproc_wall_ms\t"
        "ru_utime_ms\tru_stime_ms\tru_cpu_ms\tuticks\tsticks\t"
        "ru_maxrss_kb\thwm_kb\tru_minflt\tru_nvcsw\tru_nivcsw\t"
        "bytes\tblocks\tsum\topen_blks\ttours\tvisits\tflat_fb\n"
    )
    if r_start == 1 or not p.exists():
        p.write_text(header)

    for rnd in range(r_start, r_end + 1):
        for w in WORKERS:
            for mode in MODES:
                exe = exe_for(mode, traced=False)
                shift = (rnd - 1 + w + (1 if mode == "FT" else 0)) % len(ARMS)
                order = ARMS[shift:] + ARMS[:shift]
                if rnd % 2 == 0:
                    order = list(reversed(order))
                for arm in order:
                    out, ru = run_child_rusage([exe, "time", mode, WIKIDATA, "4", arm, str(w)])
                    kv = parse_kv(out)
                    assert int(kv["bytes"]) == EXPECTED_BYTES_X4
                    assert int(kv["blocks"]) == EXPECTED_BLOCKS_X4
                    assert int(kv["sum"]) == EXPECTED_FOLD_X4
                    assert int(kv["flat_fb"]) == 0
                    row = [
                        rnd, mode, w, arm,
                        kv["wall_ms"], f"{ru['wall_ms']:.3f}",
                        f"{ru['ru_utime_ms']:.3f}", f"{ru['ru_stime_ms']:.3f}", f"{ru['ru_cpu_ms']:.3f}",
                        kv["uticks"], kv["sticks"],
                        ru["ru_maxrss_kb"], kv["hwm_kb"], ru["ru_minflt"], ru["ru_nvcsw"], ru["ru_nivcsw"],
                        kv["bytes"], kv["blocks"], kv["sum"],
                        kv["open_blks"], kv["tours"], kv["visits"], kv["flat_fb"],
                    ]
                    with p.open("a") as f:
                        f.write("\t".join(map(str, row)) + "\n")
        print(f"Completed regime round {rnd}/{r_end}", flush=True)


def do_guards(r_start: int, r_end: int):
    p = RES_DIR / "guard_observations.tsv"
    header = (
        "round\tcorpus\tmode\tworkers\tarm\tinner_wall_ms\tproc_wall_ms\t"
        "ru_utime_ms\tru_stime_ms\tru_cpu_ms\tru_maxrss_kb\tru_minflt\t"
        "bytes\tblocks\tsum\n"
    )
    if r_start == 1 or not p.exists():
        p.write_text(header)

    for rnd in range(r_start, r_end + 1):
        for g in ["text", "random", "runs", "records"]:
            gp = GEN_DIR / f"{g}.bz2"
            copies = 4 if g in ("text", "runs") else 2
            for mode in MODES:
                exe = exe_for(mode, traced=False)
                shift = (rnd - 1 + (1 if mode == "FT" else 0)) % len(GUARD_ARMS)
                order = GUARD_ARMS[shift:] + GUARD_ARMS[:shift]
                for arm in order:
                    out, ru = run_child_rusage([exe, "time", mode, gp, str(copies), arm, "3"])
                    kv = parse_kv(out)
                    row = [
                        rnd, g, mode, 3, arm,
                        kv["wall_ms"], f"{ru['wall_ms']:.3f}",
                        f"{ru['ru_utime_ms']:.3f}", f"{ru['ru_stime_ms']:.3f}", f"{ru['ru_cpu_ms']:.3f}",
                        ru["ru_maxrss_kb"], ru["ru_minflt"],
                        kv["bytes"], kv["blocks"], kv["sum"],
                    ]
                    with p.open("a") as f:
                        f.write("\t".join(map(str, row)) + "\n")
        print(f"Completed guard round {rnd}/{r_end}", flush=True)


def do_trace(r_start: int, r_end: int):
    p = RES_DIR / "trace_attribution.tsv"
    header = (
        "round\tmode\tworkers\tarm\tinner_wall_ms\tru_cpu_ms\tru_stime_ms\tru_maxrss_kb\tru_minflt\t"
        "jobs\trunts\thelped\twakes\tmax_sym_cap\t"
        "scan_work_ms\tscan_wait_ms\twork_dec_ms\twork_wait_ms\t"
        "caller_wait_ms\tcaller_runt_ms\tcaller_help_ms\t"
        "sc_exec_ms\tsc_delay_ms\tsc_nvcsw\t"
        "wk_exec_ms\twk_delay_ms\twk_nvcsw\t"
        "cl_exec_ms\tcl_delay_ms\tcl_nvcsw\n"
    )
    if r_start == 1 or not p.exists():
        p.write_text(header)

    for rnd in range(r_start, r_end + 1):
        for w in WORKERS:
            for mode in MODES:
                exe = exe_for(mode, traced=True)
                shift = (rnd - 1 + w) % len(ARMS)
                order = ARMS[shift:] + ARMS[:shift]
                for arm in order:
                    out, ru = run_child_rusage([exe, "time", mode, WIKIDATA, "4", arm, str(w)])
                    kv = parse_kv(out)
                    assert int(kv["bytes"]) == EXPECTED_BYTES_X4
                    assert int(kv["sum"]) == EXPECTED_FOLD_X4
                    row = [
                        rnd, mode, w, arm,
                        kv["wall_ms"], f"{ru['ru_cpu_ms']:.3f}", f"{ru['ru_stime_ms']:.3f}",
                        ru["ru_maxrss_kb"], ru["ru_minflt"],
                        kv["jobs"], kv["runts"], kv["helped"], kv["wakes"], kv["max_sym_cap"],
                        kv["scan_work_ms"], kv["scan_wait_ms"], kv["work_dec_ms"], kv["work_wait_ms"],
                        kv["caller_wait_ms"], kv["caller_runt_ms"], kv["caller_help_ms"],
                        kv["sc_exec_ms"], kv["sc_delay_ms"], kv["sc_nvcsw"],
                        kv["wk_exec_ms"], kv["wk_delay_ms"], kv["wk_nvcsw"],
                        kv["cl_exec_ms"], kv["cl_delay_ms"], kv["cl_nvcsw"],
                    ]
                    with p.open("a") as f:
                        f.write("\t".join(map(str, row)) + "\n")
        print(f"Completed trace round {rnd}/{r_end}", flush=True)


def main():
    cmd = sys.argv[1]
    if cmd == "verify":
        do_verify()
    elif cmd == "regime":
        do_regime(int(sys.argv[2]), int(sys.argv[3]))
    elif cmd == "guards":
        do_guards(int(sys.argv[2]), int(sys.argv[3]))
    elif cmd == "trace":
        do_trace(int(sys.argv[2]), int(sys.argv[3]))
    else:
        raise ValueError(cmd)


if __name__ == "__main__":
    main()
