"""Balanced randomized runner for L1-tiled fused Tour-RLE1-CRC32 + Inline3-CompactFlat."""

import hashlib
import os
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "fused-l1-tour" / "bin"
BZ2 = ROOT / "target" / "fused-l1-tour" / "wikidata.bz2"
RAW = ROOT / "target" / "fused-l1-tour" / "wikidata.raw"
RES = HERE / "results"

ALL_ARMS = ["U", "C", "FT", "PT", "T_L1", "IF_PT", "IFT_L1"]
ALL_ROUTES = ["seq", "bz_w1", "bz_w2", "bz_w3", "pool_w1", "pool_w2", "pool_w3"]
SCREEN_ROUTES = ["seq", "bz_w2", "pool_w2"]

EXPECTED_BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
EXPECTED_RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
EXPECTED_X4_BYTES = 838_800_784
EXPECTED_X4_FOLD = 2207528678264994632

COLS = [
    "phase",
    "round",
    "order_idx",
    "route",
    "arm",
    "copies",
    "bytes",
    "blocks",
    "sum",
    "workers",
    "lazy",
    "window",
    "pool_fb",
    "wall_ms",
    "proc_cpu_ms",
    "user_ms",
    "sys_ms",
    "ticks",
    "minflt",
    "rss_kib",
    "main_run_ns",
    "main_wait_ns",
    "calls",
    "flat",
    "inline3",
    "ovf",
    "tours",
    "fused",
    "visits",
    "tour_extra_cap",
    "paged_live_b",
    "flat_scr_cap",
    "spell_cap",
    "edges_cap",
    "inline_cap",
    "lanes",
    "fb_walk",
    "scan_ns",
    "decode_ns",
    "d_pass1",
    "d_induce",
    "d_wire",
    "d_route",
    "d_spell",
    "d_rlecrc",
    "d_srun",
    "d_swait",
    "d_wrun",
    "d_wwait",
    "d_mrun",
    "d_maxc",
    "d_sumc",
    "d_maxsp",
    "d_sumsp",
    "d_maxscr",
    "d_puttot",
    "d_puti3",
    "d_lseal",
    "d_lhit",
    "d_tclean",
    "d_thit",
    "d_tseam",
]


def check_corpus() -> None:
    """Verify SHA-256 digests of the pinned Wikidata bz2 and raw corpus files."""
    bz_sha = hashlib.sha256(BZ2.read_bytes()).hexdigest()
    raw_sha = hashlib.sha256(RAW.read_bytes()).hexdigest()
    if bz_sha != EXPECTED_BZ2_SHA:
        raise SystemExit(f"wikidata.bz2 SHA mismatch: {bz_sha}")
    if raw_sha != EXPECTED_RAW_SHA:
        raise SystemExit(f"wikidata.raw SHA mismatch: {raw_sha}")


def run_one(
    arm: str, route: str, copies: int, binary_kind: str = "timed", verify_raw: bool = False
) -> dict:
    """Execute one fresh-process driver run and parse its RESULT fields and rusage CPU."""
    if binary_kind == "diag":
        exe = BIN / ("stock" if arm == "U" else "diag")
    else:
        exe = BIN / ("stock" if arm == "U" else "overlay")
    cmd = [str(exe), arm, route, str(BZ2), str(copies)]
    if verify_raw:
        cmd.append(str(RAW))

    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, rusage = os.wait4(proc.pid, 0)
    out = proc.stdout.read()
    err = proc.stderr.read()
    proc.stdout.close()
    proc.stderr.close()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"failed {cmd}: status={status}\nstdout={out}\nstderr={err}")

    user_ms = rusage.ru_utime * 1000.0
    sys_ms = rusage.ru_stime * 1000.0
    proc_cpu_ms = user_ms + sys_ms

    kv = {}
    for line in out.splitlines():
        if line.startswith("RESULT "):
            for tok in line.split()[1:]:
                k, v = tok.split("=", 1)
                kv[k] = v
    if not kv:
        raise RuntimeError(f"missing RESULT line for {cmd}: {out}")
    kv["user_ms"] = f"{user_ms:.3f}"
    kv["sys_ms"] = f"{sys_ms:.3f}"
    kv["proc_cpu_ms"] = f"{proc_cpu_ms:.3f}"
    return kv


