"""Balanced randomized runner for OutTailTour x InlineShortFlat x RankCode investigation."""

import argparse
import hashlib
import json
import os
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA_DIR = ROOT / "target" / "out-tail-tour"
BIN_DIR = DATA_DIR / "bin"
RES_DIR = HERE / "results"

BZ2 = DATA_DIR / "wikidata.bz2"
RAW = DATA_DIR / "wikidata.raw"
BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"

ALL_ARMS = [
    "U",
    "C",
    "FT_REF",
    "OT_U16",
    "OT_P12",
    "OT_FR",
    "IF_SH",
    "RK_IF_SH",
    "OT_U16_IF",
    "OT_P12_IF",
    "OT_U16_RKIF",
    "OT_P12_RKIF",
]

ALL_ROUTES = ["seq", "bz_w1", "bz_w2", "bz_w3", "pool_w1", "pool_w2", "pool_w3"]

STAT_COLS = [
    "calls",
    "flat_overflows",
    "tours",
    "visits",
    "peak_tour_cap",
    "peak_evac_cap",
    "peak_spelling_cap",
    "peak_edges_cap",
    "peak_inline_cap",
    "lanes_used",
    "fallback_used",
    "sum_tape_bytes",
    "sum_evac_bytes",
    "sum_peak_live_bytes",
    "sum_top256_visits",
    "sum_all_visits",
]

DIAG_COLS = [
    "pass1_ns",
    "induce_ns",
    "wire_ns",
    "walk_ns",
    "phase1_ns",
    "phase2_ns",
    "evac_ns",
    "scanner_run_ns",
    "scanner_wait_ns",
    "worker_run_ns",
    "worker_wait_ns",
    "magic_run_ns",
    "magic_wait_ns",
    "max_codes",
    "sum_codes",
    "max_spelling",
    "sum_spelling",
]


def sha256_file(path: Path) -> str:
    """Compute SHA-256 hex digest of a file."""
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_corpus() -> None:
    """Assert pinned Wikidata bz2 and raw reference match expected SHA-256 digests."""
    assert BZ2.exists() and sha256_file(BZ2) == BZ2_SHA, f"wikidata.bz2 SHA mismatch at {BZ2}"
    assert RAW.exists() and sha256_file(RAW) == RAW_SHA, f"wikidata.raw SHA mismatch at {RAW}"


def run_child(cmd: list[str]) -> tuple[str, float]:
    """Run a child process and return (stdout, exact os.wait4 user+sys CPU ms)."""
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, rusage = os.wait4(proc.pid, 0)
    stdout = proc.stdout.read() if proc.stdout else ""
    stderr = proc.stderr.read() if proc.stderr else ""
    if proc.stdout:
        proc.stdout.close()
    if proc.stderr:
        proc.stderr.close()
    if status != 0:
        raise RuntimeError(f"cmd failed ({status}): {cmd}\nstderr:\n{stderr}\nstdout:\n{stdout}")
    cpu_ms = (rusage.ru_utime + rusage.ru_stime) * 1000.0
    return stdout.strip(), cpu_ms


def bin_for(arm: str, diag: bool = False) -> Path:
    """Return executable path for an arm."""
    if arm == "U":
        return BIN_DIR / "stock"
    return BIN_DIR / ("diag" if diag else "overlay")


