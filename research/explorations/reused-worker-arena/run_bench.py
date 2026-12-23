#!/usr/bin/env python3
"""Paired, alternating fresh-process timing for claim reused-worker-arena (VM stage).

    python3 run_bench.py DATA_DIR OUT.jsonl [--rounds 3] [--calls 4] [--threads 1,2,4]

Each (round, build, corpus, threads) runs every arm once, in a rotated order, each arm in a
fresh process of CALLS calls (call 0 cold, the rest repeats). Builds: target/ (default) and
target-jcc32b/ (RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries').
"""

import argparse
import json
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ARMS = ["arena", "fresh", "cold", "arena4", "par", "into-reuse", "into-fresh", "pooled"]
BUILDS = {
    "default": HERE / "target" / "release" / "reused-worker-arena",
    "jcc32b": HERE / "target-jcc32b" / "release" / "reused-worker-arena",
}
CORPORA = ["wikidata_x4.bz2", "text_x4.bz2"]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("data")
    ap.add_argument("out")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--calls", type=int, default=4)
    ap.add_argument("--threads", default="1,2,4")
    ap.add_argument("--corpora", default=",".join(CORPORA))
    ap.add_argument("--arms", default=",".join(ARMS))
    a = ap.parse_args()
    arms = a.arms.split(",")
    with open(a.out, "a") as f:
        for rnd in range(a.rounds):
            for build, exe in BUILDS.items():
                for corpus in a.corpora.split(","):
                    for t in [int(x) for x in a.threads.split(",")]:
                        order = arms[rnd % len(arms):] + arms[: rnd % len(arms)]
                        for arm in order:
                            cmd = [str(exe), "run", arm, str(Path(a.data) / corpus), str(t), str(a.calls)]
                            out = subprocess.run(cmd, check=True, capture_output=True, text=True).stdout
                            for line in out.strip().splitlines():
                                row = json.loads(line)
                                row.update(round=rnd, build=build)
                                f.write(json.dumps(row) + "\n")
                            f.flush()
                            print(f"round {rnd} {build} {corpus} t={t} {arm}", flush=True)


if __name__ == "__main__":
    main()
