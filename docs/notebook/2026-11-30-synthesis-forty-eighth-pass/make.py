"""Cut one corpus three ways, each piece its own bzip2 -9 stream. usage: make.py CORPUS OUTDIR"""

import subprocess, sys, os, hashlib

src, out = sys.argv[1:3]
data = open(src, "rb").read()


def cuts(kind):
    i, n, k = 0, len(data), 0
    while i < n:
        if kind == "base":
            sz = [860_000]
        elif kind == "alt":
            sz = [859_400, 600]
        else:
            sz = [859_400] * 20 + [600] * 20
        for s in sz:
            if i >= n:
                break
            yield data[i : i + s]
            i += s


for kind in ("base", "alt", "grp"):
    pieces = list(cuts(kind))
    with open(os.path.join(out, kind + ".bz2"), "wb") as o:
        for p in pieces:
            o.write(
                subprocess.run(["bzip2", "-9c"], input=p, capture_output=True, check=True).stdout
            )
    small = sum(len(p) < 1000 for p in pieces)
    print(kind, len(pieces), "pieces", small, "runts")