def run_exact(
    arms: list[str] | None = None, out_name: str = "verify_wikidata_x4.tsv", run_edge: bool = True
) -> None:
    """Run exhaustive test_edge plus full Wikidata x4 byte-exact verification."""
    verify_corpus()
    RES_DIR.mkdir(parents=True, exist_ok=True)
    edge_out, edge_cpu = ("skipped", 0.0)
    if run_edge:
        edge_out, edge_cpu = run_child([str(BIN_DIR / "test_edge")])
        print(edge_out, flush=True)

    use_arms = arms or ALL_ARMS
    verify_routes = ["seq", "bz_w2", "pool_w2"]
    tsv = RES_DIR / out_name
    header = (
        ["arm", "route", "proc_cpu_ms", "wall_ms", "ticks", "main_run_ns", "hwm_kib", "minflt"]
        + ["vcsw", "nivcsw", "bytes", "blocks", "sum", "workers", "lazy", "window"]
        + STAT_COLS
    )
    rows = []
    for arm in use_arms:
        for route in verify_routes:
            out, cpu_ms = run_child([str(bin_for(arm)), arm, route, str(BZ2), "4", str(RAW)])
            parts = out.split("\t")
            assert parts[0] == arm and parts[1] == route
            row = [arm, route, f"{cpu_ms:.3f}"] + parts[2:]
            rows.append("\t".join(row))
            print(
                f"EXACT OK {arm:14s} {route:8s} wall={parts[2]}ms cpu={cpu_ms:.1f}ms "
                f"hwm={parts[5]}KiB tours={parts[17]} tape={int(parts[26]) // 1024}KiB "
                f"evac={int(parts[27]) // 1024}KiB",
                flush=True,
            )
    tsv.write_text("\t".join(header) + "\n" + "\n".join(rows) + "\n", encoding="utf-8")
    (RES_DIR / (tsv.stem + ".json")).write_text(
        json.dumps(
            {
                "bz2_sha256": BZ2_SHA,
                "raw_sha256": RAW_SHA,
                "test_edge": edge_out,
                "test_edge_cpu_ms": round(edge_cpu, 2),
                "wikidata_x4_checks": len(rows),
                "arms": use_arms,
                "routes": verify_routes,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )


def run_diag(reps: int, arms: list[str] | None = None, out_name: str = "diag.tsv") -> None:
    """Run diagnostic stage + Phase 1/2 + evac + schedstat dissection."""
    verify_corpus()
    RES_DIR.mkdir(parents=True, exist_ok=True)
    diag_arms = [a for a in (arms or ALL_ARMS) if a != "U"]
    diag_routes = ["seq", "bz_w2", "pool_w2"]
    tsv = RES_DIR / out_name
    header = (
        [
            "rep",
            "arm",
            "route",
            "proc_cpu_ms",
            "wall_ms",
            "ticks",
            "hwm_kib",
            "minflt",
            "vcsw",
            "nivcsw",
            "main_run_ns",
            "main_wait_ns",
            "main_slices",
            "scan_ns",
            "decode_ns",
        ]
        + STAT_COLS
        + DIAG_COLS
    )
    rows = []
    for rep in range(1, reps + 1):
        for route in diag_routes:
            for arm in diag_arms:
                out, cpu_ms = run_child([str(bin_for(arm, diag=True)), arm, route, str(BZ2), "4"])
                parts = out.split("\t")
                assert parts[0] == "DIAG" and parts[1] == arm and parts[2] == route
                rows.append("\t".join([str(rep), arm, route, f"{cpu_ms:.3f}"] + parts[3:]))
        print(f"DIAG rep {rep}/{reps} done", flush=True)
    tsv.write_text("\t".join(header) + "\n" + "\n".join(rows) + "\n", encoding="utf-8")


def run_timed(
    out_tsv: Path,
    arms: list[str],
    routes: list[str],
    rounds: int,
    seed: int,
    round_start: int = 1,
) -> None:
    """Run balanced randomized rounds across arms and routes."""
    verify_corpus()
    RES_DIR.mkdir(parents=True, exist_ok=True)
    header = [
        "round",
        "order_idx",
        "arm",
        "route",
        "proc_cpu_ms",
        "wall_ms",
        "ticks",
        "main_run_ns",
        "hwm_kib",
        "minflt",
        "vcsw",
        "nivcsw",
        "bytes",
        "blocks",
        "sum",
        "workers",
        "lazy",
        "window",
    ] + STAT_COLS
    write_header = not out_tsv.exists()
    with out_tsv.open("a", encoding="utf-8") as f:
        if write_header:
            f.write("\t".join(header) + "\n")
        for r in range(round_start, round_start + rounds):
            rng = random.Random(seed + r * 7919)
            r_routes = list(routes)
            rng.shuffle(r_routes)
            idx = 0
            for route in r_routes:
                r_arms = list(arms)
                rng.shuffle(r_arms)
                for arm in r_arms:
                    idx += 1
                    out, cpu_ms = run_child([str(bin_for(arm)), arm, route, str(BZ2), "4"])
                    parts = out.split("\t")
                    assert parts[0] == arm and parts[1] == route
                    row = [str(r), str(idx), arm, route, f"{cpu_ms:.3f}"] + parts[2:]
                    f.write("\t".join(row) + "\n")
                    f.flush()
            print(
                f"ROUND {r}/{round_start + rounds - 1} complete ({len(routes) * len(arms)} runs)",
                flush=True,
            )


def main() -> None:
    """Parse CLI arguments and run exactness, diagnostic, screen, or confirmation grids."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--exact", action="store_true")
    ap.add_argument("--no-edge", action="store_true")
    ap.add_argument("--diag", type=int, default=0)
    ap.add_argument("--screen", type=int, default=0)
    ap.add_argument("--confirm", type=int, default=0)
    ap.add_argument("--arms", type=str, default="")
    ap.add_argument("--routes", type=str, default="")
    ap.add_argument("--out-name", type=str, default="")
    ap.add_argument("--append", action="store_true")
    ap.add_argument("--round-start", type=int, default=1)
    ap.add_argument("--seed", type=int, default=20261212)
    args = ap.parse_args()

    arms_arg = args.arms.split(",") if args.arms else None

    if args.exact:
        run_exact(
            arms=arms_arg,
            out_name=args.out_name or "verify_wikidata_x4.tsv",
            run_edge=not args.no_edge,
        )
    if args.diag > 0:
        run_diag(args.diag, arms=arms_arg, out_name=args.out_name or "diag.tsv")
    if args.screen > 0:
        arms = arms_arg or ALL_ARMS
        routes = args.routes.split(",") if args.routes else ["seq", "bz_w2"]
        out = RES_DIR / (args.out_name or "stage1_screen.tsv")
        if out.exists() and not args.append:
            out.unlink()
        run_timed(out, arms, routes, args.screen, args.seed, round_start=args.round_start)
    if args.confirm > 0:
        arms = arms_arg or ["U", "C", "FT_REF", "OT2_U16_OSF", "OT2_U16_RKOSF", "PL_U16_OSF"]
        routes = args.routes.split(",") if args.routes else ALL_ROUTES
        out = RES_DIR / (args.out_name or "stage2_confirm.tsv")
        if out.exists() and not args.append:
            out.unlink()
        run_timed(out, arms, routes, args.confirm, args.seed + 1000, round_start=args.round_start)


if __name__ == "__main__":
    main()
