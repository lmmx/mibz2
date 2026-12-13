"""Run exactness verification, 9-arm screen, 8W RSS audit, 7-route confirmation, and stage dissection."""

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
DATA_DIR = ROOT / "target" / "frontier-drain"
BIN = DATA_DIR / "bin"
RESULTS = HERE / "results"

BZ2 = DATA_DIR / "wikidata.bz2"
RAW = DATA_DIR / "wikidata.raw"
BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
EXPECT_BYTES_X4 = 838_800_784
EXPECT_BLOCKS_X4 = 1_724
EXPECT_FOLD_X4 = 2207528678264994632

ALL_ARMS = (
    "U",
    "C",
    "FT",
    "FD_64",
    "FD_128",
    "FD_SF",
    "FD_AM",
    "FD_SF_AF",
    "FD_AM_AF",
)
SCREEN_ROUTES = ("seq", "bz_w2", "pool_w2")
CONFIRM_ROUTES = ("seq", "bz_w1", "bz_w2", "bz_w3", "pool_w1", "pool_w2", "pool_w3")
RSS8_ROUTES = ("bz_w8", "pool_w8")

TIMED_HEADER = (
    "round\tslot\tmode\troute\twall_ms\tproc_cpu_ms\tcpu_ticks\tmain_run_ns\thwm_kib\tminflt\tvcsw\tnivcsw\t"
    "bytes\tblocks\tfold\t"
    "calls\tflat_used\tflat_overflows\ttours\tfused_blocks\tvisits\t"
    "peak_tour_cap\tpeak_spelling_cap\tpeak_edges_cap\tpeak_shared_cap\tpeak_fused_cap\t"
    "lanes_used\tfallback_walk\tdrains\tdirect_reliefs\t"
    "long_total\tlong_dedup_hits\tmonoid_hits\tmonoid_misses\tclean_stripes\tdirty_stripes"
)

DIAG_HEADER = (
    "rep\tmode\troute\twall_ms\tproc_cpu_ms\tcpu_ticks\tmain_run_ns\thwm_kib\tminflt\tvcsw\tnivcsw\t"
    "scan_ns\tdecode_ns\t"
    "calls\tflat_used\tflat_overflows\ttours\tfused_blocks\tvisits\t"
    "peak_tour_cap\tpeak_spelling_cap\tpeak_edges_cap\tpeak_shared_cap\tpeak_fused_cap\t"
    "lanes_used\tfallback_walk\tdrains\tdirect_reliefs\t"
    "long_total\tlong_dedup_hits\tmonoid_hits\tmonoid_misses\tclean_stripes\tdirty_stripes\t"
    "construct_ns\tinduce_ns\twire_ns\twalk_ns\trle_ns\t"
    "max_codes\tsum_codes\tmax_spelling_used\tsum_spelling_used"
)


