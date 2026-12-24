"""Route coverage for rle_diff.py's shapes: run with a bzcat built from coverage-instrument.patch.
Usage: cov.py BZCAT rle_diff.py"""

import bz2, os, subprocess, sys, collections

BZ = sys.argv[1]
src = open(sys.argv[2]).read().split("stats = {")[0]
g = {"__name__": "x"}
sys.argv = ["x", BZ, "/dev/null", "7", "0"]
exec(src, g)
tot = collections.defaultdict(lambda: [0, 0, 0, 0, 0])
for t in range(160):
    kind = g["rng"].choice(["runs", "selfcount", "edge", "mixed"])
    size = g["rng"].choice(
        [
            g["rng"].randrange(1, 4000),
            g["rng"].randrange(4000, 400_000),
            g["rng"].randrange(400_000, 2_500_000),
        ]
    )
    data = g["gen"](kind, size)
    comp = bz2.compress(data, g["rng"].randrange(1, 10))
    for th in (1, 4):
        p = subprocess.run(
            [BZ, str(th)], input=comp, capture_output=True, env=dict(os.environ, RLE_COV="1")
        )
        assert p.returncode == 0 and p.stdout == data
        line = [l for l in p.stderr.decode().splitlines() if l.startswith("COV")][0]
        v = [int(x.split("=")[1]) for x in line.split()[1:]]
        r = tot[(kind, th)]
        r[0] += 1
        for i in range(4):
            r[i + 1] += v[i]
for k, r in sorted(tot.items()):
    print(k, "files=%d avx2_calls=%d avx2_bytes=%d scalar_calls=%d inplace_calls=%d" % tuple(r))
