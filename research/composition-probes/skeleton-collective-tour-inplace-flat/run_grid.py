"""Balanced paired runner, exactness verifier, and statistical analyzer for skeleton-collective-tour-inplace-flat."""

import bz2
import hashlib
import os
import random
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA_DIR = ROOT / "target" / "skel-tour"
BIN_DIR = DATA_DIR / "bin"
RES_DIR = HERE / "results"
BZ2_PATH = DATA_DIR / "wikidata.bz2"
RAW_PATH = DATA_DIR / "wikidata.raw"

PINNED_BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
PINNED_RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
PINNED_X4_FOLD = 2207528678264994632
PINNED_X4_BYTES = 838800784
PINNED_X4_BLOCKS = 1724


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def ensure_corpus() -> None:
    if not BZ2_PATH.exists():
        sys.exit(f"missing {BZ2_PATH}")
    got = sha256_file(BZ2_PATH)
    if got != PINNED_BZ2_SHA:
        sys.exit(f"wikidata.bz2 SHA mismatch: {got} != {PINNED_BZ2_SHA}")
    if not RAW_PATH.exists():
        print("Decompressing pinned wikidata.bz2 via Python bz2 -> wikidata.raw ...", flush=True)
        raw = bz2.decompress(BZ2_PATH.read_bytes())
        RAW_PATH.write_bytes(raw)
    got_raw = sha256_file(RAW_PATH)
    if got_raw != PINNED_RAW_SHA:
        sys.exit(f"wikidata.raw SHA mismatch: {got_raw} != {PINNED_RAW_SHA}")


def run_driver(arm: str, route: str, copies: int, warmups: int, check_raw: bool = False, diag: bool = False) -> dict:
    if arm == "S" and not diag:
        exe = BIN_DIR / "stock"
    else:
        exe = BIN_DIR / ("diag" if diag else "probe")
    cmd = [str(exe), str(BZ2_PATH), str(copies), route, arm, str(warmups)]
    if check_raw:
        cmd.append(str(RAW_PATH))
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, ru = os.wait4(proc.pid, 0)
    stdout = proc.stdout.read()
    stderr = proc.stderr.read()
    proc.stdout.close()
    proc.stderr.close()
    if status != 0:
        raise RuntimeError(f"{arm} {route} failed (status={status}):\n{stderr}\n{stdout}")
    line = [ln for ln in stdout.splitlines() if ln.startswith("RESULT ")][-1]
    kv = {"arm": arm}
    for tok in line.split()[1:]:
        k, v = tok.split("=", 1)
        try:
            kv[k] = int(v)
        except ValueError:
            kv[k] = v
    kv["ru_utime_ms"] = round(ru.ru_utime * 1000.0, 3)
    kv["ru_stime_ms"] = round(ru.ru_stime * 1000.0, 3)
    kv["ru_cpu_ms"] = round((ru.ru_utime + ru.ru_stime) * 1000.0, 3)
    kv["ru_maxrss_kib"] = int(ru.ru_maxrss)
    return kv


def cmd_verify(arms: list[str]) -> None:
    ensure_corpus()
    RES_DIR.mkdir(parents=True, exist_ok=True)
    rows = []
    # 1. Edge + 45 damaged streams across all 12 overlay modes
    edge_bin = BIN_DIR / "test_edge"
    if edge_bin.exists():
        out = subprocess.check_output([str(edge_bin)], text=True).strip()
        print(out, flush=True)
        assert "ALL_EDGE_TESTS_PASSED" in out, out
        (RES_DIR / "test_edge.txt").write_text(out + "\n", encoding="utf-8")
    # 2. Full Wikidata x4 byte-for-byte parity across seq, bz_w2, pool_w2
    for arm in arms:
        for route in ("seq", "bz_w2", "pool_w2"):
            r = run_driver(arm, route, copies=4, warmups=0, check_raw=True, diag=False)
            assert r["bytes"] == PINNED_X4_BYTES, f"{arm} {route} bytes mismatch"
            assert r["blocks"] == PINNED_X4_BLOCKS, f"{arm} {route} blocks mismatch"
            assert r["sum"] == PINNED_X4_FOLD, f"{arm} {route} fold mismatch"
            assert r["fallback"] == 0, f"{arm} {route} pool fallback!"
            print(
                f"[PARITY {arm:14s} {route:7s}] OK bytes={r['bytes']} sum={r['sum']} "
                f"calls={r['calls']} tours={r['tours']} skel={r['skel']} lanes={r['lanes']} "
                f"ovf={r['flat_ovf']} tour_cap={r['tour_cap']} spell_cap={r['spell_cap']} scratch_cap={r['scratch_cap']}",
                flush=True,
            )
            rows.append(r)
    tsv = RES_DIR / "verify.tsv"
    cols = [
        "arm", "route", "bytes", "blocks", "sum", "calls", "flat_used", "flat_ovf",
        "tours", "skel", "lanes", "fb_walk", "visits", "tour_cap", "spell_cap",
        "scratch_cap", "edges_cap", "inline_cap", "hwm_kib", "ru_cpu_ms",
    ]
    with tsv.open("w", encoding="utf-8") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join(str(r[c]) for c in cols) + "\n")
    print(f"Wrote {tsv} ({len(rows)} verified x4 runs)", flush=True)


