"""Run exactness verification, balanced paired grids, window sweep, and per-thread attribution."""

import os
import random
import subprocess
import sys
import time
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
BIN_DIR = ROOT / "target" / "pool-vs-reader-regime"
CORPUS = ROOT / "target" / "corpus" / "wikidata.bz2"
RAW = ROOT / "target" / "corpus" / "wikidata.raw"
RES_DIR = PROBE_DIR / "results"
RES_DIR.mkdir(parents=True, exist_ok=True)

BIN_MAP = {
    "S": BIN_DIR / "stock",
    "C": BIN_DIR / "expr",
    "T": BIN_DIR / "expr",
    "F": BIN_DIR / "flat",
    "FT": BIN_DIR / "flat",
}

TRACED_MAP = {
    "C": BIN_DIR / "traced_expr",
    "T": BIN_DIR / "traced_expr",
    "F": BIN_DIR / "traced_flat",
    "FT": BIN_DIR / "traced_flat",
}

EXPECTED_BYTES_X4 = 838_800_784
EXPECTED_BLOCKS_X4 = 1_724
EXPECTED_FOLD_X4 = 2207528678264994632


def run_child_rusage(cmd):
    """Run child process and return (stdout_str, rusage_dict) using os.wait4."""
    r_fd, w_fd = os.pipe()
    pid = os.fork()
    if pid == 0:
        os.close(r_fd)
        os.dup2(w_fd, 1)
        os.close(w_fd)
        os.execv(str(cmd[0]), [str(x) for x in cmd])
    os.close(w_fd)
    chunks = []
    with os.fdopen(r_fd, "rb") as f:
        while True:
            b = f.read(65536)
            if not b:
                break
            chunks.append(b)
    _, status, ru = os.wait4(pid, 0)
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(
            f"command failed (status={status}): {cmd}\n{b''.join(chunks).decode('utf-8', 'replace')}"
        )
    out = b"".join(chunks).decode("utf-8")
    return out, {
        "ru_utime_ms": ru.ru_utime * 1000.0,
        "ru_stime_ms": ru.ru_stime * 1000.0,
        "ru_maxrss_kib": ru.ru_maxrss,
        "ru_minflt": ru.ru_minflt,
        "ru_nvcsw": ru.ru_nvcsw,
        "ru_nivcsw": ru.ru_nivcsw,
    }


def verify_all():
    """Run byte-for-byte x4 and damaged-stream parity checks across all five arms."""
    out_path = RES_DIR / "verify.tsv"
    rows = [
        "kind\tmode\troute\tbytes\tblocks\tfold\topen_calls\ttours\tvisits\tmax_tape_B\tflat_fallbacks"
    ]
    for mode in ["S", "C", "F", "T", "FT"]:
        for route in ["seq", "bz_w3", "pool_w3"]:
            cmd = [BIN_MAP[mode], mode, route, CORPUS, "--copies", "4", "--verify", RAW]
            out, _ = run_child_rusage(cmd)
            line = out.strip().splitlines()[-1]
            assert line.startswith("VERIFY_OK\t"), line
            parts = line.split("\t")
            assert int(parts[3]) == EXPECTED_BYTES_X4, parts
            assert int(parts[4]) == EXPECTED_BLOCKS_X4, parts
            assert int(parts[5]) == EXPECTED_FOLD_X4, parts
            rows.append(line)
            print(line, flush=True)
        # Damage checks on each arm
        cmd = [BIN_MAP[mode], mode, "seq", CORPUS, "--damage"]
        out, _ = run_child_rusage(cmd)
        assert "DAMAGE_OK" in out, out
        print(f"DAMAGE_OK\t{mode}", flush=True)
    out_path.write_text("\n".join(rows) + "\n")


