"""Deterministic exactness verifier, diagnostic census, and balanced paired grid runner.

Captures steal-immune child process CPU (`ru_utime + ru_stime` via `os.wait4`), peak RSS
(`VmHWM`), minor page faults, wall time, and exact `CheckTour` / `SplitFlat` telemetry.
"""

import argparse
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
DATA_DIR = ROOT / "target" / "checktour"
BIN_DIR = DATA_DIR / "bin"
RES_DIR = HERE / "results"

BZ2 = DATA_DIR / "wikidata.bz2"
RAW = DATA_DIR / "wikidata.raw"
BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
EXPECTED_FOLD_X1 = 551882169566248658
EXPECTED_FOLD_X4 = 2207528678264994632

ALL_ARMS = [
    "U",
    "C",
    "F",
    "T",
    "FT",
    "SD_L",
    "SF_L",
    "SF0_L",
    "CT0",
    "SF_CT0",
    "SF_CT64",
    "SF_CT128",
    "SF_CT256",
    "SD_CT128",
    "SD_CT256",
]

CONFIRM_ROUTES = [
    "seq",
    "bz_w1",
    "bz_w2",
    "bz_w3",
    "bz_w8",
    "bz_w8_s16",
    "pool_w1",
    "pool_w3",
    "pool_w8",
]

TSV_COLS = [
    "phase",
    "round",
    "route",
    "mode",
    "copies",
    "bytes",
    "blocks",
    "sum",
    "workers",
    "window",
    "pool_fallback",
    "wall_ms",
    "cpu_us",
    "utime_us",
    "stime_us",
    "ticks",
    "main_run_ms",
    "main_wait_ms",
    "hwm_kib",
    "ru_maxrss_kib",
    "minflt",
    "ru_minflt",
    "vcsw",
    "nivcsw",
    "calls",
    "flat_overflows",
    "tours",
    "visits",
    "lanes_used",
    "fallback_used",
    "peak_tour_cap",
    "peak_spelling_cap",
    "peak_scratch_cap",
    "peak_edges_cap",
    "peak_inline_cap",
    "spilled_segs",
    "spilled_visits",
    "frontier_drains",
    "tape_written",
    "tape_read",
    "scan_ms",
    "decode_ms",
    "d_construct_ms",
    "d_induce_ms",
    "d_wire_ms",
    "d_walk_ms",
    "d_scan_run_ms",
    "d_scan_wait_ms",
    "d_work_run_ms",
    "d_work_wait_ms",
    "d_magic_run_ms",
    "d_max_codes",
    "d_sum_codes",
    "d_sum_long_codes",
    "d_max_spell_live",
    "d_sum_spell_live",
    "d_max_scratch_live",
]


def sha256_file(path: Path) -> str:
    """Return lowercase SHA-256 hex digest of `path`."""
    h = hashlib.sha256()
    with path.open("rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def run_driver(
    binary: Path, mode: str, route: str, copies: int, verify: bool = False
) -> dict:
    """Run one driver process and collect stdout JSON + exact `os.wait4` rusage."""
    cmd = [str(binary), mode, route, str(BZ2), str(copies)]
    if verify:
        cmd.append(str(RAW))
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, rusage = os.wait4(proc.pid, 0)
    out = proc.stdout.read() if proc.stdout else ""
    err = proc.stderr.read() if proc.stderr else ""
    proc.stdout.close()
    proc.stderr.close()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"driver failed ({cmd}): status={status}\n{err}\n{out}")
    rec = json.loads(out.strip().splitlines()[-1])
    utime_us = int(round(rusage.ru_utime * 1_000_000))
    stime_us = int(round(rusage.ru_stime * 1_000_000))
    rec["utime_us"] = utime_us
    rec["stime_us"] = stime_us
    rec["cpu_us"] = utime_us + stime_us
    rec["ru_maxrss_kib"] = int(rusage.ru_maxrss)
    rec["ru_minflt"] = int(rusage.ru_minflt)
    return rec


