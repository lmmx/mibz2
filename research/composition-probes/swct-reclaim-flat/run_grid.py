"""Deterministic runner for SWCT + RC-Flat verification, census, screens, confirmation, and diag."""

import hashlib
import os
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "swct-reclaim-flat" / "bin"
BZ2 = ROOT / "target" / "swct-reclaim-flat" / "wikidata.bz2"
RAW = ROOT / "target" / "swct-reclaim-flat" / "wikidata.raw"
RES = HERE / "results"

BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"

FIELDS = [
    "stage",
    "round",
    "route",
    "arm",
    "rc_cap",
    "swct_max_pg",
    "copies",
    "proc_cpu_ms",
    "ru_utime_ms",
    "ru_stime_ms",
    "wall_ms",
    "ticks",
    "hwm_kib",
    "minflt",
    "main_run_ns",
    "main_wait_ns",
    "calls",
    "flat_used",
    "flat_ovf",
    "tours",
    "swct_fb",
    "visits",
    "tour_cap",
    "spell_cap",
    "edges_cap",
    "inline_cap",
    "lanes",
    "fb_walk",
    "swct_bytes",
    "swct_peak_blk",
    "swct_peak_pg",
    "lit_steps",
    "word_steps",
    "all_lit_q",
    "tot_q",
    "rc_comp",
    "rc_lifo_app",
    "rc_lifo_shf",
    "rc_lifo_rew",
    "rc_puts",
    "rc_ldedup",
    "rc_lbands",
    "rc_pstop",
    "rc_plive",
    "rc_fb",
    "act_s7",
    "act_m15",
    "act_lng",
    "act_peak_b",
    "scan_ns",
    "decode_ns",
    "p1_ns",
    "ind_ns",
    "wire_ns",
    "wp1_ns",
    "wp2_ns",
    "wtot_ns",
    "sc_run_ns",
    "sc_wait_ns",
    "wk_run_ns",
    "wk_wait_ns",
    "mg_run_ns",
]


def bin_for(arm: str, use_diag: bool = False) -> Path:
    """Select the compiled binary for an arm."""
    if arm == "U":
        return BIN / "stock"
    if arm.startswith("MONO_"):
        return BIN / arm.lower()
    return BIN / ("diag" if use_diag else "overlay")


def run_one(
    arm: str,
    route: str,
    copies: int = 4,
    verify: bool = False,
    rc_cap: int = 1 << 17,
    swct_max_pg: int = 192,
    use_diag: bool = False,
) -> dict[str, str]:
    """Run one fresh-process trial and capture os.wait4 rusage CPU + stdout key=value pairs."""
    exe = bin_for(arm, use_diag=use_diag)
    mode_arg = arm.removeprefix("MONO_") if arm.startswith("MONO_") else arm
    cmd = [
        str(exe),
        mode_arg,
        route,
        str(BZ2),
        str(copies),
        str(RAW) if verify else "-",
        str(rc_cap),
        str(swct_max_pg),
    ]
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    assert proc.stdout is not None and proc.stderr is not None
    out = proc.stdout.read()
    err = proc.stderr.read()
    _, status, rusage = os.wait4(proc.pid, 0)
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"cmd failed ({status}): {' '.join(cmd)}\nstdout:\n{out}\nstderr:\n{err}")
    kv: dict[str, str] = {}
    for tok in out.strip().split():
        if "=" in tok:
            k, v = tok.split("=", 1)
            kv[k] = v
    ru_u = rusage.ru_utime * 1000.0
    ru_s = rusage.ru_stime * 1000.0
    kv["ru_utime_ms"] = f"{ru_u:.3f}"
    kv["ru_stime_ms"] = f"{ru_s:.3f}"
    kv["proc_cpu_ms"] = f"{ru_u + ru_s:.3f}"
    kv["arm"] = arm
    kv["route"] = route
    kv["rc_cap"] = str(rc_cap)
    kv["swct_max_pg"] = str(swct_max_pg)
    kv["copies"] = str(copies)
    return kv


