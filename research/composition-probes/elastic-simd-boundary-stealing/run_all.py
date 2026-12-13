"""Run frozen H1, H2, H3 experiments and record raw TSV/JSON results under results/."""

import json
import platform
import random
import statistics
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "elastic-simd-boundary-stealing"
RES = PROBE_DIR / "results"
RES.mkdir(parents=True, exist_ok=True)

WIKI1 = OUT / "corpus" / "wikidata.bz2"
WIKI4 = OUT / "corpus" / "wikidata_x4.bz2"
BIN_STOCK = OUT / "ews-stock"
BIN_FT = OUT / "ews-ft"

WANT_BYTES = 838_800_784
WANT_FOLD = 2_207_528_678_264_994_632


def run_cmd(args, capture=True):
    return subprocess.run(args, check=True, text=True, capture_output=capture)


def record_host():
    cpu_model = ""
    with open("/proc/cpuinfo") as f:
        for line in f:
            if line.startswith("model name"):
                cpu_model = line.split(":", 1)[1].strip()
                break
    git_head = run_cmd(["git", "rev-parse", "HEAD"]).stdout.strip()
    rustc_v = run_cmd(["rustc", "--version"]).stdout.strip()
    info = {
        "machine": platform.machine(),
        "processor": cpu_model,
        "nproc": int(run_cmd(["nproc"]).stdout.strip()),
        "kernel": platform.release(),
        "rustc": rustc_v,
        "git_head": git_head,
        "wikidata_sha256": run_cmd(["sha256sum", str(WIKI1)]).stdout.split()[0],
        "wikidata_x4_sha256": run_cmd(["sha256sum", str(WIKI4)]).stdout.split()[0],
    }
    (RES / "host.json").write_text(json.dumps(info, indent=2) + "\n")
    return info


def run_verify():
    print("=== Running 100% Exactness & Malformed-Input Verification ===", flush=True)
    r_stock = run_cmd([str(BIN_STOCK), "verify", str(WIKI1), str(WIKI4)])
    r_ft = run_cmd([str(BIN_FT), "verify", str(WIKI1), str(WIKI4)])
    (RES / "verify.log").write_text(
        "=== ews-stock ===\n" + r_stock.stdout + "\n=== ews-ft ===\n" + r_ft.stdout
    )
    print(r_stock.stdout, flush=True)
    print("FT verify passed!", flush=True)


def run_h1():
    print("=== Running H1: Exact-Shift SIMD Discovery (11 paired rounds) ===", flush=True)
    r = run_cmd([str(BIN_STOCK), "bench-h1", str(WIKI4)])
    (RES / "h1_discovery.tsv").write_text(r.stdout)
    (RES / "h1_header_filter.log").write_text(r.stderr)
    print(r.stderr.strip(), flush=True)


def run_h2():
    print("=== Running H2: Compact SymU8 vs Shipped Vec<u16> (9 paired rounds) ===", flush=True)
    r = run_cmd([str(BIN_STOCK), "bench-h2", str(WIKI4)])
    (RES / "h2_symu8.tsv").write_text(r.stdout)


def run_h3():
    print("=== Running H3: End-to-End Architecture Matrix (7 randomized rounds) ===", flush=True)
    rng = random.Random(20261212)
    archs = ["bz", "bz2w", "p_wide", "p_tight", "ews_u8", "ews_stream"]
    # Non-oversubscribed W={1,2} plus concurrency/RSS/stall matrix W={3,8}
    workers_list = [1, 2, 3, 8]
    # 7 rounds for Stock C on all W; 5 rounds for FT on W={2,8} (focusing on Tour/FT transfer!)
    rows = []
    header = [
        "variant",
        "round",
        "arch",
        "workers",
        "wall_ms",
        "user_ms",
        "sys_ms",
        "cpu_ms",
        "vm_hwm_kib",
        "minflt",
        "discovery_ms",
        "cands_found",
        "cands_filtered",
        "blocks",
        "fused_local",
        "stolen_scans",
        "stolen_consumed",
        "stolen_wasted",
        "hol_stalls",
        "peak_out_bufs",
        "peak_out_bytes",
        "peak_sym_pkts",
        "peak_sym_bytes",
        "worker_run_ms",
        "worker_wait_ms",
        "worker_scan_ms",
        "worker_invert_ms",
        "caller_run_ms",
        "caller_wait_ms",
        "epochs",
        "fallback",
    ]

    schedule = []
    for r_idx in range(7):
        cells = [("stock", a, w) for w in workers_list for a in archs]
        rng.shuffle(cells)
        for v, a, w in cells:
            schedule.append((v, r_idx, a, w))
    for r_idx in range(5):
        cells = [("ft", a, w) for w in (2, 8) for a in archs]
        rng.shuffle(cells)
        for v, a, w in cells:
            schedule.append((v, r_idx, a, w))

    # Also add p_tight_d0 at W=2 (3 rounds) to isolate D4 vs D0 inside the exact same EWS engine!
    for r_idx in range(3):
        schedule.append(("stock", r_idx, "p_tight_d0", 2))

    total_runs = len(schedule)
    for idx, (variant, r_idx, arch, w) in enumerate(schedule, 1):
        exe = BIN_STOCK if variant == "stock" else BIN_FT
        res = run_cmd([str(exe), "bench-h3", arch, str(w), str(WIKI4)])
        obj = json.loads(res.stdout.strip())
        assert obj["out_bytes"] == WANT_BYTES, f"bytes mismatch: {obj}"
        assert obj["fold"] == WANT_FOLD, f"fold mismatch: {obj}"
        assert not obj["fallback"], f"unexpected fallback on valid wikidata_x4: {obj}"
        obj["variant"] = variant
        obj["round"] = r_idx
        rows.append(obj)
        if idx % 20 == 0 or idx == total_runs:
            print(f"  H3 progress: {idx}/{total_runs} trials verified & recorded", flush=True)

    with (RES / "h3_matrix.tsv").open("w") as f:
        f.write("\t".join(header) + "\n")
        for obj in rows:
            f.write("\t".join(str(obj[k]) for k in header) + "\n")


def run_trace_blocks():
    print("=== Recording Per-Block Traces (Stock C and FT) for H4 Discrete-Event Replay ===", flush=True)
    run_cmd([str(BIN_STOCK), "trace-blocks", str(WIKI4), str(RES / "blocks_stock.tsv")])
    run_cmd([str(BIN_FT), "trace-blocks", str(WIKI4), str(RES / "blocks_ft.tsv")])


def main():
    mode = set(sys.argv[1:]) or {"host", "verify", "h1", "h2", "h3", "trace"}
    if "host" in mode:
        record_host()
    if "verify" in mode:
        run_verify()
    if "h1" in mode:
        run_h1()
    if "h2" in mode:
        run_h2()
    if "h3" in mode:
        run_h3()
    if "trace" in mode:
        run_trace_blocks()
    print("=== ALL REQUESTED RUNS COMPLETE ===", flush=True)


if __name__ == "__main__":
    main()
