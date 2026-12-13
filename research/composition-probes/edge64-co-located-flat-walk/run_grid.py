"""Exactness verification, structural census, Stage 1 seq screen, Stage 3 multi-route confirmation,
and diagnostic stage + per-thread schedstat runner for edge64-co-located-flat-walk."""

import hashlib
import json
import os
import random
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA = ROOT / "target" / "edge64-flat"
BIN = DATA / "bin"
RESULTS = HERE / "results"

BZ2 = DATA / "wikidata.bz2"
RAW = DATA / "wikidata.raw"
BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"

ALL_ARMS = ("U", "C", "FT", "CF", "CF_SD", "E64_4", "E64_QD4", "E64_QD8")
ALL_ROUTES = ("seq", "bz_w1", "bz_w2", "bz_w3", "pool_w1", "pool_w2", "pool_w3")

TIMED_HEADER = (
    "round\tslot\tmode\troute\twall_ms\tproc_cpu_ms\tcpu_ticks\tmain_run_ns\thwm_kib\tminflt\t"
    "vcsw\tnivcsw\tbytes\tblocks\tfold\tworkers\tlazy\twindow\t"
    "calls\tcompact_used\tflat_used\tflat_overflows\te64_used\ttours\tlanes_used\tfallback_walk\t"
    "visits\tpeak_tour_cap\tpeak_spelling_cap\tpeak_edges_cap\tpeak_edges64_cap\tpeak_inline_cap"
)

DIAG_HEADER = (
    "rep\tmode\troute\twall_ms\tproc_cpu_ms\tcpu_ticks\thwm_kib\tminflt\tvcsw\tnivcsw\t"
    "main_run_ns\tmain_wait_ns\tmain_slices\tscan_ns\tdecode_ns\t"
    "calls\tcompact_used\tflat_used\tflat_overflows\te64_used\ttours\tlanes_used\tfallback_walk\t"
    "visits\tpeak_tour_cap\tpeak_spelling_cap\tpeak_edges_cap\tpeak_edges64_cap\tpeak_inline_cap\t"
    "construct_ns\tinduce_ns\twire_ns\twalk_ns\t"
    "scanner_run_ns\tscanner_wait_ns\tscanner_slices\t"
    "worker_run_ns\tworker_wait_ns\tworker_slices\t"
    "magic_run_ns\tmagic_wait_ns\tmagic_slices\t"
    "v1\tv2_5\tv6_16\tvlong\tb1\tb2_5\tb6_16\tblong\t"
    "max_codes\tsum_codes\tmax_inline6\tsum_inline6\tmax_spelling\tsum_spelling\t"
    "long_rules\tshort_joins"
)