def append_row(path: Path, stage: str, rnd: int, kv: dict[str, str]) -> None:
    """Append one TSV observation row, creating the header if needed."""
    RES.mkdir(parents=True, exist_ok=True)
    exists = path.exists()
    kv["stage"] = stage
    kv["round"] = str(rnd)
    with path.open("a", encoding="utf-8") as f:
        if not exists:
            f.write("\t".join(FIELDS) + "\n")
        f.write("\t".join(kv.get(k, "0") for k in FIELDS) + "\n")


def check_corpus() -> None:
    """Verify pinned Wikidata bz2 and raw SHA-256 digests."""
    assert hashlib.sha256(BZ2.read_bytes()).hexdigest() == BZ2_SHA, "wikidata.bz2 SHA mismatch"
    assert hashlib.sha256(RAW.read_bytes()).hexdigest() == RAW_SHA, "wikidata.raw SHA mismatch"


def cmd_verify() -> None:
    """Run test_edge + byte-for-byte Wikidata parity across all arms and routes."""
    check_corpus()
    print("+ test_edge", flush=True)
    res = subprocess.run([str(BIN / "test_edge")], capture_output=True, text=True, check=True)
    print(res.stdout.strip(), flush=True)
    (RES / "test_edge.txt").write_text(res.stdout, encoding="utf-8")

    out_path = RES / "verify.tsv"
    if out_path.exists():
        out_path.unlink()
    arms = ["U", "C", "FT", "T", "R", "S32", "S64", "RS32", "RS64", "RSA32", "RSA64"]
    routes = [("seq", 1), ("seq", 4), ("bz_w3", 4), ("pool_w3", 4)]
    for arm in arms:
        for route, copies in routes:
            kv = run_one(arm, route, copies=copies, verify=True)
            append_row(out_path, "verify", 1, kv)
            print(
                f"VERIFY OK arm={arm:5s} route={route:7s} x{copies} "
                f"tours={kv['tours']} swct_fb={kv['swct_fb']} flat_ovf={kv['flat_ovf']} "
                f"tour_cap={int(kv['tour_cap'])//1024}KiB spell_cap={int(kv['spell_cap'])//1024}KiB",
                flush=True,
            )


def cmd_census() -> None:
    """Stage 0: Exact structural census on x1 Wikidata across arms + RC-Flat cap sweep."""
    out_path = RES / "census.tsv"
    if out_path.exists():
        out_path.unlink()
    arms = ["C", "FT", "T", "R", "S32", "S64", "RS32", "RS64", "RSA32", "RSA64"]
    for arm in arms:
        kv = run_one(arm, "seq", copies=1, verify=False, use_diag=True)
        append_row(out_path, "census", 1, kv)
        print(
            f"CENSUS arm={arm:5s} cap=128K tours={kv['tours']} swct_fb={kv['swct_fb']} "
            f"tour_cap={int(kv['tour_cap'])//1024}K spell_cap={int(kv['spell_cap'])//1024}K "
            f"swct_bytes={int(kv['swct_bytes'])//1024}K peak_blk={int(kv['swct_peak_blk'])//1024}K "
            f"peak_pg={kv['swct_peak_pg']} rc_comp={kv['rc_comp']} rc_pstop={int(kv['rc_pstop'])//1024}K "
            f"rc_plive={int(kv['rc_plive'])//1024}K rc_fb={kv['rc_fb']} "
            f"act_peak={int(kv['act_peak_b'])}B",
            flush=True,
        )
    # RC-Flat cap sweep (64 KiB, 96 KiB, 128 KiB) on RSA64
    for cap in [65536, 98304, 131072]:
        kv = run_one("RSA64", "seq", copies=1, verify=False, rc_cap=cap, use_diag=True)
        append_row(out_path, f"cap_{cap//1024}k", 1, kv)
        print(
            f"CAP_SWEEP cap={cap//1024}K rc_comp={kv['rc_comp']} rc_lifo_app={kv['rc_lifo_app']} "
            f"rc_lifo_shf={kv['rc_lifo_shf']} rc_lifo_rew={kv['rc_lifo_rew']} rc_puts={kv['rc_puts']} "
            f"rc_ldedup={kv['rc_ldedup']}/{kv['rc_lbands']} rc_pstop={int(kv['rc_pstop'])//1024}K "
            f"rc_plive={int(kv['rc_plive'])//1024}K rc_fb={kv['rc_fb']}",
            flush=True,
        )