def row_from_rec(phase: str, rnd: int, rec: dict) -> list[str]:
    """Format one JSON record into a TSV row matching `TSV_COLS`."""
    vals = {
        "phase": phase,
        "round": rnd,
        "route": rec["route"],
        "mode": rec["mode"],
        "copies": rec["copies"],
        "bytes": rec["bytes"],
        "blocks": rec["blocks"],
        "sum": rec["sum"],
        "workers": rec["workers"],
        "window": rec["window"],
        "pool_fallback": int(bool(rec["pool_fallback"])),
        "wall_ms": f"{rec['wall_ns'] / 1e6:.3f}",
        "cpu_us": rec["cpu_us"],
        "utime_us": rec["utime_us"],
        "stime_us": rec["stime_us"],
        "ticks": rec["ticks"],
        "main_run_ms": f"{rec['main_run_ns'] / 1e6:.3f}",
        "main_wait_ms": f"{rec['main_wait_ns'] / 1e6:.3f}",
        "hwm_kib": rec["hwm_kib"],
        "ru_maxrss_kib": rec["ru_maxrss_kib"],
        "minflt": rec["minflt"],
        "ru_minflt": rec["ru_minflt"],
        "vcsw": rec["vcsw"],
        "nivcsw": rec["nivcsw"],
        "calls": rec["calls"],
        "flat_overflows": rec["flat_overflows"],
        "tours": rec["tours"],
        "visits": rec["visits"],
        "lanes_used": rec["lanes_used"],
        "fallback_used": rec["fallback_used"],
        "peak_tour_cap": rec["peak_tour_cap"],
        "peak_spelling_cap": rec["peak_spelling_cap"],
        "peak_scratch_cap": rec["peak_scratch_cap"],
        "peak_edges_cap": rec["peak_edges_cap"],
        "peak_inline_cap": rec["peak_inline_cap"],
        "spilled_segs": rec["spilled_segs"],
        "spilled_visits": rec["spilled_visits"],
        "frontier_drains": rec["frontier_drains"],
        "tape_written": rec["tape_written"],
        "tape_read": rec["tape_read"],
        "scan_ms": f"{rec['scan_ns'] / 1e6:.3f}",
        "decode_ms": f"{rec['decode_ns'] / 1e6:.3f}",
        "d_construct_ms": f"{rec['d_construct_ns'] / 1e6:.3f}",
        "d_induce_ms": f"{rec['d_induce_ns'] / 1e6:.3f}",
        "d_wire_ms": f"{rec['d_wire_ns'] / 1e6:.3f}",
        "d_walk_ms": f"{rec['d_walk_ns'] / 1e6:.3f}",
        "d_scan_run_ms": f"{rec['d_scan_run_ns'] / 1e6:.3f}",
        "d_scan_wait_ms": f"{rec['d_scan_wait_ns'] / 1e6:.3f}",
        "d_work_run_ms": f"{rec['d_work_run_ns'] / 1e6:.3f}",
        "d_work_wait_ms": f"{rec['d_work_wait_ns'] / 1e6:.3f}",
        "d_magic_run_ms": f"{rec['d_magic_run_ns'] / 1e6:.3f}",
        "d_max_codes": rec["d_max_codes"],
        "d_sum_codes": rec["d_sum_codes"],
        "d_sum_long_codes": rec["d_sum_long_codes"],
        "d_max_spell_live": rec["d_max_spell_live"],
        "d_sum_spell_live": rec["d_sum_spell_live"],
        "d_max_scratch_live": rec["d_max_scratch_live"],
    }
    return [str(vals[c]) for c in TSV_COLS]


def append_tsv(path: Path, row: list[str]) -> None:
    """Append one row to `path`, creating header if absent."""
    path.parent.mkdir(parents=True, exist_ok=True)
    new_file = not path.exists()
    with path.open("a", encoding="utf-8") as f:
        if new_file:
            f.write("\t".join(TSV_COLS) + "\n")
        f.write("\t".join(row) + "\n")