def sha256_file(p: Path) -> str:
    """Return lowercase hex SHA-256 digest of `p`."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def verify_inputs() -> None:
    """Verify pinned Wikidata compressed and reference raw files."""
    assert BZ2.exists() and sha256_file(BZ2) == BZ2_SHA, f"wikidata.bz2 SHA mismatch at {BZ2}"
    assert RAW.exists() and sha256_file(RAW) == RAW_SHA, f"wikidata.raw SHA mismatch at {RAW}"


def run_child(
    binary: Path, mode: str, route: str, copies: int, verify: Path | None = None
) -> tuple[str, float]:
    """Run one child observation and return `(stdout_line, proc_cpu_ms_via_wait4)`."""
    cmd = [str(binary), mode, route, str(BZ2), str(copies)]
    if verify is not None:
        cmd.append(str(verify))
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    assert proc.stdout is not None and proc.stderr is not None
    out = proc.stdout.read().strip()
    err = proc.stderr.read().strip()
    _, status, rusage = os.wait4(proc.pid, 0)
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"cmd failed ({status}): {cmd}\nstderr: {err}\nstdout: {out}")
    cpu_ms = (rusage.ru_utime + rusage.ru_stime) * 1000.0
    return out, cpu_ms


def run_exact(arms: tuple[str, ...], routes: tuple[str, ...]) -> None:
    """Run test_edge and full byte-for-byte Wikidata x4 parity across arms x routes."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    print("=== 1. Running test_edge ===", flush=True)
    edge_out = subprocess.check_output([str(BIN / "test_edge")], text=True, timeout=240).strip()
    print(edge_out, flush=True)

    print(
        f"=== 2. Running full-byte Wikidata x4 parity ({len(arms)} arms x {len(routes)} routes) ===",
        flush=True,
    )
    rows = []
    for route in routes:
        for arm in arms:
            b = BIN / ("stock" if arm == "U" else "edge64")
            line, cpu_ms = run_child(b, arm, route, 4, RAW)
            parts = line.split("\t")
            assert len(parts) == 29, f"unexpected cols {len(parts)}: {line}"
            calls = int(parts[15])
            compact_used = int(parts[16])
            flat_used = int(parts[17])
            flat_ov = int(parts[18])
            e64_used = int(parts[19])
            tours = int(parts[20])
            lanes_used = int(parts[21])
            fallback = int(parts[22])
            if arm == "U":
                assert calls == 0
            elif arm == "C":
                assert (calls, compact_used, flat_used, e64_used, tours, lanes_used, fallback) == (
                    932,
                    0,
                    0,
                    0,
                    0,
                    932,
                    0,
                ), parts
            elif arm == "FT":
                assert (calls, flat_used, flat_ov, tours, lanes_used, fallback) == (
                    932,
                    932,
                    0,
                    932,
                    0,
                    0,
                ), parts
            elif arm in ("CF", "CF_SD"):
                assert (calls, compact_used, e64_used, lanes_used, fallback) == (
                    932,
                    932,
                    0,
                    932,
                    0,
                ), parts
            else:
                assert (calls, compact_used, e64_used, lanes_used, fallback) == (
                    932,
                    932,
                    932,
                    0,
                    0,
                ), parts
            rows.append(f"{arm}\t{route}\t{cpu_ms:.3f}\t{line}")
            print(
                f"  OK {route:7s} {arm:7s} cpu={cpu_ms:7.1f}ms hwm={int(parts[5]):>6d}KiB "
                f"e64={e64_used} compact={compact_used} tour={tours} lanes={lanes_used}",
                flush=True,
            )

    (RESULTS / "verify_wikidata_x4.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    (RESULTS / "exact.json").write_text(
        json.dumps(
            {
                "test_edge": edge_out,
                "wikidata_bz2_sha256": BZ2_SHA,
                "wikidata_raw_sha256": RAW_SHA,
                "verified_pairs": len(rows),
                "arms": list(arms),
                "routes": list(routes),
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )


def run_timed(
    out_tsv: Path,
    arms: tuple[str, ...],
    routes: tuple[str, ...],
    rounds: int,
    seed: int = 20261212,
    copies: int = 4,
) -> None:
    """Run randomized balanced rounds writing appended TSV rows with wait4 CPU."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    if not out_tsv.exists():
        out_tsv.write_text(TIMED_HEADER + "\n", encoding="utf-8")
    rng = random.Random(seed)
    for r in range(1, rounds + 1):
        slots = [(a, rt) for a in arms for rt in routes]
        rng.shuffle(slots)
        for s_idx, (arm, rt) in enumerate(slots, 1):
            b = BIN / ("stock" if arm == "U" else "edge64")
            line, cpu_ms = run_child(b, arm, rt, copies, None)
            parts = line.split("\t")
            # Insert proc_cpu_ms right after wall_ms (index 2)
            row = (
                f"{r}\t{s_idx}\t{parts[0]}\t{parts[1]}\t{parts[2]}\t{cpu_ms:.3f}\t"
                + "\t".join(parts[3:])
            )
            with out_tsv.open("a", encoding="utf-8") as f:
                f.write(row + "\n")
            print(
                f"R{r:02d}/{rounds} [{s_idx:02d}/{len(slots)}] {rt:9s} {arm:7s} "
                f"cpu={cpu_ms:7.1f}ms wall={float(parts[2]):7.1f}ms ticks={parts[3]} "
                f"hwm={parts[5]}KiB",
                flush=True,
            )


def run_diag(
    out_tsv: Path,
    arms: tuple[str, ...],
    routes: tuple[str, ...],
    reps: int,
    copies: int = 4,
) -> None:
    """Run diagnostic stage + census + per-thread schedstat dissection."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    if not out_tsv.exists():
        out_tsv.write_text(DIAG_HEADER + "\n", encoding="utf-8")
    for rep in range(1, reps + 1):
        for rt in routes:
            for arm in arms:
                line, cpu_ms = run_child(BIN / "diag", arm, rt, copies, None)
                parts = line.split("\t")
                assert parts[0] == "DIAG", parts[:5]
                row = (
                    f"{rep}\t{parts[1]}\t{parts[2]}\t{parts[3]}\t{cpu_ms:.3f}\t"
                    + "\t".join(parts[4:])
                )
                with out_tsv.open("a", encoding="utf-8") as f:
                    f.write(row + "\n")
                print(
                    f"DIAG r{rep}/{reps} {rt:7s} {arm:7s} cpu={cpu_ms:7.1f}ms "
                    f"wall={float(parts[3]):7.1f}ms induce={int(parts[29])/1e6:6.1f}ms "
                    f"wire={int(parts[30])/1e6:5.1f}ms walk={int(parts[31])/1e6:6.1f}ms "
                    f"hwm={parts[5]}KiB",
                    flush=True,
                )


def main() -> None:
    verify_inputs()
    cmd = sys.argv[1]
    if cmd == "--exact":
        arms = tuple(sys.argv[2].split(",")) if len(sys.argv) > 2 else ALL_ARMS
        routes = tuple(sys.argv[3].split(",")) if len(sys.argv) > 3 else ALL_ROUTES
        run_exact(arms, routes)
    elif cmd == "--screen":
        rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 5
        arms = tuple(sys.argv[3].split(",")) if len(sys.argv) > 3 else ALL_ARMS
        run_timed(RESULTS / "stage1_screen_seq.tsv", arms, ("seq",), rounds, seed=202612121)
    elif cmd == "--diag":
        reps = int(sys.argv[2]) if len(sys.argv) > 2 else 3
        arms = (
            tuple(sys.argv[3].split(","))
            if len(sys.argv) > 3
            else ("C", "FT", "CF", "CF_SD", "E64_4", "E64_QD4", "E64_QD8")
        )
        routes = tuple(sys.argv[4].split(",")) if len(sys.argv) > 4 else ("seq",)
        out_name = sys.argv[5] if len(sys.argv) > 5 else "diag_seq.tsv"
        run_diag(RESULTS / out_name, arms, routes, reps)
    elif cmd == "--confirm":
        rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 7
        arms = tuple(sys.argv[3].split(","))
        routes = tuple(sys.argv[4].split(",")) if len(sys.argv) > 4 else ALL_ROUTES
        out_name = sys.argv[5] if len(sys.argv) > 5 else "stage3_confirm.tsv"
        run_timed(RESULTS / out_name, arms, routes, rounds, seed=202612123)
    elif cmd == "--w8":
        rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 3
        arms = tuple(sys.argv[3].split(","))
        run_timed(
            RESULTS / "stage3_bz_w8.tsv",
            arms,
            ("bz_w8_s16", "bz_w8_s32"),
            rounds,
            seed=202612128,
        )
    else:
        raise SystemExit(f"unknown command: {cmd}")


if __name__ == "__main__":
    main()
