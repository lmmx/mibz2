"""Deterministic balanced benchmark & exactness verification runner for prefix-action-freq-flat-tour."""

import argparse
import os
import random
import resource
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "prefix-action-tour" / "bin"
BZ2 = ROOT / "target" / "prefix-action-tour" / "wikidata.bz2"
RAW = ROOT / "target" / "prefix-action-tour" / "wikidata.raw"
RES = HERE / "results"

ARMS = ["S", "C", "FT", "PA_MS1", "PA_MS2", "PA_PT", "PA_FB"]
EXPECT_BYTES_X4 = 838_800_784
EXPECT_FOLD_X4 = 2207528678264994632


def parse_kv(line: str) -> dict[str, str]:
    d = {}
    for tok in line.strip().split():
        if "=" in tok:
            k, v = tok.split("=", 1)
            d[k] = v
    return d


def run_one(binary: str, arm: str, route: str, copies: int = 4, verify_raw: bool = False) -> dict[str, str]:
    exe = BIN / ("stock" if arm == "S" else binary)
    cmd = [str(exe), arm, route, str(BZ2), str(copies)]
    if verify_raw:
        cmd.append(str(RAW))
    r0 = resource.getrusage(resource.RUSAGE_CHILDREN)
    t0 = time.monotonic()
    p = subprocess.run(cmd, check=True, capture_output=True, text=True)
    wall_py = (time.monotonic() - t0) * 1000.0
    r1 = resource.getrusage(resource.RUSAGE_CHILDREN)
    ru_user_ms = (r1.ru_utime - r0.ru_utime) * 1000.0
    ru_sys_ms = (r1.ru_stime - r0.ru_stime) * 1000.0
    ru_cpu_ms = ru_user_ms + ru_sys_ms
    line = p.stdout.strip().splitlines()[-1]
    kv = parse_kv(line)
    kv["ru_user_ms"] = f"{ru_user_ms:.3f}"
    kv["ru_sys_ms"] = f"{ru_sys_ms:.3f}"
    kv["ru_cpu_ms"] = f"{ru_cpu_ms:.3f}"
    kv["py_wall_ms"] = f"{wall_py:.3f}"
    if copies == 4:
        assert int(kv["bytes"]) == EXPECT_BYTES_X4, f"bytes mismatch: {kv}"
        assert int(kv["fold"]) == EXPECT_FOLD_X4, f"fold mismatch: {kv}"
    return kv


def cmd_exact() -> None:
    RES.mkdir(parents=True, exist_ok=True)
    print("=== Running test_edge ===", flush=True)
    te = subprocess.run([str(BIN / "test_edge")], check=True, capture_output=True, text=True)
    print(te.stdout.strip(), flush=True)
    (RES / "test_edge.txt").write_text(te.stdout, encoding="utf-8")

    print("=== Running full Wikidata x4 byte-for-byte parity (7 arms x 3 routes = 21 decodes) ===", flush=True)
    rows = []
    routes = ["seq", "bz_w2", "pool_w2"]
    for route in routes:
        for arm in ARMS:
            kv = run_one("bench", arm, route, copies=4, verify_raw=True)
            print(
                f"VERIFY {arm:6s} {route:7s} bytes={kv['bytes']} fold={kv['fold']} "
                f"calls={kv['calls']} eng={kv['engaged']} ovf={kv['overflows']} "
                f"tours={kv['tours']} visits={kv['visits']} fb={kv['fallbacks']} "
                f"tour_cap={int(kv['tour_cap'])//1024}K tape_cap={int(kv['tape_cap'])//1024}K "
                f"long_cap={int(kv['long_cap'])//1024}K slots_cap={int(kv['slots_cap'])//1024}K "
                f"live_max={int(kv['live_max'])//1024}K vmhwm={kv['vmhwm_kib']}K",
                flush=True,
            )
            if arm != "S":
                assert int(kv["calls"]) == 932, f"expected 932 Open calls: {kv}"
                assert int(kv["overflows"]) == 0, f"unexpected overflow: {kv}"
                assert int(kv["fallbacks"]) == 0, f"unexpected fallback: {kv}"
                if arm != "C":
                    assert int(kv["engaged"]) == 932, f"expected 932 engaged: {kv}"
                    assert int(kv["tours"]) == 932, f"expected 932 tours: {kv}"
                    assert int(kv["visits"]) == 106_270_324, f"expected 106270324 visits: {kv}"
            rows.append(kv)

    cols = list(rows[0].keys())
    with (RES / "verify_wikidata_x4.tsv").open("w", encoding="utf-8") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join(r[c] for c in cols) + "\n")
    print("ALL 21/21 WIKIDATA x4 PARITY CHECKS PASSED!", flush=True)


def run_balanced(out_path: Path, routes: list[str], arms: list[str], rounds: int, binary: str, seed: int) -> None:
    RES.mkdir(parents=True, exist_ok=True)
    rng = random.Random(seed)
    header_written = out_path.exists() and out_path.stat().st_size > 0
    for rnd in range(1, rounds + 1):
        for route in routes:
            order = list(arms)
            rng.shuffle(order)
            for arm in order:
                kv = run_one(binary, arm, route, copies=4, verify_raw=False)
                kv["round"] = str(rnd)
                if not header_written:
                    cols = ["round"] + [k for k in kv.keys() if k != "round"]
                    with out_path.open("w", encoding="utf-8") as f:
                        f.write("\t".join(cols) + "\n")
                    header_written = True
                else:
                    cols = out_path.read_text(encoding="utf-8").splitlines()[0].split("\t")
                with out_path.open("a", encoding="utf-8") as f:
                    f.write("\t".join(kv.get(c, "") for c in cols) + "\n")
                print(
                    f"r={rnd} {route:8s} {arm:6s} cpu_ms={kv['ru_cpu_ms']:>8s} "
                    f"ticks={kv['cpu_ticks']:>4s} wall={kv['wall_ms']:>8s} "
                    f"rss={kv['vmhwm_kib']:>7s}K minflt={kv['minflt']:>6s} "
                    f"tcap={int(kv['tour_cap'])//1024:>4d}K live={int(kv['live_max'])//1024:>4d}K",
                    flush=True,
                )


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("mode", choices=["exact", "screen", "confirm", "diag"])
    ap.add_argument("--rounds", type=int, default=3)
    args = ap.parse_args()
    if args.mode == "exact":
        cmd_exact()
    elif args.mode == "screen":
        out = RES / "stage1_screen.tsv"
        if out.exists():
            out.unlink()
        run_balanced(out, ["seq", "bz_w2", "pool_w2"], ARMS, args.rounds, "bench", seed=20261212)
    elif args.mode == "confirm":
        out = RES / "stage2_confirm.tsv"
        if out.exists():
            out.unlink()
        routes = ["seq", "bz_w1", "bz_w2", "bz_w3", "bz_w8", "bz_w8_s2", "pool_w2", "pool_w8"]
        arms = ["S", "C", "FT", "PA_MS1", "PA_PT", "PA_FB"]
        run_balanced(out, routes, arms, args.rounds, "bench", seed=20261213)
    elif args.mode == "diag":
        out = RES / "stage3_diag.tsv"
        if out.exists():
            out.unlink()
        routes = ["seq", "bz_w2", "bz_w8", "pool_w2", "pool_w8"]
        arms = ["C", "FT", "PA_MS1", "PA_PT", "PA_FB"]
        run_balanced(out, routes, arms, args.rounds, "diag", seed=20261214)


if __name__ == "__main__":
    main()
