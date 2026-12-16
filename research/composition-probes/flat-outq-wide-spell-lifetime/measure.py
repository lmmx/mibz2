#!/usr/bin/env python3
"""Tier 1 (deterministic Callgrind) + Tier 2 (paired os.wait4 full-LTO) runner for flat-outq-wide-spell-lifetime."""
from __future__ import annotations

import math
import os
import re
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RESULTS = HERE / "results"
CORPORA = ROOT / "target" / "corpora"

T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
    8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145,
    15: 2.131, 16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
}


def build_arms(arms: list[str], fat_lto: bool = False, tag: str = "staged") -> dict[str, Path]:
    stage_py = HERE / "stage.py"
    tdir = ROOT / "target" / (f"probe-target-{tag}")
    exes: dict[str, Path] = {}
    for arm in arms:
        dest = ROOT / "target" / tag / arm
        cmd = [sys.executable, str(stage_py), arm, str(dest)]
        if fat_lto:
            cmd.append("--fat-lto")
        subprocess.run(cmd, check=True)
        env = os.environ.copy()
        env["CARGO_TARGET_DIR"] = str(tdir)
        env["RUSTUP_AUTO_INSTALL"] = "0"
        subprocess.run(
            [
                "cargo", "build",
                "--manifest-path", str(dest / "Cargo.toml"),
                "--release", "--locked",
                "--example", "comp_driver",
            ],
            env=env,
            check=True,
        )
        exe = dest / "comp_driver"
        shutil.copy2(tdir / "release" / "examples" / "comp_driver", exe)
        exes[arm] = exe
    return exes


def run_wait4(cmd: list[str]) -> tuple[str, dict[str, float]]:
    t0 = time.monotonic_ns()
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, rusage = os.wait4(p.pid, 0)
    wall_ns = time.monotonic_ns() - t0
    out = p.stdout.read() if p.stdout else ""
    err = p.stderr.read() if p.stderr else ""
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"cmd failed ({status}): {cmd}\nstderr:\n{err}\nstdout:\n{out}")
    m = re.search(r"bytes=(\d+)\s+hash=(0x[0-9a-f]+)\s+api_ns=(\d+)", out)
    if not m:
        raise RuntimeError(f"unexpected driver output: {out!r}")
    metrics = {
        "bytes": int(m.group(1)),
        "hash": m.group(2),
        "api_ms": int(m.group(3)) / 1e6,
        "wall_ms": wall_ns / 1e6,
        "cpu_ms": (rusage.ru_utime + rusage.ru_stime) * 1e3,
        "utime_ms": rusage.ru_utime * 1e3,
        "stime_ms": rusage.ru_stime * 1e3,
        "rss_kib": rusage.ru_maxrss,
        "minflt": rusage.ru_minflt,
    }
    return out.strip(), metrics


def gmean_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mean = sum(logs) / n
    if n < 2:
        g = math.exp(mean)
        return g, g, g
    sd = statistics.stdev(logs)
    se = sd / math.sqrt(n)
    t = T95.get(n - 1, 1.96)
    return math.exp(mean), math.exp(mean - t * se), math.exp(mean + t * se)


def parse_callgrind(path: Path) -> dict[str, int]:
    events: list[str] = []
    summary: list[int] = []
    for ln in path.read_text().splitlines():
        if ln.startswith("events:"):
            events = ln.split(":", 1)[1].strip().split()
        elif ln.startswith("summary:"):
            summary = [int(x) for x in ln.split(":", 1)[1].strip().split()]
    if not events or not summary:
        raise RuntimeError(f"missing summary in {path}")
    return dict(zip(events, summary))


