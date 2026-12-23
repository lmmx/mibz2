"""Stage 2 interleaved paired benchmark runner (wall + CPU time via wait4) for zero-outq-band-direct-osf."""
import math
import os
import random
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA = HERE / "data"
DATA.mkdir(exist_ok=True)

T_CRIT = {
    4: 3.182, 5: 2.776, 6: 2.571, 7: 2.447, 8: 2.365, 9: 2.306, 10: 2.262,
    11: 2.228, 12: 2.201, 14: 2.160, 16: 2.131, 20: 2.093, 24: 2.069,
}


def run_one(exe: Path, mode: str, arm: str, corpus: Path):
    proc = subprocess.Popen(
        [str(exe), mode, arm, str(corpus), "1"],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    out = proc.stdout.read()
    err = proc.stderr.read()
    proc.stdout.close()
    proc.stderr.close()
    _, status, rusage = os.wait4(proc.pid, 0)
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"bench_probe failed ({status}): {err}\n{out}")
    cpu_ms = (rusage.ru_utime + rusage.ru_stime) * 1e3
    ru_minflt = int(rusage.ru_minflt)
    ru_maxrss = int(rusage.ru_maxrss)
    for line in out.splitlines():
        if line.startswith("ROW "):
            parts = line.split()
            # ROW mode arm r ms n fold minflt rss
            return (
                float(parts[4]),
                cpu_ms,
                int(parts[5]),
                int(parts[6]),
                int(parts[7]),
                ru_minflt,
                int(parts[8]) or ru_maxrss,
            )
    raise RuntimeError(f"missing ROW in output: {out}")


def print_table(title: str, arms: list[str], metric: dict[str, list[float]], faults: dict[str, list[int]], rss: dict[str, list[int]], ref_check):
    print(f"\n=== {title} (bytes={ref_check[0]}, fold={ref_check[1]}) ===")
    print(f"{'arm':<12} {'med_ms':>9} {'gmean_vs_stock':>15} {'95%_CI':>21} {'wins':>6} {'med_flt':>9} {'med_rss':>9}")
    base_xs = metric["stock"]
    for arm in arms:
        xs = metric[arm]
        med = statistics.median(xs)
        med_f = int(statistics.median(faults[arm]))
        med_r = int(statistics.median(rss[arm]))
        if arm == "stock":
            print(f"{arm:<12} {med:9.2f} {'1.0000':>15} {'---':>21} {'---':>6} {med_f:9d} {med_r:9d}")
        else:
            logs = [math.log(a / b) for a, b in zip(xs, base_xs)]
            m = statistics.mean(logs)
            sd = statistics.stdev(logs) if len(logs) > 1 else 0.0
            t = T_CRIT.get(len(logs), 2.262)
            half = t * sd / (len(logs) ** 0.5)
            gm = math.exp(m)
            lo = math.exp(m - half)
            hi = math.exp(m + half)
            wins = sum(1 for a, b in zip(xs, base_xs) if a < b)
            print(f"{arm:<12} {med:9.2f} {gm:15.4f} [{lo:8.4f}, {hi:8.4f}] {wins:2d}/{len(logs):<3d} {med_f:9d} {med_r:9d}")


def score_mode(mode: str, arms: list[str], rounds: int, corpus: Path, seed: int):
    stock_exe = ROOT / "target/stage-stock/target/release/examples/bench_probe"
    probe_exe = ROOT / "target/stage-probe/target/release/examples/bench_probe"
    rng = random.Random(seed)

    # 1 discarded warmup per arm
    for arm in arms:
        exe = stock_exe if arm == "stock" else probe_exe
        run_one(exe, mode, arm, corpus)

    wall = {arm: [] for arm in arms}
    cpu = {arm: [] for arm in arms}
    faults = {arm: [] for arm in arms}
    rss = {arm: [] for arm in arms}
    raw_lines = ["mode\tround\tarm\twall_ms\tcpu_ms\tbytes\tfold\tminflt\tru_minflt\trss_kib"]
    ref_check = None
    prev_order = list(arms)

    for r in range(rounds):
        if r % 2 == 0:
            order = list(arms)
            rng.shuffle(order)
        else:
            order = list(reversed(prev_order))
        prev_order = order
        for arm in order:
            exe = stock_exe if arm == "stock" else probe_exe
            wms, cms, n, fold, mf, rmf, rk = run_one(exe, mode, arm, corpus)
            if ref_check is None:
                ref_check = (n, fold)
            else:
                assert (n, fold) == ref_check, f"mismatch {arm}: {(n, fold)} != {ref_check}"
            wall[arm].append(wms)
            cpu[arm].append(cms)
            faults[arm].append(mf if mf > 0 else rmf)
            rss[arm].append(rk)
            raw_lines.append(f"{mode}\t{r}\t{arm}\t{wms:.4f}\t{cms:.4f}\t{n}\t{fold}\t{mf}\t{rmf}\t{rk}")

    (DATA / f"paired_{mode}.tsv").write_text("\n".join(raw_lines) + "\n")
    print_table(f"PAIRED WALL {mode} ({rounds} rounds, seed={seed})", arms, wall, faults, rss, ref_check)
    print_table(f"PAIRED CPU  {mode} ({rounds} rounds, seed={seed})", arms, cpu, faults, rss, ref_check)


def main():
    corpus = Path(sys.argv[1])
    rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 10
    modes = sys.argv[3].split(",") if len(sys.argv) > 3 else ["pool1", "pool2", "fresh1"]
    arms = sys.argv[4].split(",") if len(sys.argv) > 4 else ["stock", "base", "m1d", "m3be", "m2b", "u3_outq", "u3_full", "u2_full"]
    for idx, mode in enumerate(modes):
        score_mode(mode, arms, rounds, corpus, seed=20261215 + idx * 101)


if __name__ == "__main__":
    main()
