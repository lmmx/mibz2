"""Run exactness verification, balanced 2x2 factorial timed grid, and diagnostic dissection."""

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
BIN = ROOT / "target" / "flat-tour" / "bin"
DATA_DIR = ROOT / "target" / "flat-tour"
RESULTS = HERE / "results"

BZ2 = DATA_DIR / "wikidata.bz2"
RAW = DATA_DIR / "wikidata.raw"
BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"

ARMS = ("U", "C", "F", "T", "FT")
DIAG_ARMS = ("C", "F", "T", "FT")
ROUTES = ("seq", "bz_w1", "bz_w2", "bz_w3", "pool_w1", "pool_w2", "pool_w3")

TIMED_HEADER = (
    "round\tslot\tmode\troute\twall_ms\tcpu_ticks\tmain_run_ns\thwm_kib\tminflt\tvcsw\tnivcsw\t"
    "bytes\tblocks\tfold\tworkers\tlazy\twindow\t"
    "calls\tflat_used\tflat_overflows\ttours\tvisits\t"
    "peak_tour_cap\tpeak_spelling_cap\tpeak_edges_cap\tpeak_inline_cap\tlanes_used\tfallback_walk"
)

DIAG_HEADER = (
    "rep\tmode\troute\twall_ms\tcpu_ticks\thwm_kib\tminflt\tvcsw\tnivcsw\t"
    "main_run_ns\tmain_wait_ns\tmain_slices\tscan_ns\tdecode_ns\t"
    "calls\tflat_used\tflat_overflows\ttours\tvisits\t"
    "peak_tour_cap\tpeak_spelling_cap\tpeak_edges_cap\tpeak_inline_cap\tlanes_used\tfallback_walk\t"
    "construct_ns\tinduce_ns\twire_ns\twalk_ns\t"
    "scanner_run_ns\tscanner_wait_ns\tscanner_slices\t"
    "worker_run_ns\tworker_wait_ns\tworker_slices\t"
    "magic_run_ns\tmagic_wait_ns\tmagic_slices\t"
    "max_codes\tsum_codes\tmax_spelling_used\tsum_spelling_used"
)