def binary_for(mode: str, diag: bool = False) -> Path:
    """Select stock, probe, or diag binary for `mode`."""
    if mode == "U":
        return BIN_DIR / "stock"
    return BIN_DIR / ("diag" if diag else "probe")


def check_corpus() -> None:
    """Verify pinned Wikidata bz2 and raw digests."""
    assert BZ2.exists() and sha256_file(BZ2) == BZ2_SHA, "wikidata.bz2 SHA mismatch"
    assert RAW.exists() and sha256_file(RAW) == RAW_SHA, "wikidata.raw SHA mismatch"


def cmd_verify() -> None:
    """Run edge/malformed test suite + full Wikidata x1 byte-exact verification on all 15 arms."""
    check_corpus()
    RES_DIR.mkdir(parents=True, exist_ok=True)
    t0 = time.monotonic()
    edge_out = subprocess.check_output([str(BIN_DIR / "test_edge")], text=True).strip()
    print(edge_out, flush=True)

    verify_tsv = RES_DIR / "verify.tsv"
    if verify_tsv.exists():
        verify_tsv.unlink()

    checks = []
    for mode in ALL_ARMS:
        for route in ("seq", "bz_w2", "pool_w2"):
            rec = run_driver(binary_for(mode), mode, route, copies=1, verify=True)
            assert rec["bytes"] == 209_700_196, (mode, route, rec["bytes"])
            assert rec["blocks"] == 431, (mode, route, rec["blocks"])
            assert rec["sum"] == EXPECTED_FOLD_X1, (mode, route, rec["sum"])
            if mode != "U":
                assert rec["calls"] == 233, (mode, route, rec["calls"])
                assert rec["flat_overflows"] == 0, (mode, route, rec["flat_overflows"])
            append_tsv(verify_tsv, row_from_rec("verify", 0, rec))
            checks.append((mode, route, rec["tours"], rec["spilled_segs"], rec["peak_tour_cap"]))
        print(f"VERIFY OK {mode:10s} (seq + bz_w2 + pool_w2 byte-exact)", flush=True)

    meta = {
        "bz2_sha256": BZ2_SHA,
        "raw_sha256": RAW_SHA,
        "edge_summary": edge_out,
        "arms_verified": len(ALL_ARMS),
        "total_full_decodes": len(checks),
        "elapsed_s": round(time.monotonic() - t0, 2),
    }
    (RES_DIR / "exact.json").write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    print(f"ALL EXACTNESS GATES PASSED ({len(checks)} full Wikidata x1 decodes + test_edge)", flush=True)


def cmd_screen(rounds: int) -> None:
    """Stage 1: Structural census (diag x1 seq) + paired screen (probe x4 seq, `rounds` rounds)."""
    check_corpus()
    diag_tsv = RES_DIR / "stage1_diag.tsv"
    screen_tsv = RES_DIR / "stage1_screen.tsv"
    if diag_tsv.exists():
        diag_tsv.unlink()
    if screen_tsv.exists():
        screen_tsv.unlink()

    # 1. Exact dictionary & stage dissection on seq x1 (3 reps for median)
    for r in range(1, 4):
        order = list(ALL_ARMS)
        random.Random(20261212 + r).shuffle(order)
        for mode in order:
            rec = run_driver(binary_for(mode, diag=True), mode, "seq", copies=1, verify=False)
            assert rec["sum"] == EXPECTED_FOLD_X1, (mode, rec["sum"])
            append_tsv(diag_tsv, row_from_rec("diag", r, rec))
        print(f"STAGE1 DIAG round {r}/3 complete", flush=True)

    # 2. Balanced paired seq x4 screen using clean timed `probe`/`stock` binaries
    for r in range(1, rounds + 1):
        order = list(ALL_ARMS)
        random.Random(900100 + r).shuffle(order)
        for mode in order:
            rec = run_driver(binary_for(mode, diag=False), mode, "seq", copies=4, verify=False)
            assert rec["sum"] == EXPECTED_FOLD_X4, (mode, rec["sum"])
            append_tsv(screen_tsv, row_from_rec("screen", r, rec))
            print(
                f"  screen r={r} {mode:10s} cpu={rec['cpu_us']/1000:7.1f}ms "
                f"hwm={rec['hwm_kib']/1024:5.1f}MiB tour_cap={rec['peak_tour_cap']//1024:4d}K "
                f"spell_cap={rec['peak_spelling_cap']//1024:3d}K spill_v={rec['spilled_visits']}",
                flush=True,
            )


