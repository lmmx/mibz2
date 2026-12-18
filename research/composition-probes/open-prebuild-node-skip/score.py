#!/usr/bin/env python3
"""Paired interleaved runner and statistical scorer for open-prebuild-node-skip.

Usage:
  score.py run   OUT_JSONL CORPUS COPIES WORKERS ROUNDS ARM1=BIN1 ARM2=BIN2 ...
  score.py score IN_JSONL [CONTROL_ARM]
"""
import json
import math
import statistics
import subprocess
import sys
from pathlib import Path


def run_paired(out_path: str, corpus: str, copies: int, workers: int, rounds: int, arms: list[tuple[str, str]]) -> None:
    out = Path(out_path)
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w") as f:
        for r in range(rounds):
            order = list(arms) if r % 2 == 0 else list(reversed(arms))
            for arm, binary in order:
                proc = subprocess.run(
                    [binary, "bench", corpus, str(copies), str(workers), "1", "1"],
                    check=True,
                    capture_output=True,
                    text=True,
                )
                line = proc.stdout.strip().splitlines()[-1]
                rec = json.loads(line)
                rec["round"] = r
                rec["arm"] = arm
                f.write(json.dumps(rec) + "\n")
                f.flush()
                print(
                    f"r={r:02d} w={workers} arm={arm:12s} api={rec['api_ms']:7.2f}ms "
                    f"core={rec['core_ms']:7.2f}ms user={rec['user_ms']:7.2f}ms "
                    f"sys={rec['sys_ms']:6.2f}ms hwm={rec['vmhwm_kb']/1024:.1f}MiB",
                    flush=True,
                )


def paired_geomean_ci(xs: list[float], ys: list[float]) -> tuple[float, float, float]:
    """Geometric mean of xs/ys and 95% t-interval on log ratios."""
    assert len(xs) == len(ys) and len(xs) >= 2
    logs = [math.log(x / y) for x, y in zip(xs, ys)]
    n = len(logs)
    mean = sum(logs) / n
    var = sum((v - mean) ** 2 for v in logs) / (n - 1)
    se = math.sqrt(var / n)
    # Exact two-sided 95% t critical values for df = 1..30 (fallback 1.96)
    t95 = {
        1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
        6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
        11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131,
        16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
        24: 2.064, 29: 2.045,
    }
    tc = t95.get(n - 1, 1.96 + 2.4 / max(n - 1, 1))
    return math.exp(mean), math.exp(mean - tc * se), math.exp(mean + tc * se)


def score_file(in_path: str, control: str = "Q") -> None:
    rows = [json.loads(line) for line in Path(in_path).read_text().splitlines() if line.strip()]
    by_w: dict[int, dict[str, dict[int, dict]]] = {}
    for r in rows:
        by_w.setdefault(r["workers"], {}).setdefault(r["arm"], {})[r["round"]] = r

    for w, arms in sorted(by_w.items()):
        print(f"\n=== W={w} ({in_path}) ===")
        ctrl = arms[control]
        ctrl_rounds = sorted(ctrl.keys())
        for arm, rmap in arms.items():
            apis = [rmap[k]["api_ms"] for k in sorted(rmap)]
            cores = [rmap[k]["core_ms"] for k in sorted(rmap)]
            users = [rmap[k]["user_ms"] for k in sorted(rmap)]
            syss = [rmap[k]["sys_ms"] for k in sorted(rmap)]
            hwms = [rmap[k]["vmhwm_kb"] / 1024.0 for k in sorted(rmap)]
            print(
                f"  {arm:12s} (n={len(apis):2d}): "
                f"api={statistics.median(apis):7.2f}ms  "
                f"core={statistics.median(cores):7.2f}ms  "
                f"user={statistics.median(users):7.2f}ms  "
                f"sys={statistics.median(syss):6.2f}ms  "
                f"hwm={statistics.median(hwms):5.1f}MiB"
            )
            if arm != control:
                common = [k for k in ctrl_rounds if k in rmap]
                for metric in ["api_ms", "core_ms", "user_ms", "vmhwm_kb"]:
                    g, lo, hi = paired_geomean_ci(
                        [rmap[k][metric] for k in common],
                        [ctrl[k][metric] for k in common],
                    )
                    print(f"    {arm}/{control} {metric:8s}: {g:.4f} [{lo:.4f}, {hi:.4f}]")
            # Print stage_diag breakdown if present
            diags = [rmap[k].get("diag") for k in sorted(rmap) if rmap[k].get("diag")]
            if diags:
                keys = [k for k in diags[0].keys() if k.endswith("_ms")]
                parts = [f"{k[:-3]}={statistics.median([d[k] for d in diags]):.2f}ms" for k in keys]
                print(f"    diag({arm}): " + "  ".join(parts))


def main() -> None:
    cmd = sys.argv[1]
    if cmd == "run":
        out_path, corpus = sys.argv[2], sys.argv[3]
        copies, workers, rounds = int(sys.argv[4]), int(sys.argv[5]), int(sys.argv[6])
        arms = [tuple(spec.split("=", 1)) for spec in sys.argv[7:]]
        run_paired(out_path, corpus, copies, workers, rounds, arms)
    elif cmd == "score":
        control = sys.argv[3] if len(sys.argv) > 3 else "Q"
        score_file(sys.argv[2], control)
    else:
        sys.exit(f"unknown cmd: {cmd}")


if __name__ == "__main__":
    main()
