#!/usr/bin/env python3
"""Stage 0 (Gate 0 exactness/malformed), Stage 1a (deterministic Callgrind on w00.bz2),
and Stage 1b (VM factorial paired screen on wikidata.bz2) for `packed-quantum-uninit-spell`."""

import math
import os
import re
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RESULTS = HERE / "results"
RESULTS.mkdir(exist_ok=True)

STOCK_BIN = ROOT / "target/pq-target-stock/release/examples/pq_driver"
MULTI_BIN = ROOT / "target/pq-target-multi/release/examples/pq_driver"

WIKIDATA = ROOT / "target/corpora/wikidata.bz2"
W00 = ROOT / "target/corpora/w00.bz2"
GUARDS = [
    ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
    ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
    ROOT / "research/pooled-division/corpora/random.bz2",
    ROOT / "research/pooled-division/corpora/records.bz2",
]
MALFORMED_DIR = ROOT / "research/composition-probes/fused-adaptive-open-stack/data/malformed"

ALL_ARMS = [
    "base",
    "u",
    "p",
    "p_safe",
    "s",
    "sd",
    "w",
    "o",
    "u_s",
    "u_sd",
    "p_s",
    "p_sd",
    "p_u",
    "p_safe_u_s",
    "w_u_s",
    "w_u_sd",
    "w_u_s_o",
    "p_u_s",
    "p_u_sd",
    "p_u_s_o",
    "p_u_sd_o",
]

CG_ARMS = [
    "stock",
    "base",
    "u",
    "p",
    "p_safe",
    "s",
    "sd",
    "w",
    "o",
    "u_sd",
    "p_s",
    "p_sd",
    "p_u",
    "w_u_s",
    "w_u_s_o",
    "p_u_s",
    "p_u_sd",
    "p_u_s_o",
    "p_u_sd_o",
]

T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
    8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179,
}


def run_wait4(cmd: list[str]) -> tuple[str, float, int, int]:
    """Run subprocess and return (stdout, cpu_ms, minflt, maxrss_kb)."""
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, ru = os.wait4(proc.pid, 0)
    out = proc.stdout.read()
    err = proc.stderr.read()
    proc.stdout.close()
    proc.stderr.close()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"cmd failed ({status}): {cmd}\n{err}")
    cpu_ms = (ru.ru_utime + ru.ru_stime) * 1000.0
    return out, cpu_ms, ru.ru_minflt, ru.ru_maxrss


def bin_for(arm: str) -> str:
    return str(STOCK_BIN if arm == "stock" else MULTI_BIN)


def gate0_verify() -> None:
    print("=== Gate 0: Byte-exact & Malformed Parity ===")
    corpora = [str(WIKIDATA)] + [str(p) for p in GUARDS]
    stock_verify, _, _, _ = run_wait4([bin_for("stock"), "stock", "verify", *corpora])
    stock_mal, _, _, _ = run_wait4([bin_for("stock"), "stock", "malformed", str(MALFORMED_DIR)])
    print(stock_verify.strip())
    for arm in ALL_ARMS:
        got_v, _, _, _ = run_wait4([bin_for(arm), arm, "verify", *corpora])
        assert got_v == stock_verify, f"verify mismatch on {arm}:\n{got_v}\nvs\n{stock_verify}"
        got_m, _, _, _ = run_wait4([bin_for(arm), arm, "malformed", str(MALFORMED_DIR)])
        assert got_m == stock_mal, f"malformed mismatch on {arm}:\n{got_m}\nvs\n{stock_mal}"
    print(f"Gate 0 PASS: {len(ALL_ARMS)}/{len(ALL_ARMS)} arms exact on 6 corpora x 4 routes + malformed parity.")


def parse_cg_summary(cg_out: Path) -> dict[str, int]:
    events = None
    summary = None
    for ln in cg_out.read_text().splitlines():
        if ln.startswith("events:"):
            events = ln.split(":", 1)[1].strip().split()
        elif ln.startswith("summary:"):
            summary = [int(x) for x in ln.split(":", 1)[1].strip().split()]
    assert events and summary and len(events) == len(summary), f"bad callgrind file {cg_out}"
    return dict(zip(events, summary))


def run_callgrind(route: str, threads: int, workers: str, out_tsv: Path) -> None:
    print(f"\n=== Stage 1a: Deterministic Callgrind ({route}, w00.bz2) ===")
    cols = ["Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bcm", "Bi"]
    rows = []
    stock_m = None
    tmp_cg = ROOT / "target/pq-probe/cg.out"
    for arm in CG_ARMS:
        if tmp_cg.exists():
            tmp_cg.unlink()
        cmd = [
            "valgrind",
            "--tool=callgrind",
            "--cache-sim=yes",
            "--branch-sim=yes",
            "--I1=32768,8,64",
            "--D1=32768,8,64",
            "--LL=2097152,16,64",
            f"--callgrind-out-file={tmp_cg}",
            bin_for(arm),
            arm,
            "bench",
            route,
            str(W00),
            str(threads),
            workers,
        ]
        res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, check=True)
        m = parse_cg_summary(tmp_cg)
        if stock_m is None:
            stock_m = m
        d_ir = (m["Ir"] / stock_m["Ir"] - 1.0) * 100.0
        d_dw = (m["Dw"] / stock_m["Dw"] - 1.0) * 100.0
        d_d1mr = (m["D1mr"] / stock_m["D1mr"] - 1.0) * 100.0
        d_d1mw = (m["D1mw"] / stock_m["D1mw"] - 1.0) * 100.0
        print(
            f"  {arm:10s} Ir={m['Ir']/1e6:7.2f}M ({d_ir:+6.2f}%) "
            f"Dr={m['Dr']/1e6:6.2f}M Dw={m['Dw']/1e6:6.2f}M ({d_dw:+6.2f}%) "
            f"D1mr={m['D1mr']/1e3:6.1f}K ({d_d1mr:+5.1f}%) D1mw={m['D1mw']/1e3:6.1f}K ({d_d1mw:+5.1f}%) "
            f"DLmw={m['DLmw']/1e3:5.1f}K Bcm={m['Bcm']/1e3:6.1f}K Bi={m['Bi']/1e3:5.1f}K"
        )
        rows.append((arm, [m[c] for c in cols]))

    with out_tsv.open("w") as f:
        f.write("arm\t" + "\t".join(cols) + "\n")
        for arm, vals in rows:
            f.write(arm + "\t" + "\t".join(str(v) for v in vals) + "\n")