def sha256_file(p: Path) -> str:
    """Return lowercase hex SHA-256 of file `p`."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def verify_inputs() -> None:
    """Assert pinned Wikidata compressed and raw reference SHA-256 digests."""
    assert BZ2.exists() and sha256_file(BZ2) == BZ2_SHA, "wikidata.bz2 SHA mismatch"
    assert RAW.exists() and sha256_file(RAW) == RAW_SHA, "wikidata.raw SHA mismatch"


def run_child_with_rusage(cmd: list[str], timeout: int = 240) -> tuple[str, float]:
    """Run one child process and return `(stdout_line, proc_cpu_ms)` via `os.wait4`."""
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, ru = os.wait4(proc.pid, 0)
    out = proc.stdout.read().strip() if proc.stdout else ""
    err = proc.stderr.read().strip() if proc.stderr else ""
    if proc.stdout:
        proc.stdout.close()
    if proc.stderr:
        proc.stderr.close()
    if status != 0:
        raise RuntimeError(f"cmd failed ({status}): {' '.join(cmd)}\nstdout: {out}\nstderr: {err}")
    proc_cpu_ms = (ru.ru_utime + ru.ru_stime) * 1000.0
    return out, proc_cpu_ms


def bin_for(mode: str, diag: bool = False) -> Path:
    """Select stock vs probe/diag binary for `mode`."""
    if mode == "U":
        return BIN / "stock"
    return BIN / ("diag" if diag else "probe")


def run_exactness() -> None:
    """Run test_edge and full byte-for-byte Wikidata x4 verification across all 9 arms x 3 routes."""
    verify_inputs()
    RESULTS.mkdir(parents=True, exist_ok=True)
    print("=== 1. Running test_edge ===", flush=True)
    edge_out = subprocess.check_output([str(BIN / "test_edge")], text=True, timeout=240).strip()
    print(edge_out, flush=True)

    print("=== 2. Running full-byte Wikidata x4 parity across 9 arms x 3 routes ===", flush=True)
    rows = []
    for route in SCREEN_ROUTES:
        for arm in ALL_ARMS:
            cmd = [str(bin_for(arm)), arm, route, str(BZ2), "4", str(RAW)]
            line, cpu_ms = run_child_with_rusage(cmd)
            parts = line.split("\t")
            assert parts[0] == "VERIFY_OK", f"bad verify line: {line}"
            assert int(parts[3]) == EXPECT_BYTES_X4, f"bytes mismatch: {line}"
            assert int(parts[4]) == EXPECT_BLOCKS_X4, f"blocks mismatch: {line}"
            assert int(parts[5]) == EXPECT_FOLD_X4, f"fold mismatch: {line}"
            if arm != "U":
                assert int(parts[6]) == 932, f"expected 932 Open calls: {line}"
                assert int(parts[8]) == 0, f"unexpected Flat overflow on Wikidata: {line}"
            if arm in ("FT", "FD_64", "FD_128", "FD_SF", "FD_AM", "FD_SF_AF", "FD_AM_AF"):
                assert int(parts[9]) == 932, f"expected 932 tours: {line}"
                assert int(parts[11]) == 106_270_324, f"expected 106270324 visits: {line}"
            if arm in ("FD_SF", "FD_AM", "FD_SF_AF", "FD_AM_AF"):
                assert int(parts[10]) == 932, f"expected 932 fused blocks: {line}"
            rows.append(f"{line}\t{cpu_ms:.2f}")
            print(f"  OK {arm:9s} {route:7s} cpu={cpu_ms:.1f}ms tour_cap={parts[12]} spell_cap={parts[13]} shared_cap={parts[14]} drains={parts[15]} reliefs={parts[16]}", flush=True)

    (RESULTS / "verify.tsv").write_text(
        "status\tmode\troute\tbytes\tblocks\tfold\tcalls\tflat_used\tflat_overflows\t"
        "tours\tfused_blocks\tvisits\tpeak_tour_cap\tpeak_spelling_cap\tpeak_shared_cap\t"
        "drains\tdirect_reliefs\tproc_cpu_ms\n"
        + "\n".join(rows)
        + "\n",
        encoding="utf-8",
    )
    (RESULTS / "exact.json").write_text(
        json.dumps(
            {
                "bz2_sha256": BZ2_SHA,
                "raw_sha256": RAW_SHA,
                "test_edge": edge_out,
                "verified_pairs": len(rows),
                "bytes_per_pass": EXPECT_BYTES_X4,
                "blocks_per_pass": EXPECT_BLOCKS_X4,
                "fold": EXPECT_FOLD_X4,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    print("EXACTNESS_ALL_PASS", flush=True)


def run_timed_grid(
    out_path: Path,
    arms: tuple[str, ...],
    routes: tuple[str, ...],
    rounds: int,
    seed: int,
) -> None:
    """Run a balanced randomized paired grid and append rows to `out_path`."""
    verify_inputs()
    RESULTS.mkdir(parents=True, exist_ok=True)
    if not out_path.exists():
        out_path.write_text(TIMED_HEADER + "\n", encoding="utf-8")

    rng = random.Random(seed)
    for r in range(1, rounds + 1):
        for route in routes:
            order = list(arms)
            rng.shuffle(order)
            for slot, arm in enumerate(order, 1):
                cmd = [str(bin_for(arm)), arm, route, str(BZ2), "4"]
                line, proc_cpu_ms = run_child_with_rusage(cmd)
                cols = line.split("\t")
                # cols: mode, route, wall_ms, cpu_ticks, main_run_ns, hwm_kib, minflt, vcsw, nivcsw, bytes, blocks, fold, st[0..21]
                assert int(cols[9]) == EXPECT_BYTES_X4
                assert int(cols[10]) == EXPECT_BLOCKS_X4
                assert int(cols[11]) == EXPECT_FOLD_X4
                row = "\t".join(
                    [str(r), str(slot), cols[0], cols[1], cols[2], f"{proc_cpu_ms:.3f}"]
                    + cols[3:]
                )
                with out_path.open("a", encoding="utf-8") as f:
                    f.write(row + "\n")
                print(
                    f"r={r}/{rounds} {route:7s} {arm:9s} wall={cols[2]}ms proc_cpu={proc_cpu_ms:.1f}ms ticks={cols[3]} rss={cols[5]}KiB",
                    flush=True,
                )


def run_diag(arms: tuple[str, ...], routes: tuple[str, ...], reps: int) -> None:
    """Run quiet diagnostic stage dissection."""
    verify_inputs()
    RESULTS.mkdir(parents=True, exist_ok=True)
    out_path = RESULTS / "diag.tsv"
    out_path.write_text(DIAG_HEADER + "\n", encoding="utf-8")
    for rep in range(1, reps + 1):
        for route in routes:
            for arm in arms:
                if arm == "U":
                    continue
                cmd = [str(bin_for(arm, diag=True)), arm, route, str(BZ2), "4"]
                line, proc_cpu_ms = run_child_with_rusage(cmd)
                cols = line.split("\t")
                row = "\t".join(
                    [str(rep), cols[0], cols[1], cols[2], f"{proc_cpu_ms:.3f}"] + cols[3:]
                )
                with out_path.open("a", encoding="utf-8") as f:
                    f.write(row + "\n")
                print(
                    f"diag rep={rep}/{reps} {route:7s} {arm:9s} wall={cols[2]}ms proc_cpu={proc_cpu_ms:.1f}ms",
                    flush=True,
                )


def main() -> None:
    """Dispatch CLI subcommands."""
    if len(sys.argv) < 2:
        print("usage: run_grid.py [--exact | --screen N | --rss8 N | --confirm ARMS N | --diag ARMS N]")
        sys.exit(2)
    cmd = sys.argv[1]
    t0 = time.monotonic()
    if cmd == "--exact":
        run_exactness()
    elif cmd == "--screen":
        rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 5
        run_timed_grid(RESULTS / "stage1_screen.tsv", ALL_ARMS, SCREEN_ROUTES, rounds, seed=20261212)
    elif cmd == "--rss8":
        rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 3
        run_timed_grid(RESULTS / "rss_w8.tsv", ALL_ARMS, RSS8_ROUTES, rounds, seed=20261288)
    elif cmd == "--confirm":
        arms = tuple(sys.argv[2].split(","))
        rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 5
        run_timed_grid(RESULTS / "stage2_confirm.tsv", arms, CONFIRM_ROUTES, rounds, seed=20261299)
    elif cmd == "--diag":
        arms = tuple(sys.argv[2].split(","))
        reps = int(sys.argv[3]) if len(sys.argv) > 3 else 3
        run_diag(arms, SCREEN_ROUTES, reps)
    else:
        raise ValueError(f"unknown subcommand: {cmd}")
    print(f"DONE {cmd} in {time.monotonic() - t0:.1f}s", flush=True)


if __name__ == "__main__":
    main()
