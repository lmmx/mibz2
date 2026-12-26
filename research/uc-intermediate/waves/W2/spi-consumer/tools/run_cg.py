"""Run the E1 grid: {open, spi-a, spi-b} x {warm, cold} x {LL 256 KiB (i9 L2), LL 2 MiB (ten-worker L3 share)} x
{train, dev}. Writes out/cg/<tag>.json with the per-stage event totals and the kernel's per-block lines.
usage: python3 tools/run_cg.py [--jobs 2]"""
import concurrent.futures as cf
import glob
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import cgsum  # noqa: E402

EXP = "/tmp/claude-0/s/999598212557/scratchpad/spi-consumer/export"
CG = "/tmp/claude-0/s/999598212557/scratchpad/spi-consumer/cg"
BIN = os.path.join(ROOT, "kernel/target/release/spi-consumer-kernel")
LL = {"L2": "262144,4,64", "L3": "2097152,16,64"}
TRAIN = list(range(0, 120, 5))
DEV = [0, 500, 1000, 1500, 2000, 2500]


def files(mode, split):
    ext = "opn" if mode == "open" else "spi"
    if split == "train":
        return [f"{EXP}/x1-{i}.{ext}" for i in TRAIN]
    return [f"{EXP}/distinct-{i}.{ext}" for i in DEV]


def one(cfg):
    mode, temp, ll, split = cfg
    tag = f"{mode}-{temp}-{ll}-{split}"
    out = f"{CG}/{tag}.out"
    cmd = ["valgrind", "--tool=cachegrind", "--cache-sim=yes", "--branch-sim=yes", "--I1=32768,8,64",
           "--D1=32768,8,64", f"--LL={LL[ll]}", f"--cachegrind-out-file={out}", BIN, mode]
    if temp == "cold":
        cmd.append("--cold")
    cmd += files(mode, split)
    env = dict(os.environ, MALLOC_MMAP_THRESHOLD_="131072")   # fixed threshold: every output is fresh mmap memory
    p = subprocess.run(cmd, capture_output=True, text=True, env=env)
    blocks = [json.loads(x) for x in p.stdout.splitlines() if x.startswith("{")]
    assert p.returncode == 0 and all(b["exact"] for b in blocks), (tag, p.stderr[-2000:])
    res = dict(tag=tag, mode=mode, temp=temp, ll=ll, split=split, cmd="MALLOC_MMAP_THRESHOLD_=131072 " + " ".join(cmd), stages=cgsum.summarize(out),
               blocks=blocks)
    os.makedirs(f"{ROOT}/out/cg", exist_ok=True)
    json.dump(res, open(f"{ROOT}/out/cg/{tag}.json", "w"), indent=0)
    return tag


if __name__ == "__main__":
    jobs = int(sys.argv[sys.argv.index("--jobs") + 1]) if "--jobs" in sys.argv else 2
    os.makedirs(CG, exist_ok=True)
    cfgs = [(m, t, l, s) for m in ("open", "spi-a", "spi-b") for t in ("warm", "cold") for l in ("L2", "L3")
            for s in ("train", "dev")]
    with cf.ThreadPoolExecutor(jobs) as ex:
        for tag in ex.map(one, cfgs):
            print(tag, flush=True)