def geo_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mu = sum(logs) / n
    if n < 2:
        g = math.exp(mu)
        return g, g, g
    sd = math.sqrt(sum((x - mu) ** 2 for x in logs) / (n - 1))
    se = sd / math.sqrt(n)
    t = T95.get(n - 1, 2.0)
    return math.exp(mu), math.exp(mu - t * se), math.exp(mu + t * se)


def run_screen(arms: list[str], rounds: int = 6) -> None:
    print(f"\n=== Stage 1b: VM Factorial Screen (wikidata.bz2, N={rounds} pairs) ===")
    routes = [
        ("pool_lent", 3, "2"),
        ("whole", 2, "auto"),
    ]
    summary_lines = ["route\tarm\tcpu_geo\tcpu_lo\tcpu_hi\twins\twall_geo\tbase_cpu_med\tarm_cpu_med\tminflt_ratio\trss_ratio"]
    raw_lines = ["route\tround\torder\tarm\twall_ms\tcpu_ms\tminflt\tmaxrss_kb"]

    for route, threads, workers in routes:
        print(f"\n--- Route: {route} (threads={threads}, workers={workers}) ---")
        for arm in arms:
            cpu_ratios = []
            wall_ratios = []
            stock_cpus = []
            arm_cpus = []
            stock_flts = []
            arm_flts = []
            stock_rss = []
            arm_rss = []
            wins = 0
            for r in range(rounds):
                pair = [("stock", arm), (arm, "stock")][r % 2]
                res_map = {}
                for tag in pair:
                    out, cpu_ms, flt, rss = run_wait4(
                        [bin_for(tag), tag, "bench", route, str(WIKIDATA), str(threads), workers]
                    )
                    parts = out.strip().split("\t")
                    wall_ms = int(parts[6]) / 1e6
                    res_map[tag] = (wall_ms, cpu_ms, flt, rss)
                    raw_lines.append(
                        f"{route}\t{r}\t{pair[0]}->{pair[1]}\t{tag}\t{wall_ms:.3f}\t{cpu_ms:.3f}\t{flt}\t{rss}"
                    )
                sw, sc, sf, sr = res_map["stock"]
                aw, ac, af, ar = res_map[arm]
                cpu_ratios.append(ac / sc)
                wall_ratios.append(aw / sw)
                stock_cpus.append(sc)
                arm_cpus.append(ac)
                stock_flts.append(sf)
                arm_flts.append(af)
                stock_rss.append(sr)
                arm_rss.append(ar)
                if ac < sc:
                    wins += 1
            cg, clo, chi = geo_ci(cpu_ratios)
            wg, _, _ = geo_ci(wall_ratios)
            flt_r = statistics.median(arm_flts) / max(1, statistics.median(stock_flts))
            rss_r = statistics.median(arm_rss) / max(1, statistics.median(stock_rss))
            print(
                f"  {arm:10s} CPU={cg:.4f} [{clo:.4f}, {chi:.4f}] ({wins}/{rounds}) "
                f"wall={wg:.4f} med={statistics.median(stock_cpus):.1f}->{statistics.median(arm_cpus):.1f}ms "
                f"minflt={flt_r:.3f}x rss={rss_r:.4f}x"
            )
            summary_lines.append(
                f"{route}\t{arm}\t{cg:.5f}\t{clo:.5f}\t{chi:.5f}\t{wins}/{rounds}\t{wg:.5f}\t"
                f"{statistics.median(stock_cpus):.2f}\t{statistics.median(arm_cpus):.2f}\t{flt_r:.4f}\t{rss_r:.4f}"
            )

    (RESULTS / "stage1_screen_summary.tsv").write_text("\n".join(summary_lines) + "\n")
    (RESULTS / "stage1_screen_raw.tsv").write_text("\n".join(raw_lines) + "\n")


def main() -> None:
    step = sys.argv[1] if len(sys.argv) > 1 else "all"
    if step in ("all", "gate0"):
        gate0_verify()
    if step in ("all", "callgrind"):
        run_callgrind("pool_lent", 3, "1", RESULTS / "callgrind_pool_w00.tsv")
        run_callgrind("whole", 1, "auto", RESULTS / "callgrind_whole_w00.tsv")
    if step in ("all", "screen"):
        screen_arms = [
            "base",
            "u",
            "p",
            "p_safe",
            "s",
            "sd",
            "w",
            "o",
            "u_sd",
            "p_s",
            "p_sd",
            "p_u",
            "w_u_s",
            "w_u_s_o",
            "p_u_s",
            "p_u_sd",
            "p_u_s_o",
            "p_u_sd_o",
        ]
        run_screen(screen_arms, rounds=6)


if __name__ == "__main__":
    main()