def cmd_diag(arms: list[str], reps: int, routes: list[str]) -> None:
    ensure_corpus()
    RES_DIR.mkdir(parents=True, exist_ok=True)
    rows = []
    for rep in range(1, reps + 1):
        for route in routes:
            for arm in arms:
                r = run_driver(arm, route, copies=4, warmups=1, check_raw=False, diag=True)
                assert r["sum"] == PINNED_X4_FOLD
                r["rep"] = rep
                r["arm"] = arm
                rows.append(r)
                print(
                    f"[DIAG r={rep} {arm:14s} {route:7s}] cpu={r['ru_cpu_ms']:7.1f}ms "
                    f"induce={r['induce_ns']/1e6:6.1f}ms wire={r['wire_ns']/1e6:5.1f}ms "
                    f"walk={r['walk_ns']/1e6:6.1f}ms (p1={r['walk_p1_ns']/1e6:5.1f} p2={r['walk_p2_ns']/1e6:5.1f}) "
                    f"hwm={r['hwm_kib']}KiB",
                    flush=True,
                )
    tsv = RES_DIR / "diag.tsv"
    cols = [
        "rep", "arm", "route", "wall_ns", "ticks", "ru_cpu_ms", "ru_utime_ms", "ru_stime_ms",
        "hwm_kib", "minflt", "main_run_ns", "main_wait_ns",
        "scan_ns", "decode_ns", "pass1_ns", "induce_ns", "wire_ns", "walk_ns", "walk_p1_ns", "walk_p2_ns",
        "scan_run_ns", "scan_wait_ns", "work_run_ns", "work_wait_ns", "magic_run_ns", "magic_wait_ns",
        "calls", "tours", "skel", "lanes", "tour_cap", "spell_cap", "scratch_cap", "edges_cap", "inline_cap",
        "sum_tape_stop", "max_tape_peak", "sum_final_spell", "max_final_spell",
        "tail_ext", "tail_recl", "bytes_saved", "long_bands", "long_dedup", "long_shares",
        "sum_codes", "max_codes", "waves",
        "b0_c", "b0_ns", "b0_m", "b1_c", "b1_ns", "b1_m", "b2_c", "b2_ns", "b2_m", "b3_c", "b3_ns", "b3_m",
    ]
    with tsv.open("w", encoding="utf-8") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join(str(r[c]) for c in cols) + "\n")
    print(f"Wrote {tsv} ({len(rows)} diag rows)", flush=True)


def cmd_grid(out_name: str, arms: list[str], routes: list[str], rounds: int, seed: int) -> None:
    ensure_corpus()
    RES_DIR.mkdir(parents=True, exist_ok=True)
    rng = random.Random(seed)
    tsv = RES_DIR / f"{out_name}.tsv"
    cols = [
        "round", "order", "route", "arm", "wall_ns", "ticks", "ru_cpu_ms", "ru_utime_ms",
        "ru_stime_ms", "hwm_kib", "minflt", "main_run_ns", "main_wait_ns",
        "calls", "tours", "skel", "lanes", "tour_cap", "spell_cap", "scratch_cap",
    ]
    rows = []
    for rnd in range(1, rounds + 1):
        for route in routes:
            perm = list(arms)
            rng.shuffle(perm)
            for idx, arm in enumerate(perm, 1):
                r = run_driver(arm, route, copies=4, warmups=1, check_raw=False)
                assert r["sum"] == PINNED_X4_FOLD, f"fold mismatch {arm} {route}"
                r["round"] = rnd
                r["order"] = idx
                rows.append(r)
                print(
                    f"[{out_name} r={rnd}/{rounds} {route:7s} {arm:14s}] "
                    f"cpu={r['ru_cpu_ms']:7.1f}ms ticks={r['ticks']:3d} "
                    f"wall={r['wall_ns']/1e6:7.1f}ms hwm={r['hwm_kib']:6d}KiB minflt={r['minflt']}",
                    flush=True,
                )
    with tsv.open("w", encoding="utf-8") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join(str(r[c]) for c in cols) + "\n")
    print(f"Wrote {tsv} ({len(rows)} rows)", flush=True)
    summarize_grid(tsv, "S")