def run_callgrind(arms: list[str], routes: list[tuple[str, list[str]]], tag: str = "staged") -> None:
    RESULTS.mkdir(parents=True, exist_ok=True)
    cg_dir = ROOT / "target" / "callgrind"
    cg_dir.mkdir(parents=True, exist_ok=True)
    out_tsv = RESULTS / "tier1_callgrind.tsv"
    cols = ["Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bc", "Bcm"]
    rows = []
    header = ["route", "arm", "bytes", "hash"] + cols
    for route_name, extra_args in routes:
        base_vals: dict[str, int] | None = None
        print(f"\n=== Tier 1 Callgrind: {route_name} ===", flush=True)
        for arm in arms:
            exe = ROOT / "target" / tag / arm / "comp_driver"
            cg_file = cg_dir / f"{route_name}_{arm}.cg"
            cmd = [
                "valgrind", "--tool=callgrind",
                "--cache-sim=yes", "--branch-sim=yes",
                "--LL=2097152,16,64",
                f"--callgrind-out-file={cg_file}",
                str(exe), *extra_args,
            ]
            p = subprocess.run(cmd, capture_output=True, text=True, check=True)
            m = re.search(r"bytes=(\d+)\s+hash=(0x[0-9a-f]+)", p.stdout)
            assert m, f"bad output: {p.stdout}"
            b_cnt, h_val = int(m.group(1)), m.group(2)
            ev = parse_callgrind(cg_file)
            if base_vals is None:
                base_vals = ev
            row = [route_name, arm, str(b_cnt), h_val] + [str(ev.get(c, 0)) for c in cols]
            rows.append(row)
            d_ir = (ev["Ir"] / base_vals["Ir"] - 1.0) * 100.0
            d_dw = (ev["Dw"] / base_vals["Dw"] - 1.0) * 100.0
            d_dlmw = (ev["DLmw"] / base_vals["DLmw"] - 1.0) * 100.0 if base_vals["DLmw"] else 0.0
            d_bcm = (ev["Bcm"] / base_vals["Bcm"] - 1.0) * 100.0 if base_vals["Bcm"] else 0.0
            print(
                f"  {arm:12s}: Ir={ev['Ir']/1e6:7.2f}M ({d_ir:+6.2f}%)  "
                f"Dr={ev['Dr']/1e6:6.2f}M  Dw={ev['Dw']/1e6:6.2f}M ({d_dw:+6.2f}%)  "
                f"D1mr={ev['D1mr']/1e6:5.2f}M  D1mw={ev['D1mw']/1e6:5.2f}M  "
                f"DLmw={ev['DLmw']/1e3:6.1f}K ({d_dlmw:+6.2f}%)  "
                f"Bcm={ev['Bcm']/1e6:5.2f}M ({d_bcm:+6.2f}%)  hash={h_val}",
                flush=True,
            )
    with out_tsv.open("w") as f:
        f.write("\t".join(header) + "\n")
        for r in rows:
            f.write("\t".join(r) + "\n")
    print(f"\nWrote {out_tsv}")


