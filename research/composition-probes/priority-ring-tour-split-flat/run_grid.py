"""Exactness, census, paired screening/confirmation, and diag runner for PriorityRingTour + SplitFlat."""

import json
import os
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "priority-ring" / "bin"
BZ2 = ROOT / "target" / "priority-ring" / "wikidata.bz2"
RAW = ROOT / "target" / "priority-ring" / "wikidata.raw"
RES = HERE / "results"
RES.mkdir(parents=True, exist_ok=True)


def run_one(binary: Path, arm: str, route: str, copies: int = 4, verify: bool = False, no_warmup: bool = False):
    """Execute one driver invocation via os.wait4 for exact per-process microsecond rusage."""
    cmd = [str(binary), arm, route, str(BZ2), str(copies), str(RAW) if verify else "-"]
    if no_warmup:
        cmd.append("--no-warmup")
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, ru = os.wait4(p.pid, 0)
    stdout = p.stdout.read()
    stderr = p.stderr.read()
    p.stdout.close()
    p.stderr.close()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"failed ({status}): {' '.join(cmd)}\nstdout: {stdout}\nstderr: {stderr}")
    line = stdout.strip().splitlines()[-1]
    kv = {}
    for tok in line.split():
        if "=" in tok:
            k, v = tok.split("=", 1)
            kv[k] = v
    kv["ru_utime_ms"] = f"{ru.ru_utime * 1000.0:.3f}"
    kv["ru_stime_ms"] = f"{ru.ru_stime * 1000.0:.3f}"
    kv["ru_cpu_ms"] = f"{(ru.ru_utime + ru.ru_stime) * 1000.0:.3f}"
    kv["ru_maxrss_kib"] = str(ru.ru_maxrss)
    kv["ru_minflt"] = str(ru.ru_minflt)
    kv["ru_nvcsw"] = str(ru.ru_nvcsw)
    kv["ru_nivcsw"] = str(ru.ru_nivcsw)
    return kv


def bin_for(arm: str, diag: bool = False) -> Path:
    if arm == "S":
        return BIN / "stock"
    return BIN / ("diag" if diag else "probe")


def cmd_verify():
    """Run test_edge + full Wikidata x4 byte-for-byte parity across key arms & routes."""
    print("=== Running test_edge ===", flush=True)
    r = subprocess.run([str(BIN / "test_edge")], check=True, capture_output=True, text=True)
    print(r.stdout.strip(), flush=True)

    arms = [
        "S", "C", "FT",
        "PR64", "PR128", "PR192", "PR256",
        "PR128_P12", "PR128_TH", "PR128_L6", "PR128_L4",
        "PR128_SF4", "PR192_SF4", "PR192_SFA", "SF4_LANES",
    ]
    routes = ["seq", "bz_w3", "pool_w3"]
    rows = []
    for arm in arms:
        # Full x4 verify on seq + bz_w3 + pool_w3 for primary arms, x1 verify on secondary ablations
        arm_routes = routes if arm in ("S", "FT", "PR128", "PR192", "PR128_P12", "PR128_TH", "PR192_SF4", "SF4_LANES") else ["seq"]
        copies = 4 if arm in ("S", "FT", "PR128", "PR192", "PR128_P12", "PR128_TH", "PR192_SF4", "SF4_LANES") else 1
        for route in arm_routes:
            kv = run_one(bin_for(arm), arm, route, copies=copies, verify=True, no_warmup=True)
            rows.append(kv)
            print(
                f"VERIFY PASS arm={arm:12s} route={route:7s} x{copies} wall={kv['wall_ms']}ms "
                f"open={kv['open']} tour={kv['tour']} lanes={kv['lanes']} fb={kv['fallbacks']} "
                f"ind_ovf={kv['ind_ovf']} evict={kv['evicted']} regen={kv['regen_visits']}",
                flush=True,
            )
    write_tsv(RES / "verify.tsv", rows)
    (RES / "exact.json").write_text(
        json.dumps({"test_edge": r.stdout.strip(), "verified_runs": len(rows)}, indent=2) + "\n"
    )


def cmd_census():
    """Stage 1 exact structural census across all 233 Wikidata Open blocks (x1, seq, no warmup)."""
    arms = [
        "C", "T_REF", "FT",
        "PR64", "PR128", "PR192", "PR256",
        "PR128_P12", "PR128_TH", "PR128_L6", "PR128_L4",
        "PR128_STOCK", "PR192_STOCK",
        "PR128_SF4", "PR192_SF4", "PR128_P12_SF4", "PR192_SFA",
        "SF0_LANES", "SF4_LANES", "SFA_LANES",
    ]
    rows = []
    for arm in arms:
        kv = run_one(bin_for(arm), arm, "seq", copies=1, verify=False, no_warmup=True)
        rows.append(kv)
        open_n = max(1, int(kv["open"]))
        print(
            f"CENSUS arm={arm:14s} open={kv['open']} tour={kv['tour']} ovf={kv['ind_ovf']} "
            f"ws={int(kv['ws_cap'])//1024:4d}K spell={int(kv['spell_cap'])//1024:3d}K "
            f"ref_t={int(kv['ref_tour_cap'])//1024:4d}K "
            f"pk_pg_avg={int(kv['sum_peak_pages'])/open_n:5.1f} pk_pg_max={kv['max_peak_pages']:>3s} "
            f"evict={kv['evicted']:>4s} regen={kv['regen_visits']:>8s} "
            f"sw={int(kv['phase_sw'])/open_n:4.1f} codes={int(kv['sum_codes'])/open_n:6.1f} "
            f"long_live={int(kv['sum_spell_live'])/open_n/1024:5.1f}K "
            f"scr_max={int(kv['max_scratch'])/1024:5.1f}K cpu={kv['ru_cpu_ms']}ms",
            flush=True,
        )
    write_tsv(RES / "census.tsv", rows)


