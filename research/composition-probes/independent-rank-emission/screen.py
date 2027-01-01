"""Timed subprocesses. Run only after build and disassembly, with no competing work."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import random
import resource
import subprocess
import time

P = Path(__file__).parent
S = Path(os.environ["S"])
FIELDS = "utc layout cell mode w round order arm ns minflt majflt user sys rss size fallback proc_user_us proc_sys_us throttle_us steal".split()


def counts():
    c = dict(line.split() for line in Path("/sys/fs/cgroup/cpu.stat").read_text().splitlines())
    steal = int(Path("/proc/stat").read_text().splitlines()[0].split()[8])
    return int(c["throttled_usec"]), steal


def run(arm, layout, mode, w, cell, size):
    early, steal = counts()
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    line = subprocess.check_output(
        [S / (arm+"-"+layout) / "clock", S/"data"/(cell+".bz2"), str(w), mode,
         S/"data"/(cell+".raw")], text=True, timeout=120)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    late, stolen = counts()
    row = list(map(int, line.split()))
    if len(row) != 8 or row[6] != size or row[0] < 1:
        raise ValueError((arm, layout, mode, cell, row))
    return row + [round(1e6*(after.ru_utime-before.ru_utime)),
                  round(1e6*(after.ru_stime-before.ru_stime)), late-early, stolen-steal]


def order(arms, layout, cell, block, seed):
    # Every pair has a reverse pair. Rotate a full four-corner block.
    r = random.Random(f"{seed}/{layout}/{cell}/{block}")
    a = arms.copy()
    r.shuffle(a)
    if len(a) == 2:
        return [a, a[::-1]]
    assert len(a) == 4
    return [[a[(i+j) % 4] for j in (0, 1, 3, 2)] for i in range(4)]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("series")
    ap.add_argument("arms", help="comma list starting with base")
    ap.add_argument("cells", nargs="+", help="name:mode:threads:rounds")
    ap.add_argument("--seed", type=int, default=4201)
    args = ap.parse_args()
    arms = args.arms.split(",")
    assert arms[0] == "base" and len(set(arms)) == len(arms) and len(arms) in (2,4)
    manifest = json.loads((P/"files.json").read_text())
    assert json.loads((S/"data"/"files.json").read_text()) == manifest
    os.sched_setaffinity(0, {0,1,2,3})
    assert os.sysconf("SC_CLK_TCK") == 100
    pin = {}
    for a in arms:
        for j in "DJ":
            exe = S/(a+"-"+j)/"clock"
            pin[exe.parent.name] = hashlib.sha256(exe.read_bytes()).hexdigest()
    grid = []
    for spec in args.cells:
        c, mode, w, n = spec.split(":")
        assert c in manifest and (int(n) == 1 or int(n) % len(arms) == 0)
        for i in range(int(n)):
            for j in ("DJ" if i % 2 == 0 else "JD"):
                seq = order(arms, j, spec, i//len(arms), args.seed)[i%len(arms)]
                grid.append((j, c, mode, int(w), i, seq))
    folder = P/"evidence"
    folder.mkdir(exist_ok=True)
    with (folder/(args.series+".json")).open("x") as f:
        json.dump(dict(vars(args), bins=pin, cpus=sorted(os.sched_getaffinity(0))), f, indent=2)
        f.write("\n")
    with (folder/(args.series+".tsv")).open("x", buffering=1) as f:
        wr = csv.writer(f, delimiter="\t", lineterminator="\n")
        wr.writerow(FIELDS)
        for layout, cell, mode, w, r, seq in grid:
            for i, arm in enumerate(seq):
                stamp = time.strftime("%FT%TZ", time.gmtime())
                data = run(arm, layout, mode, w, cell, manifest[cell][2])
                wr.writerow([stamp, layout, cell, mode, w, r, i, arm, *data])
            print(layout, cell, mode, w, r, *seq, flush=True)


if __name__ == "__main__":
    main()