def run_regime_grid(start_round: int = 1, end_round: int = 5):
    """Run balanced randomized rounds across all five arms and nine routes."""
    routes = ["seq", "bz_w1", "bz_w2", "bz_w3", "bz_w8", "pool_w1", "pool_w2", "pool_w3", "pool_w8"]
    modes = ["S", "C", "F", "T", "FT"]
    out_path = RES_DIR / "regime_observations.tsv"
    header = (
        "round\torder\tts\tmode\troute\tslots\twall_ms\tutime_ticks\tstime_ticks\t"
        "main_exec_ms\tmain_delay_ms\tmain_pcount\thwm_KiB\tminflt\tmain_nvcsw\tmain_nivcsw\t"
        "bytes\tblocks\tfold\tworkers\tlazy\twindow\topen_calls\ttours\tvisits\tmax_tape_B\tflat_fallbacks\t"
        "ru_utime_ms\tru_stime_ms\tru_minflt\tru_nvcsw\tru_nivcsw"
    )
    if start_round == 1 or not out_path.exists():
        out_path.write_text(header + "\n")
    for r in range(start_round, end_round + 1):
        rng = random.Random(2026121203 + r * 1009)
        route_order = routes[:]
        rng.shuffle(route_order)
        round_lines = []
        for route in route_order:
            arm_order = modes[:]
            rng.shuffle(arm_order)
            for idx, mode in enumerate(arm_order):
                ts = int(time.time())
                cmd = [BIN_MAP[mode], mode, route, CORPUS, "--copies", "4"]
                out, ru = run_child_rusage(cmd)
                tline = [l for l in out.splitlines() if l.startswith("TIMED\t")][-1]
                parts = tline.split("\t")[1:]
                assert int(parts[13]) == EXPECTED_BYTES_X4, parts
                assert int(parts[14]) == EXPECTED_BLOCKS_X4, parts
                assert int(parts[15]) == EXPECTED_FOLD_X4, parts
                row = (
                    f"{r}\t{idx}\t{ts}\t"
                    + "\t".join(parts)
                    + f"\t{ru['ru_utime_ms']:.3f}\t{ru['ru_stime_ms']:.3f}\t"
                    + f"{ru['ru_minflt']}\t{ru['ru_nvcsw']}\t{ru['ru_nivcsw']}"
                )
                round_lines.append(row)
        with out_path.open("a") as f:
            f.write("\n".join(round_lines) + "\n")
        print(f"regime round {r}/{end_round} complete (+{len(round_lines)} rows)", flush=True)


def run_window_grid(start_round: int = 1, end_round: int = 5):
    """Sweep BzReader slots (1*W, 2*W, 4*W) across C, F, T, FT."""
    configs = [
        ("bz_w2", 2),
        ("bz_w2", 4),
        ("bz_w2", 8),
        ("bz_w3", 3),
        ("bz_w3", 6),
        ("bz_w3", 12),
        ("bz_w8", 8),
        ("bz_w8", 16),
        ("bz_w8", 32),
    ]
    modes = ["C", "F", "T", "FT"]
    out_path = RES_DIR / "window_observations.tsv"
    header = (
        "round\torder\tts\tmode\troute\tslots\twall_ms\tutime_ticks\tstime_ticks\t"
        "main_exec_ms\tmain_delay_ms\tmain_pcount\thwm_KiB\tminflt\tmain_nvcsw\tmain_nivcsw\t"
        "bytes\tblocks\tfold\tworkers\tlazy\twindow\topen_calls\ttours\tvisits\tmax_tape_B\tflat_fallbacks\t"
        "ru_utime_ms\tru_stime_ms\tru_minflt\tru_nvcsw\tru_nivcsw"
    )
    if start_round == 1 or not out_path.exists():
        out_path.write_text(header + "\n")
    for r in range(start_round, end_round + 1):
        rng = random.Random(2026121204 + r * 1009)
        cfg_order = configs[:]
        rng.shuffle(cfg_order)
        round_lines = []
        for route, slots in cfg_order:
            arm_order = modes[:]
            rng.shuffle(arm_order)
            for idx, mode in enumerate(arm_order):
                ts = int(time.time())
                cmd = [BIN_MAP[mode], mode, route, CORPUS, "--copies", "4", "--slots", str(slots)]
                out, ru = run_child_rusage(cmd)
                tline = [l for l in out.splitlines() if l.startswith("TIMED\t")][-1]
                parts = tline.split("\t")[1:]
                assert int(parts[13]) == EXPECTED_BYTES_X4, parts
                assert int(parts[14]) == EXPECTED_BLOCKS_X4, parts
                assert int(parts[15]) == EXPECTED_FOLD_X4, parts
                row = (
                    f"{r}\t{idx}\t{ts}\t"
                    + "\t".join(parts)
                    + f"\t{ru['ru_utime_ms']:.3f}\t{ru['ru_stime_ms']:.3f}\t"
                    + f"{ru['ru_minflt']}\t{ru['ru_nvcsw']}\t{ru['ru_nivcsw']}"
                )
                round_lines.append(row)
        with out_path.open("a") as f:
            f.write("\n".join(round_lines) + "\n")
        print(f"window round {r}/{end_round} complete (+{len(round_lines)} rows)", flush=True)


