#!/usr/bin/env python3
"""Run interleaved fresh-process paired rounds across staged arm binaries.

Usage:
  run_bench.py BUILD_TAG CORPUS COPIES WORKERS ROUNDS OUT_JSONL ARM:BIN [ARM:BIN ...]

Each round runs every arm once as a fresh process in cyclic rotated order
(round r starts at index r % len(arms)) so every sample gets a fresh address
space and fresh destination allocation while cancelling host drift.
"""

import json
import pathlib
import subprocess
import sys


def main() -> None:
    """Run interleaved paired rounds across arm binaries and emit JSONL."""
    if len(sys.argv) < 8:
        sys.exit(__doc__)
    build_tag = sys.argv[1]
    corpus = sys.argv[2]
    copies = sys.argv[3]
    workers = sys.argv[4]
    rounds = int(sys.argv[5])
    out_path = pathlib.Path(sys.argv[6])
    arm_bins = []
    for spec in sys.argv[7:]:
        arm, b = spec.split(":", 1)
        arm_bins.append((arm, b))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    # Untimed warmup pass (1 call per arm, discarded) to ensure corpus + binaries are in page cache.
    for arm, b in arm_bins:
        subprocess.run(
            [b, "bench", corpus, copies, workers, "1"], check=True, stdout=subprocess.DEVNULL
        )

    with out_path.open("w") as f:
        for r in range(rounds):
            shift = r % len(arm_bins)
            order = arm_bins[shift:] + arm_bins[:shift]
            for pos, (arm, b) in enumerate(order):
                res = subprocess.run(
                    [b, "bench", corpus, copies, workers, "1"],
                    check=True,
                    capture_output=True,
                    text=True,
                )
                row = json.loads(res.stdout.strip().splitlines()[-1])
                row["build"] = build_tag
                row["arm"] = arm
                row["round"] = r
                row["pos"] = pos
                f.write(json.dumps(row) + "\n")
                f.flush()
            print(f"[{build_tag} W={workers}] round {r + 1}/{rounds} done", file=sys.stderr)


if __name__ == "__main__":
    main()