def cmd_screen(rounds: int = 5) -> None:
    """Stage 1: Balanced randomized seq screen on x4 Wikidata."""
    out_path = RES / "stage1_screen.tsv"
    if out_path.exists():
        out_path.unlink()
    arms = ["U", "C", "FT", "T", "R", "S32", "S64", "RS32", "RS64", "RSA32", "RSA64"]
    rng = random.Random(20261212)
    for r in range(1, rounds + 1):
        order = list(arms)
        rng.shuffle(order)
        for arm in order:
            kv = run_one(arm, "seq", copies=4, verify=False, use_diag=False)
            append_row(out_path, "screen", r, kv)
            print(
                f"SCREEN r={r}/{rounds} arm={arm:5s} cpu={kv['proc_cpu_ms']:>8s}ms "
                f"ticks={kv['ticks']:>4s} wall={kv['wall_ms']:>8s}ms rss={int(kv['hwm_kib'])//1024}MiB",
                flush=True,
            )


def cmd_confirm(rounds: int, arms: list[str], routes: list[str], out_name: str = "stage2_confirm.tsv") -> None:
    """Stage 2: Multi-route balanced randomized paired confirmation on x4 Wikidata."""
    out_path = RES / out_name
    if out_path.exists():
        out_path.unlink()
    rng = random.Random(20261213)
    for r in range(1, rounds + 1):
        for route in routes:
            order = list(arms)
            rng.shuffle(order)
            for arm in order:
                kv = run_one(arm, route, copies=4, verify=False, use_diag=False)
                append_row(out_path, "confirm", r, kv)
                print(
                    f"CONFIRM r={r}/{rounds} route={route:9s} arm={arm:10s} "
                    f"cpu={kv['proc_cpu_ms']:>8s}ms ticks={kv['ticks']:>4s} "
                    f"wall={kv['wall_ms']:>8s}ms rss={int(kv['hwm_kib'])//1024}MiB",
                    flush=True,
                )


def cmd_diag(reps: int, arms: list[str], routes: list[str]) -> None:
    """Stage 3: Stage-by-stage and per-thread schedstat dissection on x4 Wikidata."""
    out_path = RES / "stage3_diag.tsv"
    if out_path.exists():
        out_path.unlink()
    for r in range(1, reps + 1):
        for route in routes:
            for arm in arms:
                kv = run_one(arm, route, copies=4, verify=False, use_diag=True)
                append_row(out_path, "diag", r, kv)
                print(
                    f"DIAG r={r}/{reps} route={route:9s} arm={arm:6s} "
                    f"cpu={kv['proc_cpu_ms']:>8s}ms ind={int(kv['ind_ns'])/1e6:.1f}ms "
                    f"wp1={int(kv['wp1_ns'])/1e6:.1f}ms wp2={int(kv['wp2_ns'])/1e6:.1f}ms "
                    f"wtot={int(kv['wtot_ns'])/1e6:.1f}ms sc={int(kv['sc_run_ns'])/1e6:.1f}ms "
                    f"wk={int(kv['wk_run_ns'])/1e6:.1f}ms",
                    flush=True,
                )


def main() -> None:
    RES.mkdir(parents=True, exist_ok=True)
    cmd = sys.argv[1]
    if cmd == "verify":
        cmd_verify()
    elif cmd == "census":
        cmd_census()
    elif cmd == "screen":
        rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 5
        cmd_screen(rounds)
    elif cmd == "confirm":
        rounds = int(sys.argv[2])
        arms = sys.argv[3].split(",")
        routes = sys.argv[4].split(",")
        out_name = sys.argv[5] if len(sys.argv) > 5 else "stage2_confirm.tsv"
        cmd_confirm(rounds, arms, routes, out_name)
    elif cmd == "diag":
        reps = int(sys.argv[2])
        arms = sys.argv[3].split(",")
        routes = sys.argv[4].split(",")
        cmd_diag(reps, arms, routes)
    else:
        raise SystemExit(f"unknown subcommand: {cmd}")


if __name__ == "__main__":
    main()