def run_paired(
    control: str,
    cands: list[str],
    route_name: str,
    driver_args: list[str],
    rounds: int,
    out_tsv: Path,
    tag: str = "staged",
) -> None:
    RESULTS.mkdir(parents=True, exist_ok=True)
    arms = [control] + cands
    exes = {a: ROOT / "target" / tag / a / "comp_driver" for a in arms}
    # Warmup 1 pass per arm
    ref_hash = None
    ref_bytes = None
    for a in arms:
        _, m = run_wait4([str(exes[a]), *driver_args])
        if ref_hash is None:
            ref_hash, ref_bytes = m["hash"], m["bytes"]
        else:
            assert m["hash"] == ref_hash and m["bytes"] == ref_bytes, f"parity mismatch on {a}"

    raw_rows = []
    by_arm: dict[str, list[dict[str, float]]] = {a: [] for a in arms}
    for r in range(rounds):
        order = arms if (r % 2 == 0) else list(reversed(arms))
        for a in order:
            _, m = run_wait4([str(exes[a]), *driver_args])
            assert m["hash"] == ref_hash and m["bytes"] == ref_bytes
            by_arm[a].append(m)
            raw_rows.append((r, a, m))

    with out_tsv.open("w") as f:
        f.write("round\tarm\tapi_ms\twall_ms\tcpu_ms\tutime_ms\tstime_ms\trss_kib\tminflt\tbytes\thash\n")
        for r, a, m in raw_rows:
            f.write(
                f"{r}\t{a}\t{m['api_ms']:.3f}\t{m['wall_ms']:.3f}\t{m['cpu_ms']:.3f}\t"
                f"{m['utime_ms']:.3f}\t{m['stime_ms']:.3f}\t{int(m['rss_kib'])}\t{int(m['minflt'])}\t"
                f"{int(m['bytes'])}\t{m['hash']}\n"
            )

    print(f"\n=== Tier 2 Paired ({route_name}, {rounds} reversed rounds, bytes={ref_bytes}, hash={ref_hash}) ===")
    ctrl_rows = by_arm[control]
    ctrl_cpu = statistics.median([x["cpu_ms"] for x in ctrl_rows])
    ctrl_api = statistics.median([x["api_ms"] for x in ctrl_rows])
    ctrl_rss = statistics.median([x["rss_kib"] for x in ctrl_rows]) / 1024.0
    ctrl_flt = statistics.median([x["minflt"] for x in ctrl_rows])
    print(f"  {control:12s}: med_cpu={ctrl_cpu:7.1f} ms  med_api={ctrl_api:7.1f} ms  rss={ctrl_rss:5.1f} MiB  minflt={int(ctrl_flt)}")
    for c in cands:
        c_rows = by_arm[c]
        cpu_ratios = [c_rows[i]["cpu_ms"] / ctrl_rows[i]["cpu_ms"] for i in range(rounds)]
        api_ratios = [c_rows[i]["api_ms"] / ctrl_rows[i]["api_ms"] for i in range(rounds)]
        g_cpu, lo_cpu, hi_cpu = gmean_ci(cpu_ratios)
        g_api, lo_api, hi_api = gmean_ci(api_ratios)
        wins_cpu = sum(1 for r in cpu_ratios if r < 1.0)
        wins_api = sum(1 for r in api_ratios if r < 1.0)
        c_cpu = statistics.median([x["cpu_ms"] for x in c_rows])
        c_api = statistics.median([x["api_ms"] for x in c_rows])
        c_rss = statistics.median([x["rss_kib"] for x in c_rows]) / 1024.0
        c_flt = statistics.median([x["minflt"] for x in c_rows])
        d_flt = (c_flt / ctrl_flt - 1.0) * 100.0 if ctrl_flt else 0.0
        print(
            f"  {c:12s}: CPU {g_cpu:.4f} [{lo_cpu:.4f}, {hi_cpu:.4f}] ({wins_cpu}/{rounds}, med {c_cpu:.1f} ms) | "
            f"API {g_api:.4f} [{lo_api:.4f}, {hi_api:.4f}] ({wins_api}/{rounds}, med {c_api:.1f} ms) | "
            f"RSS {c_rss:.1f} MiB ({c_rss/ctrl_rss:.4f}x) | minflt {int(c_flt)} ({d_flt:+.1f}%)"
        )


def main() -> None:
    cmd = sys.argv[1]
    if cmd == "build":
        fat = "--fat-lto" in sys.argv
        tag = "staged-lto" if fat else "staged"
        arms = [a for a in sys.argv[2:] if not a.startswith("--")]
        build_arms(arms, fat_lto=fat, tag=tag)
    elif cmd == "callgrind":
        arms = sys.argv[2:]
        w00 = str(CORPORA / "w00.bz2")
        run_callgrind(
            arms,
            [
                ("pool_mem_1w", ["pool_mem", w00, "1", "2", "1"]),
                ("whole_1t", ["whole", w00, "1", "1"]),
            ],
        )
    elif cmd == "paired":
        # measure.py paired <tag> <route_name> <rounds> <control> <cands_csv> -- <driver_args...>
        sep = sys.argv.index("--")
        tag = sys.argv[2]
        route_name = sys.argv[3]
        rounds = int(sys.argv[4])
        control = sys.argv[5]
        cands = sys.argv[6].split(",")
        driver_args = sys.argv[sep + 1 :]
        run_paired(control, cands, route_name, driver_args, rounds, RESULTS / f"tier2_{route_name}.tsv", tag=tag)
    else:
        raise SystemExit(f"unknown subcommand: {cmd}")


if __name__ == "__main__":
    main()