def run_trace_grid(start_round: int = 1, end_round: int = 3):
    """Collect per-thread schedstat and stage timings via traced binaries."""
    routes = ["seq", "bz_w1", "bz_w2", "bz_w3", "bz_w8", "pool_w1", "pool_w2", "pool_w3", "pool_w8"]
    modes = ["C", "F", "T", "FT"]
    out_path = RES_DIR / "trace_attribution.tsv"
    header = (
        "round\tmode\troute\twall_ms\thwm_KiB\tminflt\t"
        "main_exec_ms\tmain_delay_ms\tfeeder_exec_ms\tfeeder_delay_ms\t"
        "scanner_exec_ms\tscanner_delay_ms\tworker_exec_ms\tworker_delay_ms\t"
        "worker_nvcsw\tworker_nivcsw\tscanner_nvcsw\tscanner_nivcsw\t"
        "scan_work_ms\tscan_wait_ms\twork_decode_ms\twork_wait_ms\t"
        "pool_scan_ms\tpool_decode_ms\tpool_wait_ms\tpool_finder_ms"
    )
    if start_round == 1 or not out_path.exists():
        out_path.write_text(header + "\n")
    for r in range(start_round, end_round + 1):
        round_lines = []
        for route in routes:
            for mode in modes:
                cmd = [TRACED_MAP[mode], mode, route, CORPUS, "--copies", "4", "--trace"]
                out, _ = run_child_rusage(cmd)
                tline = [l for l in out.splitlines() if l.startswith("TIMED\t")][-1].split("\t")
                sline = [l for l in out.splitlines() if l.startswith("STAGES\t")][-1].split("\t")
                stages = dict(kv.split("=") for kv in sline[3:])
                role_agg = {}
                for l in out.splitlines():
                    if not l.startswith("THREAD\t"):
                        continue
                    p = l.split("\t")
                    role = p[3]
                    kv = dict(x.split("=") for x in p[4:])
                    agg = role_agg.setdefault(
                        role, {"exec": 0.0, "delay": 0.0, "nvcsw": 0, "nivcsw": 0}
                    )
                    agg["exec"] += float(kv["exec_ms"])
                    agg["delay"] += float(kv["delay_ms"])
                    agg["nvcsw"] += int(kv["nvcsw"])
                    agg["nivcsw"] += int(kv["nivcsw"])
                wrole = "pool-worker" if route.startswith("pool_") else "worker"
                m = role_agg.get("main", {"exec": 0.0, "delay": 0.0})
                f = role_agg.get("feeder", {"exec": 0.0, "delay": 0.0})
                sc = role_agg.get("scanner", {"exec": 0.0, "delay": 0.0, "nvcsw": 0, "nivcsw": 0})
                wk = role_agg.get(wrole, {"exec": 0.0, "delay": 0.0, "nvcsw": 0, "nivcsw": 0})
                row = (
                    f"{r}\t{mode}\t{route}\t{tline[4]}\t{tline[10]}\t{tline[11]}\t"
                    f"{m['exec']:.3f}\t{m['delay']:.3f}\t{f['exec']:.3f}\t{f['delay']:.3f}\t"
                    f"{sc['exec']:.3f}\t{sc['delay']:.3f}\t{wk['exec']:.3f}\t{wk['delay']:.3f}\t"
                    f"{wk['nvcsw']}\t{wk['nivcsw']}\t{sc['nvcsw']}\t{sc['nivcsw']}\t"
                    f"{stages['scan_work']}\t{stages['scan_wait']}\t{stages['work_decode']}\t{stages['work_wait']}\t"
                    f"{stages['pool_scan']}\t{stages['pool_decode']}\t{stages['pool_wait']}\t{stages['pool_finder']}"
                )
                round_lines.append(row)
        with out_path.open("a") as f:
            f.write("\n".join(round_lines) + "\n")
        print(f"trace round {r}/{end_round} complete (+{len(round_lines)} rows)", flush=True)


if __name__ == "__main__":
    args = sys.argv[1:]
    if not args:
        verify_all()
        run_regime_grid(1, 5)
        run_window_grid(1, 5)
        run_trace_grid(1, 3)
    else:
        cmd = args[0]
        s = int(args[1]) if len(args) > 1 else 1
        e = int(args[2]) if len(args) > 2 else s
        if cmd == "verify":
            verify_all()
        elif cmd == "regime":
            run_regime_grid(s, e)
        elif cmd == "window":
            run_window_grid(s, e)
        elif cmd == "trace":
            run_trace_grid(s, e)
        else:
            raise SystemExit(f"unknown command: {cmd}")
