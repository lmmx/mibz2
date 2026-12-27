"""mean.py RESULTS NEW OLD [STAGE..] : model cycles that arm NEW saves against OLD on the priced pairs (join/meter's model.tsv), fitted to the file's mean full block.
The sample's blocks are some 3% larger than the file's. BLOCKS: a directory with SET.blocks (target/cfe-join-meter/lists)"""
import os
import pathlib
import sys

import numpy as np

D, new, old, *only = sys.argv[1:]
only = only or list("12345678")


def load(a):
    rows = [x.split("\t") for x in (pathlib.Path(D) / a / "model.tsv").read_text().splitlines()[1:]]
    d = {}
    for f in rows:
        if f[1] in only:
            d[f[0]] = d.get(f[0], 0) + float(f[2])
    return d


o, f = load(old), load(new)
for s in ("wikidata", "h06"):
    r = [list(map(int, x.split())) for x in open(pathlib.Path(os.environ["BLOCKS"]) / f"{s}.blocks")]
    full = np.array([(x[4], x[3]) for x in r if x[5] >= 65536], float)
    ps = [p for p in o if p.startswith(s) and p in f]
    if not ps:
        continue
    x = np.array([np.mean([[r[int(v)][4], r[int(v)][3]] for v in p.split("/")[1].split("+")], 0) for p in ps])
    y = np.array([(o[p] - f[p]) / 2e3 for p in ps])
    fits = []
    for a, at in ((x[:, :1], full[:, :1]), (x[:, 1:], full[:, 1:]), (x, full)):
        c, *_ = np.linalg.lstsq(np.c_[np.ones(len(y)), a], y, rcond=None)
        fits.append(c[0] + c[1:] @ at.mean(0))
    print(f"{s}: {len(ps)} pairs, sample mean {x[:, 0].mean():.0f} literals {x[:, 1].mean():.0f} symbols, saved {y.mean():.1f}; {len(full)} full blocks, "
          f"mean {full[:, 0].mean():.0f} and {full[:, 1].mean():.0f}: by literals {fits[0]:.1f}, by symbols {fits[1]:.1f}, by both {fits[2]:.1f}")
