"""Exactness verification, Stage 0 parameter/stage screen, and Stage 1 multi-route factorial runner."""

import argparse
import hashlib
import json
import os
import random
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA_DIR = ROOT / "target" / "cp-tour"
BIN = DATA_DIR / "bin"
RESULTS = HERE / "results"
BZ2 = DATA_DIR / "wikidata.bz2"
RAW = DATA_DIR / "wikidata.raw"

BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def run_timed(binary: Path, args: list[str]) -> tuple[str, float]:
    """Run a child process and return (stdout_line, wait4_cpu_ms)."""
    proc = subprocess.Popen(
        [str(binary), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    out, err = proc.communicate()
    # Use rusage of children delta via resource.getrusage? Better: os.wait4 directly!
    if proc.returncode != 0:
        raise RuntimeError(f"{binary.name} {args} failed ({proc.returncode}): {err}")
    return out.strip(), 0.0


def run_wait4(binary: Path, args: list[str]) -> tuple[str, float, float]:
    """Run a child process with os.wait4 to capture exact user+sys CPU ms."""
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
        os.execv(str(binary), [str(binary), *args])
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
    _, status, rusage = os.wait4(pid, 0)
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        err_txt = b"".join(err_chunks).decode("utf-8", errors="replace")
        raise RuntimeError(f"{binary.name} {args} failed (status={status}): {err_txt}")
    user_ms = rusage.ru_utime * 1000.0
    sys_ms = rusage.ru_stime * 1000.0
    stdout = b"".join(out_chunks).decode("utf-8").strip()
    return stdout, user_ms, sys_ms


def binary_for(arm: str, diag: bool = False) -> Path:
    if arm == "U":
        return BIN / "stock"
    return BIN / ("diag" if diag else "overlay")


def run_exact() -> None:
    RESULTS.mkdir(parents=True, exist_ok=True)
    assert BZ2.exists() and sha256_file(BZ2) == BZ2_SHA, "wikidata.bz2 SHA mismatch"
    assert RAW.exists() and sha256_file(RAW) == RAW_SHA, "wikidata.raw SHA mismatch"

    print("=== Running test_edge (valid + malformed parity) ===", flush=True)
    out, _, _ = run_wait4(BIN / "test_edge", [])
    print(out, flush=True)

    arms = [
        "U",
        "C",
        "F",
        "T",
        "FT",
        "SD0",
        "SD1",
        "T_SD0",
        "T_SD1",
        "CP_64_8_64",
        "CP_64_12_64",
        "CP_64_12_128",
        "CP_96_12_32",
        "CP_64_8_32",
        "CP_32_8_64",
        "CP_F",
        "CP_SD0",
        "CP_SD1",
    ]
    rows = [
        "arm\troute\tbytes\tblocks\tsum\tcalls\tflat_used\tflat_ovf\ttours\tvisits\t"
        "peak_tour_cap\tpeak_spell_cap\tpeak_edges_cap\tpeak_inline_cap\tlanes_used\tfallback_used"
    ]
    print("=== Verifying byte-exact pinned Wikidata x1 across all 18 arms (seq) + key arms (bz_w2, pool_w2) ===", flush=True)
    for arm in arms:
        routes = ["seq", "bz_w2", "pool_w2"] if arm in ("U", "C", "T", "SD0", "SD1", "CP_64_12_64", "CP_64_12_128", "CP_96_12_32", "CP_SD0", "CP_F") else ["seq"]
        for route in routes:
            line, u_ms, s_ms = run_wait4(
                binary_for(arm),
                [arm, route, str(BZ2), "1", str(RAW)],
            )
            parts = line.split("\t")
            assert parts[0] == "OBS", line
            # OBS mode route wall ticks hwm minflt vcsw nivcsw run wait slices bytes blocks sum st[0..11]
            tail = parts[12:]
            rows.append("\t".join([arm, route, *tail]))
            print(
                f"  EXACT {arm:14s} {route:7s} calls={tail[3]} tours={tail[6]} visits={tail[7]} "
                f"tour_cap={int(tail[8])//1024}KiB spell_cap={int(tail[9])//1024}KiB "
                f"inline_cap={int(tail[11])//1024}KiB cpu={u_ms+s_ms:.1f}ms",
                flush=True,
            )

    (RESULTS / "verify_wikidata.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    (RESULTS / "exact.json").write_text(
        json.dumps(
            {
                "test_edge": out,
                "wikidata_bz2_sha256": BZ2_SHA,
                "wikidata_raw_sha256": RAW_SHA,
                "verified_checks": len(rows) - 1,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    print(f"EXACTNESS GATE PASSED ({len(rows)-1} full Wikidata decodes + test_edge).", flush=True)


def run_stage0(rounds: int, diag_reps: int) -> None:
    RESULTS.mkdir(parents=True, exist_ok=True)
    arms = [
        "U",
        "C",
        "F",
        "T",
        "FT",
        "SD0",
        "SD1",
        "T_SD0",
        "T_SD1",
        "CP_64_8_64",
        "CP_64_12_64",
        "CP_64_12_128",
        "CP_96_12_32",
        "CP_64_8_32",
        "CP_32_8_64",
        "CP_F",
        "CP_SD0",
        "CP_SD1",
    ]
    hdr = (
        "round\tarm\troute\twall_ms\tproc_cpu_ms\tuser_ms\tsys_ms\tticks\thwm_kib\tminflt\t"
        "main_run_ms\tmain_wait_ms\tpeak_tour_cap\tpeak_spell_cap\tpeak_inline_cap\ttours\tlanes"
    )
    obs_rows = [hdr]
    rng = random.Random(2026121201)
    print(f"=== Stage 0: seq x4 ({rounds} balanced rounds, {len(arms)} arms) ===", flush=True)
    for r in range(1, rounds + 1):
        order = arms[:]
        rng.shuffle(order)
        for arm in order:
            line, u_ms, s_ms = run_wait4(binary_for(arm), [arm, "seq", str(BZ2), "4"])
            p = line.split("\t")
            wall_ms = float(p[3])
            ticks = int(p[4])
            hwm = int(p[5])
            minflt = int(p[6])
            run_ms = int(p[9]) / 1e6
            wait_ms = int(p[10]) / 1e6
            tours = int(p[18])
            tour_cap = int(p[20])
            spell_cap = int(p[21])
            inline_cap = int(p[23])
            lanes = int(p[24])
            obs_rows.append(
                f"{r}\t{arm}\tseq\t{wall_ms:.3f}\t{u_ms+s_ms:.3f}\t{u_ms:.3f}\t{s_ms:.3f}\t"
                f"{ticks}\t{hwm}\t{minflt}\t{run_ms:.3f}\t{wait_ms:.3f}\t"
                f"{tour_cap}\t{spell_cap}\t{inline_cap}\t{tours}\t{lanes}"
            )
        print(f"  completed round {r}/{rounds}", flush=True)

    (RESULTS / "stage0_seq.tsv").write_text("\n".join(obs_rows) + "\n", encoding="utf-8")

    # Quick summary print
    by_arm: dict[str, list[tuple[float, float, int, int, int, int]]] = {}
    for row in obs_rows[1:]:
        f = row.split("\t")
        by_arm.setdefault(f[1], []).append(
            (float(f[10]), float(f[4]), int(f[8]), int(f[12]), int(f[13]), int(f[14]))
        )
    c_runs = [x[0] for x in by_arm["C"]]
    u_runs = [x[0] for x in by_arm["U"]]
    c_cpus = [x[1] for x in by_arm["C"]]
    print("\n--- Stage 0 Summary (seq x4, paired medians) ---", flush=True)
    print(f"{'Arm':14s} {'run_ms':>8s} {'run/C':>7s} {'run/U':>7s} {'cpu/C':>7s} {'RSS_KiB':>8s} {'tourK':>6s} {'splK':>5s} {'inlK':>5s}")
    for arm in arms:
        vals = by_arm[arm]
        med_run = statistics.median([x[0] for x in vals])
        rat_c = statistics.median([vals[i][0] / c_runs[i] for i in range(rounds)])
        rat_u = statistics.median([vals[i][0] / u_runs[i] for i in range(rounds)])
        cpu_c = statistics.median([vals[i][1] / c_cpus[i] for i in range(rounds)])
        rss = int(statistics.median([x[2] for x in vals]))
        tcap = max(x[3] for x in vals) // 1024
        scap = max(x[4] for x in vals) // 1024
        icap = max(x[5] for x in vals) // 1024
        print(f"{arm:14s} {med_run:8.1f} {rat_c:7.4f} {rat_u:7.4f} {cpu_c:7.4f} {rss:8d} {tcap:6d} {scap:5d} {icap:5d}")

    # Stage dissection with diag binary
    diag_arms = ["C", "F", "T", "FT", "SD0", "SD1", "CP_64_8_64", "CP_64_12_64", "CP_64_12_128", "CP_96_12_32", "CP_F", "CP_SD0", "CP_SD1"]
    dhdr = (
        "rep\tarm\twall_ms\tmain_run_ms\tscan_ms\tpass1_ms\tinduce_ms\twire_ms\twalk_ms\t"
        "passa_ms\tpassb_ms\tmax_codes\tmean_codes\tmax_spell_b\tmean_spell_b\tmean_cp\tmax_cp\thwm_kib"
    )
    drows = [dhdr]
    print(f"\n=== Stage 0 Dissection ({diag_reps} reps, seq x4) ===", flush=True)
    for rep in range(1, diag_reps + 1):
        for arm in diag_arms:
            line, _, _ = run_wait4(binary_for(arm, diag=True), [arm, "seq", str(BZ2), "4"])
            p = line.split("\t")
            assert p[0] == "DIAG", line
            wall_ms = float(p[3])
            hwm = int(p[5])
            main_run_ms = int(p[9]) / 1e6
            scan_ms = int(p[12]) / 1e6
            construct_ms = int(p[14]) / 1e6
            induce_ms = int(p[15]) / 1e6
            wire_ms = int(p[16]) / 1e6
            walk_ms = int(p[17]) / 1e6
            passa_ms = int(p[18]) / 1e6
            passb_ms = int(p[19]) / 1e6
            pass1_ms = max(0.0, construct_ms - induce_ms - wire_ms)
            max_codes = int(p[26])
            sum_codes = int(p[27])
            max_spell = int(p[28])
            sum_spell = int(p[29])
            sum_cp = int(p[30])
            max_cp = int(p[31])
            calls = max(1, int(p[32]))
            drows.append(
                f"{rep}\t{arm}\t{wall_ms:.2f}\t{main_run_ms:.2f}\t{scan_ms:.2f}\t{pass1_ms:.2f}\t"
                f"{induce_ms:.2f}\t{wire_ms:.2f}\t{walk_ms:.2f}\t{passa_ms:.2f}\t{passb_ms:.2f}\t"
                f"{max_codes}\t{sum_codes/calls:.1f}\t{max_spell}\t{sum_spell/calls:.1f}\t"
                f"{sum_cp/calls:.1f}\t{max_cp}\t{hwm}"
            )
        print(f"  completed diag rep {rep}/{diag_reps}", flush=True)
    (RESULTS / "stage0_diag.tsv").write_text("\n".join(drows) + "\n", encoding="utf-8")


def run_stage1(arms: list[str], rounds: int) -> None:
    RESULTS.mkdir(parents=True, exist_ok=True)
    routes = ["seq", "bz_w1", "bz_w2", "bz_w3", "pool_w1", "pool_w2", "pool_w3"]
    hdr = (
        "round\troute\tarm\twall_ms\tproc_cpu_ms\tuser_ms\tsys_ms\tticks\thwm_kib\tminflt\t"
        "main_run_ms\tmain_wait_ms\tpeak_tour_cap\tpeak_spell_cap\tpeak_inline_cap"
    )
    rows = [hdr]
    rng = random.Random(2026121202)
    print(f"=== Stage 1 Multi-Route Grid ({rounds} rounds x {len(routes)} routes x {len(arms)} arms) ===", flush=True)
    for r in range(1, rounds + 1):
        for route in routes:
            order = arms[:]
            rng.shuffle(order)
            for arm in order:
                line, u_ms, s_ms = run_wait4(binary_for(arm), [arm, route, str(BZ2), "4"])
                p = line.split("\t")
                rows.append(
                    f"{r}\t{route}\t{arm}\t{float(p[3]):.3f}\t{u_ms+s_ms:.3f}\t{u_ms:.3f}\t{s_ms:.3f}\t"
                    f"{int(p[4])}\t{int(p[5])}\t{int(p[6])}\t{int(p[9])/1e6:.3f}\t{int(p[10])/1e6:.3f}\t"
                    f"{int(p[20])}\t{int(p[21])}\t{int(p[23])}"
                )
        print(f"  completed stage1 round {r}/{rounds}", flush=True)
        (RESULTS / "stage1_grid.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--exact", action="store_true")
    ap.add_argument("--stage0", action="store_true")
    ap.add_argument("--stage1", action="store_true")
    ap.add_argument("--rounds", type=int, default=5)
    ap.add_argument("--diag-reps", type=int, default=3)
    ap.add_argument("--arms", type=str, default="U,C,T,FT,SD0,SD1,T_SD0,CP_64_12_64,CP_SD0,CP_F")
    args = ap.parse_args()
    if args.exact:
        run_exact()
    if args.stage0:
        run_stage0(args.rounds, args.diag_reps)
    if args.stage1:
        run_stage1(args.arms.split(","), args.rounds)


if __name__ == "__main__":
    main()