def append_row(tsv: Path, phase: str, rnd: int, oidx: int, kv: dict) -> None:
    """Append one parsed run observation row to `tsv`, writing the header if new."""
    write_hdr = not tsv.exists()
    with tsv.open("a", encoding="utf-8") as f:
        if write_hdr:
            f.write("\t".join(COLS) + "\n")
        row = [
            phase,
            str(rnd),
            str(oidx),
            kv["route"],
            kv["mode"],
            kv["copies"],
            kv["bytes"],
            kv["blocks"],
            kv["sum"],
            kv["workers"],
            kv["lazy"],
            kv["window"],
            kv["pool_fb"],
            kv["wall_ms"],
            kv["proc_cpu_ms"],
            kv["user_ms"],
            kv["sys_ms"],
            kv["ticks"],
            kv["minflt"],
            kv["rss_kib"],
            kv["main_run_ns"],
            kv["main_wait_ns"],
            kv["calls"],
            kv["flat"],
            kv["inline3"],
            kv["ovf"],
            kv["tours"],
            kv["fused"],
            kv["visits"],
            kv["tour_extra_cap"],
            kv["paged_live_b"],
            kv["flat_scr_cap"],
            kv["spell_cap"],
            kv["edges_cap"],
            kv["inline_cap"],
            kv["lanes"],
            kv["fb_walk"],
            kv["scan_ns"],
            kv["decode_ns"],
            kv["d_pass1"],
            kv["d_induce"],
            kv["d_wire"],
            kv["d_route"],
            kv["d_spell"],
            kv["d_rlecrc"],
            kv["d_srun"],
            kv["d_swait"],
            kv["d_wrun"],
            kv["d_wwait"],
            kv["d_mrun"],
            kv["d_maxc"],
            kv["d_sumc"],
            kv["d_maxsp"],
            kv["d_sumsp"],
            kv["d_maxscr"],
            kv["d_puttot"],
            kv["d_puti3"],
            kv["d_lseal"],
            kv["d_lhit"],
            kv["d_tclean"],
            kv["d_thit"],
            kv["d_tseam"],
        ]
        f.write("\t".join(row) + "\n")


def do_exact() -> None:
    """Run full Wikidata x4 byte-for-byte parity checks across all arms and route families."""
    RES.mkdir(parents=True, exist_ok=True)
    tsv = RES / "verify_wikidata.tsv"
    if tsv.exists():
        tsv.unlink()
    # Full byte-for-byte check on x4 across ALL 7 arms x 3 route families + x1 across all 7 routes
    checks = []
    for route in ["seq", "bz_w2", "pool_w2"]:
        for arm in ALL_ARMS:
            checks.append((arm, route, 4))
    for route in ["bz_w1", "bz_w3", "pool_w1", "pool_w3"]:
        for arm in ["U", "C", "FT", "IFT_L1"]:
            checks.append((arm, route, 4))
    for idx, (arm, route, copies) in enumerate(checks):
        kv = run_one(arm, route, copies, binary_kind="timed", verify_raw=True)
        assert int(kv["bytes"]) == EXPECTED_X4_BYTES, f"bytes mismatch {arm} {route}"
        assert int(kv["sum"]) == EXPECTED_X4_FOLD, f"fold mismatch {arm} {route}"
        assert int(kv["pool_fb"]) == 0, f"pool fallback {arm} {route}"
        if arm != "U":
            assert int(kv["calls"]) == 932, f"Open calls != 932: {kv['calls']}"
            assert int(kv["ovf"]) == 0, f"Flat overflow on {arm} {route}: {kv['ovf']}"
            if arm in ("FT", "PT", "T_L1", "IF_PT", "IFT_L1"):
                assert int(kv["tours"]) == 932, f"tours != 932 on {arm} {route}: {kv['tours']}"
                assert int(kv["visits"]) == 106_270_324, f"visits mismatch on {arm} {route}"
            if arm in ("T_L1", "IFT_L1"):
                assert int(kv["fused"]) == 932, f"fused != 932 on {arm} {route}: {kv['fused']}"
        append_row(tsv, "exact", 0, idx, kv)
        print(
            f"EXACT OK [{idx + 1:2d}/{len(checks)}] arm={arm:6s} route={route:7s} "
            f"cpu={kv['proc_cpu_ms']}ms rss={int(kv['rss_kib']) // 1024}MiB "
            f"tour_extra={int(kv['tour_extra_cap']) // 1024}KiB paged_live={int(kv['paged_live_b']) // 1024}KiB "
            f"spell={int(kv['spell_cap']) // 1024}KiB scr={int(kv['flat_scr_cap']) // 1024}KiB",
            flush=True,
        )