def cmd_confirm(arms: list[str], routes: list[str], r_start: int, r_end: int) -> None:
    """Stage 2: Balanced paired public-decoder & pooled confirmation on Wikidata x4."""
    check_corpus()
    obs_tsv = RES_DIR / "stage2_confirm.tsv"
    for r in range(r_start, r_end + 1):
        for route in routes:
            order = list(arms)
            random.Random(700000 + r * 31 + hash(route) % 997).shuffle(order)
            for mode in order:
                rec = run_driver(binary_for(mode, diag=False), mode, route, copies=4, verify=False)
                assert rec["bytes"] == 838_800_784 and rec["sum"] == EXPECTED_FOLD_X4, (
                    mode,
                    route,
                    rec["sum"],
                )
                if mode != "U":
                    assert rec["calls"] == 932 and rec["flat_overflows"] == 0, (
                        mode,
                        route,
                        rec["calls"],
                        rec["flat_overflows"],
                    )
                append_tsv(obs_tsv, row_from_rec("confirm", r, rec))
            print(f"CONFIRM r={r} route={route:10s} done ({len(order)} arms)", flush=True)


def cmd_trace(arms: list[str], routes: list[str], rounds: int) -> None:
    """Stage 2b: Per-thread schedstat attribution on parallel public BzReader & pooled."""
    check_corpus()
    tr_tsv = RES_DIR / "stage2_trace.tsv"
    if tr_tsv.exists():
        tr_tsv.unlink()
    for r in range(1, rounds + 1):
        for route in routes:
            order = list(arms)
            random.Random(880000 + r * 17 + len(route)).shuffle(order)
            for mode in order:
                rec = run_driver(binary_for(mode, diag=True), mode, route, copies=4, verify=False)
                assert rec["sum"] == EXPECTED_FOLD_X4, (mode, route, rec["sum"])
                append_tsv(tr_tsv, row_from_rec("trace", r, rec))
            print(f"TRACE r={r} route={route:10s} done", flush=True)


def main() -> None:
    """CLI entrypoint."""
    p = argparse.ArgumentParser()
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("verify")
    ps = sub.add_parser("screen")
    ps.add_argument("--rounds", type=int, default=3)
    pc = sub.add_parser("confirm")
    pc.add_argument("--arms", required=True, help="Comma-separated arms")
    pc.add_argument("--routes", default=",".join(CONFIRM_ROUTES))
    pc.add_argument("--start", type=int, default=1)
    pc.add_argument("--end", type=int, default=5)
    pt = sub.add_parser("trace")
    pt.add_argument("--arms", required=True)
    pt.add_argument("--routes", default="bz_w1,bz_w3,bz_w8,bz_w8_s16,pool_w3,pool_w8")
    pt.add_argument("--rounds", type=int, default=2)
    args = p.parse_args()
    if args.cmd == "verify":
        cmd_verify()
    elif args.cmd == "screen":
        cmd_screen(args.rounds)
    elif args.cmd == "confirm":
        cmd_confirm(args.arms.split(","), args.routes.split(","), args.start, args.end)
    elif args.cmd == "trace":
        cmd_trace(args.arms.split(","), args.routes.split(","), args.rounds)


if __name__ == "__main__":
    main()