def summarize_grid(tsv: Path, baseline: str = "S") -> None:
    lines = tsv.read_text(encoding="utf-8").splitlines()
    hdr = lines[0].split("\t")
    data = [dict(zip(hdr, ln.split("\t"))) for ln in lines[1:]]
    routes = list(dict.fromkeys(r["route"] for r in data))
    arms = list(dict.fromkeys(r["arm"] for r in data))
    by_key = {(r["route"], int(r["round"]), r["arm"]): r for r in data}
    rounds = sorted({int(r["round"]) for r in data})
    print(f"\n=== SUMMARY {tsv.name} (baseline={baseline}, rounds={len(rounds)}) ===")
    print(
        f"{'Route':8s} {'Arm':14s} {'MedCPU':>8s} {'CPU/S':>7s} {'[min,max]':>17s} "
        f"{'Wins':>5s} {'Ticks/S':>7s} {'Wall/S':>7s} {'MedHWM':>8s} {'RSS/S':>7s}"
    )
    for route in routes:
        for arm in arms:
            cpus = [float(by_key[(route, rnd, arm)]["ru_cpu_ms"]) for rnd in rounds]
            hwms = [int(by_key[(route, rnd, arm)]["hwm_kib"]) for rnd in rounds]
            cpu_ratios = [
                float(by_key[(route, rnd, arm)]["ru_cpu_ms"]) / float(by_key[(route, rnd, baseline)]["ru_cpu_ms"])
                for rnd in rounds
            ]
            tick_ratios = [
                int(by_key[(route, rnd, arm)]["ticks"]) / max(1, int(by_key[(route, rnd, baseline)]["ticks"]))
                for rnd in rounds
            ]
            wall_ratios = [
                int(by_key[(route, rnd, arm)]["wall_ns"]) / int(by_key[(route, rnd, baseline)]["wall_ns"])
                for rnd in rounds
            ]
            rss_ratios = [
                int(by_key[(route, rnd, arm)]["hwm_kib"]) / int(by_key[(route, rnd, baseline)]["hwm_kib"])
                for rnd in rounds
            ]
            wins = sum(1 for x in cpu_ratios if x < 1.0)
            print(
                f"{route:8s} {arm:14s} {statistics.median(cpus):8.1f} {statistics.median(cpu_ratios):7.4f} "
                f"[{min(cpu_ratios):.4f},{max(cpu_ratios):.4f}] {wins:2d}/{len(rounds):<2d} "
                f"{statistics.median(tick_ratios):7.4f} {statistics.median(wall_ratios):7.4f} "
                f"{int(statistics.median(hwms)):8d} {statistics.median(rss_ratios):7.4f}"
            )


def main() -> None:
    cmd = sys.argv[1]
    if cmd == "verify":
        cmd_verify(sys.argv[2:])
    elif cmd == "diag":
        reps = int(sys.argv[2])
        routes = sys.argv[3].split(",")
        arms = sys.argv[4:]
        cmd_diag(arms, reps, routes)
    elif cmd == "grid":
        out_name = sys.argv[2]
        rounds = int(sys.argv[3])
        routes = sys.argv[4].split(",")
        arms = sys.argv[5:]
        cmd_grid(out_name, arms, routes, rounds, seed=20261212)
    elif cmd == "summarize":
        summarize_grid(Path(sys.argv[2]), sys.argv[3] if len(sys.argv) > 3 else "S")
    else:
        sys.exit(f"unknown cmd: {cmd}")


if __name__ == "__main__":
    main()
