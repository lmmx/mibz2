"""The pieces of work of a set, one a line: KIND KEY ARGUMENTS...

usage: plan.py SET LISTS KINDS
Full blocks (65,536 rows and more) are numbered from 0 and paired in order. A part of a file begins at an even one, after a
warm-up of two pairs, so a worker that takes two at a time stands still there too. The pool is always given every block to the end
of the file, so the end is an end in the last part only.
WARM: the pairs that warm the model up before the one it prices (1, as the protocol's first figures were made). The join keeps two plans
waiting and swaps three sets of buffers: with 1 the third is still growing in the pair priced. 3 is enough; give RESULTS another
directory then, as the keys are the same.
"""
import json
import os
import pathlib
import sys

here = pathlib.Path(__file__).resolve().parent
name, lists, kinds = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3].split(",")
PARTS = {"wikidata": 4, "h06": 4}
# first full block and the one past the last: ordinary blocks, then blocks of which the rank-writing front admits some. The other guards are counted whole
RANGES = {"text": [(8, 18), (24, 28)], "cargo": [(8, 16), (32, 38)], "rustc": [(40, 52), (150, 162)], "records": [(8, 16)], "random": [(8, 14)]}
CACHES = ("256k", "2m")


def rows(set_):
    """(first block, bits) of each block; which ones are full"""
    bits = [int(x) for x in (lists / f"{set_}.bits").read_text().split()]
    census = lists / f"{set_}.blocks"
    if census.exists():
        r = [list(map(int, x.split())) for x in census.read_text().splitlines()]
        assert [x[2] for x in r] == bits
        return bits, [i for i, x in enumerate(r) if x[5] >= 65536]
    return bits, list(range(len(bits)))


def ranges(set_):
    bits, full = rows(set_)
    if set_ in RANGES:
        return bits, [(full[a - 4], full[a], full[b]) for a, b in RANGES[set_]]
    n = PARTS.get(set_, 1)
    pairs = len(full) // 2
    cut = [0] + [full[2 * (pairs * k // n)] for k in range(1, n)] + [len(bits)]
    warm = [0] + [full[2 * (pairs * k // n) - 4] for k in range(1, n)]
    return bits, [(warm[k], cut[k], cut[k + 1]) for k in range(n)]


sets = ["text", "cargo", "rustc", "records", "random", "runs", "pattern", "onebyte"] if name == "guards" else [name]
if "counts" in kinds and name != "x4":
    for cache in CACHES:
        for s in sets:
            bits, parts = ranges(s)
            for warm, a, b in parts:
                print("counts", f"{s}/{cache}/{a}-{b}", a - warm, b - warm, *bits[warm:])
if "model" in kinds and name in ("wikidata", "h06"):
    bits, full = rows(name)
    pairs = [full[i:i + 2] for i in range(0, len(full) - 1, 2)]
    for p in json.loads((here.parent / "sample.json").read_text())[name]:
        k = pairs.index(p)
        assert k > 0
        w = min(k, int(os.environ.get("WARM", 1)))
        # the pairs before it, the pair, and full blocks after it that are never reached
        print("model", f"{name}/{p[0]}+{p[1]}", 2 * w, 2 * w + 2, *(bits[i] for i in full[2 * (k - w):2 * k + 12]))
if "bytes" in kinds:
    for s in sets:
        for route in ("direct", "public"):
            for w in (1, 4, 10):
                for k in range(5 if w > 1 else 2):
                    print("bytes", f"{s}/{route}/{w}/{k}", route, w)
