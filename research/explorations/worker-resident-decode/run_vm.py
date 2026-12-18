#!/usr/bin/env python3
"""VM timing for worker-resident-decode: python3 run_vm.py DATA OUT.jsonl [--rounds 3]
Each (round, build, corpus, threads, consumer) runs every arm once in a rotated order, each a
fresh process of 4 calls (call 0 cold). Arms: base (decode_parallel then consumer), lent
(calling thread consumes read_block's blocks), res:W (resident, W arenas a worker; 0 = the
shared pool's buffers)."""
import argparse, json, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
BUILDS = {"default": HERE / "harness/target/release/wrd", "jcc32b": HERE / "harness/target-jcc32b/release/wrd"}
ARMS = ["base", "lent", "res:2", "res:4", "res:0"]
ap = argparse.ArgumentParser()
ap.add_argument("data"); ap.add_argument("out")
ap.add_argument("--rounds", type=int, default=3)
ap.add_argument("--threads", default="1,4")
ap.add_argument("--consumers", default="none,hash,nl,tok")
ap.add_argument("--corpora", default="wikidata_x4.bz2,text_x4.bz2")
a = ap.parse_args()
with open(a.out, "a") as f:
    for rnd in range(a.rounds):
        for build, exe in BUILDS.items():
            for corpus in a.corpora.split(","):
                for t in a.threads.split(","):
                    for c in a.consumers.split(","):
                        order = ARMS[rnd % len(ARMS):] + ARMS[:rnd % len(ARMS)]
                        for arm in order:
                            name, w = (arm.split(":") + ["2"])[:2]
                            out = subprocess.run([str(exe), "run", name, c, str(Path(a.data) / corpus), t, "4", w], check=True, capture_output=True, text=True).stdout
                            for line in out.splitlines():
                                r = json.loads(line); r.update(round=rnd, build=build, armw=arm)
                                f.write(json.dumps(r) + "\n")
                            f.flush()
                        print(f"round {rnd} {build} {corpus} t={t} {c}", flush=True)