def sha256_file(p: Path) -> str:
    """Return lowercase hex SHA-256 of file `p`."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def run_one(binary: Path, mode: str, route: str, copies: int, verify: Path | None = None) -> str:
    """Execute one child observation and return its tab-separated output line."""
    cmd = [str(binary), mode, route, str(BZ2), str(copies)]
    if verify is not None:
        cmd.append(str(verify))
    out = subprocess.check_output(cmd, text=True, timeout=180).strip()
    return out


def verify_inputs() -> None:
    """Assert pinned Wikidata compressed and raw reference SHA-256 digests."""
    assert BZ2.exists() and sha256_file(BZ2) == BZ2_SHA, "wikidata.bz2 SHA mismatch"
    assert RAW.exists() and sha256_file(RAW) == RAW_SHA, "wikidata.raw SHA mismatch"


def run_exactness() -> dict:
    """Run edge/malformed suite and full-byte Wikidata x4 verification across 5 arms x 7 routes."""
    print("=== 1. Running test_edge ===", flush=True)
    edge_out = subprocess.check_output([str(BIN / "test_edge")], text=True, timeout=180).strip()
    print(edge_out, flush=True)

    print("=== 2. Running full-byte Wikidata x4 parity across 5 arms x 7 routes ===", flush=True)
    rows = []
    for route in ROUTES:
        for arm in ARMS:
            b = BIN / ("stock" if arm == "U" else "factorial")
            line = run_one(b, arm, route, 4, RAW)
            parts = line.split("\t")
            assert len(parts) == 26, f"unexpected cols {len(parts)}: {line}"
            # Verify engagement invariants
            calls = int(parts[15])
            flat_used = int(parts[16])
            flat_ov = int(parts[17])
            tours = int(parts[18])
            visits = int(parts[19])
            lanes_used = int(parts[24])
            if arm == "U":
                assert calls == 0
            elif arm == "C":
                assert (calls, flat_used, flat_ov, tours, visits, lanes_used) == (
                    932,
                    0,
                    0,
                    0,
                    0,
                    932,
                ), parts
            elif arm == "F":
                assert (calls, flat_used, flat_ov, tours, visits, lanes_used) == (
                    932,
                    932,
                    0,
                    0,
                    0,
                    932,
                ), parts
            elif arm == "T":
                assert (calls, flat_used, flat_ov, tours, visits, lanes_used) == (
                    932,
                    0,
                    0,
                    932,
                    106270324,
                    0,
                ), parts
            elif arm == "FT":
                assert (calls, flat_used, flat_ov, tours, visits, lanes_used) == (
                    932,
                    932,
                    0,
                    932,
                    106270324,
                    0,
                ), parts
            rows.append(line)
        print(f"  verified route {route}: 5/5 arms byte-exact", flush=True)

    RESULTS.mkdir(parents=True, exist_ok=True)
    (RESULTS / "verify_wikidata_x4.tsv").write_text(
        TIMED_HEADER.replace("round\tslot\t", "") + "\n" + "\n".join(rows) + "\n",
        encoding="utf-8",
    )
    return {"edge": edge_out, "verified_decodes": len(rows)}


def build_schedule(total_rounds: int) -> list[tuple[int, str, list[str]]]:
    """Generate the deterministic randomized route/arm schedule for `total_rounds`."""
    rng = random.Random(2026121212)
    sched = []
    for r in range(1, total_rounds + 1):
        routes = list(ROUTES)
        rng.shuffle(routes)
        for route in routes:
            arms = list(ARMS)
            rng.shuffle(arms)
            sched.append((r, route, arms))
    return sched


def run_timed_rounds(total_rounds: int, start_round: int, end_round: int) -> None:
    """Execute timed rounds `start_round..end_round` of the frozen `total_rounds` schedule."""
    print(
        f"=== Running timed rounds {start_round}..{end_round} of {total_rounds} "
        f"({len(ARMS)} arms x {len(ROUTES)} routes) ===",
        flush=True,
    )
    RESULTS.mkdir(parents=True, exist_ok=True)
    out_path = RESULTS / "observations.tsv"
    if start_round == 1 or not out_path.exists():
        out_path.write_text(TIMED_HEADER + "\n", encoding="utf-8")

    sched = build_schedule(total_rounds)
    t_start = time.monotonic()
    for r in range(start_round, end_round + 1):
        round_lines = []
        for rr, route, arms in sched:
            if rr != r:
                continue
            for slot, arm in enumerate(arms):
                b = BIN / ("stock" if arm == "U" else "factorial")
                line = run_one(b, arm, route, 4, None)
                round_lines.append(f"{r}\t{slot}\t{line}")
        with out_path.open("a", encoding="utf-8") as f:
            f.write("\n".join(round_lines) + "\n")
        elapsed = time.monotonic() - t_start
        print(f"  completed round {r}/{total_rounds} ({elapsed:.1f}s elapsed)", flush=True)


def run_diag(reps: int = 3) -> None:
    """Run the isolated diagnostic binary for stage and per-thread schedstat dissection."""
    print(
        f"=== Running {reps}-rep diagnostic stage & per-thread schedstat dissection ===", flush=True
    )
    RESULTS.mkdir(parents=True, exist_ok=True)
    out_path = RESULTS / "diag.tsv"
    lines = [DIAG_HEADER]
    for rep in range(1, reps + 1):
        for route in ROUTES:
            for arm in DIAG_ARMS:
                line = run_one(BIN / "diag", arm, route, 4, None)
                assert line.startswith("DIAG\t"), line
                lines.append(f"{rep}\t" + line[5:])
        out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
        print(f"  completed diag rep {rep}/{reps}", flush=True)


def record_host(exact_meta: dict, rounds: int, diag_reps: int) -> None:
    """Persist host, toolchain, git pin, and binary SHA-256 provenance to `results/host.json`."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    host = {
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "lscpu": subprocess.check_output(["lscpu"], text=True),
        "git_head": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
        ).strip(),
        "clk_tck": os.sysconf("SC_CLK_TCK"),
        "bz2_sha256": BZ2_SHA,
        "raw_sha256": RAW_SHA,
        "rounds": rounds,
        "diag_reps": diag_reps,
        "exact": exact_meta,
        "binaries": {b: sha256_file(BIN / b) for b in ("stock", "factorial", "diag", "test_edge")},
    }
    (RESULTS / "host.json").write_text(json.dumps(host, indent=2) + "\n", encoding="utf-8")


def main() -> None:
    """CLI entrypoint supporting full or phased (`--exact`, `--diag`, `--rounds`, `--host`) runs."""
    verify_inputs()
    args = sys.argv[1:]
    if not args:
        exact_meta = run_exactness()
        run_timed_rounds(7, 1, 7)
        run_diag(3)
        record_host(exact_meta, 7, 3)
        return
    cmd = args[0]
    if cmd == "--exact":
        exact_meta = run_exactness()
        (RESULTS / "exact.json").write_text(
            json.dumps(exact_meta, indent=2) + "\n", encoding="utf-8"
        )
    elif cmd == "--diag":
        reps = int(args[1]) if len(args) > 1 else 3
        run_diag(reps)
    elif cmd == "--rounds":
        total = int(args[1])
        start = int(args[2])
        end = int(args[3])
        run_timed_rounds(total, start, end)
    elif cmd == "--host":
        rounds = int(args[1])
        diag_reps = int(args[2])
        exact_meta = json.loads((RESULTS / "exact.json").read_text(encoding="utf-8"))
        record_host(exact_meta, rounds, diag_reps)
    else:
        raise SystemExit(f"unknown command: {cmd}")
    print("DONE.", cmd)


if __name__ == "__main__":
    main()