def cmd_grid(name: str, arms: list[str], routes: list[str], start_round: int, end_round: int, copies: int = 4):
    """Run balanced randomized paired rounds and append/write TSV."""
    out_path = RES / f"{name}.tsv"
    existing = []
    if out_path.exists() and start_round > 1:
        lines = out_path.read_text().splitlines()
        hdr = lines[0].split("\t")
        for ln in lines[1:]:
            existing.append(dict(zip(hdr, ln.split("\t"))))

    rows = list(existing)
    for r in range(start_round, end_round + 1):
        rng = random.Random(20261212 * 100 + r)
        for route in routes:
            order = list(arms)
            rng.shuffle(order)
            for arm in order:
                kv = run_one(bin_for(arm), arm, route, copies=copies, verify=False, no_warmup=False)
                kv["round"] = str(r)
                rows.append(kv)
                print(
                    f"[{name} r{r}] {route:10s} {arm:12s} cpu={kv['ru_cpu_ms']:>8s}ms "
                    f"ticks={kv['ticks']:>4s} wall={kv['wall_ms']:>8s}ms "
                    f"hwm={kv['hwm_kib']:>7s}K mf={kv['minflt']:>6s} "
                    f"evict={kv['evicted']} ovf={kv['ind_ovf']}",
                    flush=True,
                )
        write_tsv(out_path, rows)


def cmd_diag(rounds: int = 3):
    """Stage + per-thread schedstat dissection across key routes."""
    arms = ["C", "FT", "PR128", "PR192", "PR128_P12", "PR192_SF4", "SF4_LANES"]
    routes = ["seq", "bz_w3", "bz_w8", "pool_w3", "pool_w8"]
    rows = []
    for r in range(1, rounds + 1):
        for route in routes:
            for arm in arms:
                kv = run_one(bin_for(arm, diag=True), arm, route, copies=4, verify=False, no_warmup=False)
                kv["round"] = str(r)
                rows.append(kv)
                print(
                    f"[diag r{r}] {route:8s} {arm:10s} cpu={kv['ru_cpu_ms']:>8s}ms "
                    f"ind={int(kv['d_induce'])/1e6:6.1f}ms walk={int(kv['d_walk'])/1e6:6.1f}ms "
                    f"scan={int(kv['d_scan_r'])/1e6:5.1f}ms work={int(kv['d_work_r'])/1e6:6.1f}ms "
                    f"hwm={kv['hwm_kib']}K",
                    flush=True,
                )
        write_tsv(RES / "diag.tsv", rows)


def write_tsv(path: Path, rows: list[dict]):
    if not rows:
        return
    keys = list(rows[0].keys())
    for r in rows:
        for k in r:
            if k not in keys:
                keys.append(k)
    with path.open("w", encoding="utf-8") as f:
        f.write("\t".join(keys) + "\n")
        for r in rows:
            f.write("\t".join(str(r.get(k, "")) for k in keys) + "\n")


def main():
    cmd = sys.argv[1]
    if cmd == "verify":
        cmd_verify()
    elif cmd == "census":
        cmd_census()
    elif cmd == "screen":
        r0 = int(sys.argv[2]) if len(sys.argv) > 2 else 1
        r1 = int(sys.argv[3]) if len(sys.argv) > 3 else 5
        arms = ["S", "FT", "PR128", "PR192", "PR128_P12", "PR128_TH", "PR192_SF4", "SF4_LANES"]
        routes = ["seq", "bz_w3", "bz_w8", "bz_w8_s16", "pool_w3", "pool_w8"]
        cmd_grid("screen", arms, routes, r0, r1, copies=4)
    elif cmd == "confirm":
        r0 = int(sys.argv[2]) if len(sys.argv) > 2 else 1
        r1 = int(sys.argv[3]) if len(sys.argv) > 3 else 7
        # Default confirmation arms (can be overridden via argv[4:])
        arms = sys.argv[4:] if len(sys.argv) > 4 else ["S", "FT", "PR192", "PR128", "PR192_SF4"]
        routes = ["seq", "bz_w1", "bz_w2", "bz_w3", "bz_w8", "bz_w8_s16", "pool_w1", "pool_w2", "pool_w3", "pool_w8"]
        cmd_grid("confirm", arms, routes, r0, r1, copies=4)
    elif cmd == "diag":
        rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 3
        cmd_diag(rounds)
    else:
        raise SystemExit(f"unknown subcommand: {cmd}")


if __name__ == "__main__":
    main()
