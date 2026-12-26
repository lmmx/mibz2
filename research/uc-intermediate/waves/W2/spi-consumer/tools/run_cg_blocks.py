"""Per-block E1 runs (warm, LL = 256 KiB i9 L2 geometry) for open and spi-b, one process per block, for the per-block
spread of the consumer price. Writes out/cg-blocks.jsonl. usage: python3 tools/run_cg_blocks.py"""
import concurrent.futures as cf
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import cgsum  # noqa: E402
from run_cg import BIN, CG, DEV, EXP, TRAIN  # noqa: E402


def one(cfg):
    mode, sset, i = cfg
    ext = "opn" if mode == "open" else "spi"
    out = f"{CG}/blk-{mode}-{sset}-{i}.out"
    cmd = ["valgrind", "--tool=cachegrind", "--cache-sim=yes", "--branch-sim=yes", "--I1=32768,8,64", "--D1=32768,8,64",
           "--LL=262144,4,64", f"--cachegrind-out-file={out}", BIN, mode, f"{EXP}/{sset}-{i}.{ext}"]
    p = subprocess.run(cmd, capture_output=True, text=True, env=dict(os.environ, MALLOC_MMAP_THRESHOLD_="131072"))
    blk = [json.loads(x) for x in p.stdout.splitlines() if x.startswith("{")]
    assert p.returncode == 0 and blk[0]["exact"], (cfg, p.stderr[-1000:])
    st = cgsum.summarize(out)
    os.remove(out)
    return dict(mode=mode, sset=sset, id=i, block=blk[0], stages=st)


if __name__ == "__main__":
    cfgs = [(m, "x1", i) for m in ("open", "spi-b") for i in TRAIN] + [(m, "distinct", i) for m in ("open", "spi-b") for i in DEV]
    with cf.ThreadPoolExecutor(2) as ex, open(f"{ROOT}/out/cg-blocks.jsonl", "w") as f:
        for r in ex.map(one, cfgs):
            f.write(json.dumps(r) + "\n")
    print("done", len(cfgs))