def do_grid(
    phase: str, out_name: str, arms: list[str], routes: list[str], rounds: int, seed_base: int
) -> None:
    """Run a balanced randomized multi-round timed grid and append observations to `out_name`."""
    RES.mkdir(parents=True, exist_ok=True)
    tsv = RES / out_name
    for rnd in range(1, rounds + 1):
        rng = random.Random(seed_base + rnd * 1009)
        r_order = list(routes)
        rng.shuffle(r_order)
        for route in r_order:
            a_order = list(arms)
            rng.shuffle(a_order)
            for oidx, arm in enumerate(a_order):
                kv = run_one(arm, route, 4, binary_kind="timed", verify_raw=False)
                assert int(kv["bytes"]) == EXPECTED_X4_BYTES
                assert int(kv["sum"]) == EXPECTED_X4_FOLD
                append_row(tsv, phase, rnd, oidx, kv)
                print(
                    f"[{phase} r{rnd}/{rounds}] {route:7s} {arm:6s} "
                    f"cpu={float(kv['proc_cpu_ms']):7.1f}ms wall={float(kv['wall_ms']):7.1f}ms "
                    f"ticks={int(kv['ticks']):3d} rss={int(kv['rss_kib']) / 1024:5.1f}MiB",
                    flush=True,
                )


def do_diag(reps: int) -> None:
    """Run diagnostic stage-timing and mechanism-counter repetitions into results/diag.tsv."""
    RES.mkdir(parents=True, exist_ok=True)
    tsv = RES / "diag.tsv"
    if tsv.exists():
        tsv.unlink()
    diag_arms = ["C", "FT", "PT", "T_L1", "IF_PT", "IFT_L1"]
    diag_routes = ["seq", "bz_w2", "pool_w2"]
    for rep in range(1, reps + 1):
        for route in diag_routes:
            for oidx, arm in enumerate(diag_arms):
                kv = run_one(arm, route, 4, binary_kind="diag", verify_raw=False)
                assert int(kv["bytes"]) == EXPECTED_X4_BYTES
                assert int(kv["sum"]) == EXPECTED_X4_FOLD
                append_row(tsv, "diag", rep, oidx, kv)
                print(
                    f"[diag r{rep}/{reps}] {route:7s} {arm:6s} "
                    f"cpu={float(kv['proc_cpu_ms']):7.1f}ms ind={int(kv['d_induce']) / 1e6:5.1f} "
                    f"rt={int(kv['d_route']) / 1e6:5.1f} sp={int(kv['d_spell']) / 1e6:5.1f} "
                    f"rc={int(kv['d_rlecrc']) / 1e6:5.1f} "
                    f"i3={kv['d_puti3']}/{kv['d_puttot']} ldedup={kv['d_lhit']}/{kv['d_lseal']} "
                    f"tiles={kv['d_tclean']}/{kv['d_thit']}/{kv['d_tseam']}",
                    flush=True,
                )


def main() -> None:
    """CLI entrypoint for exactness, screen, confirmation, and diagnostic runs."""
    check_corpus()
    if len(sys.argv) < 2:
        sys.exit(
            "usage: run_grid.py --exact | --screen ROUNDS | --confirm ARMS ROUNDS [ROUTES] | --diag REPS"
        )
    cmd = sys.argv[1]
    if cmd == "--exact":
        do_exact()
    elif cmd == "--screen":
        rounds = int(sys.argv[2])
        do_grid("screen", "stage1_screen.tsv", ALL_ARMS, SCREEN_ROUTES, rounds, seed_base=20261212)
    elif cmd == "--confirm":
        arms = sys.argv[2].split(",")
        rounds = int(sys.argv[3])
        routes = sys.argv[4].split(",") if len(sys.argv) > 4 else ALL_ROUTES
        do_grid("confirm", "stage2_confirm.tsv", arms, routes, rounds, seed_base=20261299)
    elif cmd == "--diag":
        reps = int(sys.argv[2])
        do_diag(reps)
    else:
        sys.exit(f"unknown flag: {cmd}")


if __name__ == "__main__":
    main()
