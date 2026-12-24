"""R3 RANKING-1: does FT move the LIMIT knee?  FT (checker's ftk.py, imported read-only) and the Open replay at
LIMIT in {4, 8, 12, 16}, from runs + p only.  Per (block, LIMIT): m (visits), strips, F-pieces, FT kernel events
(root / rrem / bcont / brem), pushes, bands (literal / inline / long), long visits, Open steps, band equality FT ==
Open, and an end-to-end decode check (analysis only: spelled text == T, RLE1 + CRC == stored CRC).
usage: python3 -B limit_sweep.py ID ... (<= 8 ids)
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/forward-band-sim")
sys.dont_write_bytecode = True
import blocks as B  # noqa: E402
import ftk  # noqa: E402

LIMITS = (4, 8, 12, 16)


def run(i):
    b = B.load(i)
    n, p = b.n, b.p
    L = b.L
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    ch = L[st]
    st, ln, ch = st.tolist(), ln.tolist(), ch.tolist()
    T_bytes = b.T.tobytes()
    out = []
    for lim in LIMITS:
        t0 = time.time()
        pieces = ftk.split_pieces(st, ln, ch, p, lim)
        T = ftk.build(n, pieces)
        bands, ev, splits, lrc, stat = ftk.kernel(T)
        ob, cnt = ftk.open_replay(n, pieces)
        equal = sorted(bands) == ob
        text, tsteps, m = ftk.spell(bands, pieces, n, p)
        post, unfinished = ftk.unrle1(text)
        crc_ok = ftk.crc_bzip2(post) == b.crc
        long_visits = sum(t for (D, t, I, w) in bands if len(w) > ftk.INLINE)
        lit_visits = sum(t for (D, t, I, w) in bands if len(w) == 1)
        out.append(dict(block=i, limit=lim, n=n, m=T.m, strips=T.stats["strips"], pieces=T.stats["pieces"],
                        roots=T.stats["roots"], rigid=T.stats["rigid"], memo_walks=T.stats["memo_walks"],
                        chain_bytes=T.stats["chain_bytes"], idx_over=T.over,
                        ev=ev, events=sum(ev.values()), pushes=sum(splits.values()),
                        bands=len(bands), lit_bands=stat["lit"], inline_bands=stat["inline"], long_bands=stat["long"],
                        long_bytes=stat["long_bytes"], long_visits=long_visits, lit_visits=lit_visits,
                        open_steps=cnt["steps"], open_bands=cnt["bands"], open_puts=cnt["puts"],
                        open_put_bytes=cnt["put_bytes"], equal_open=equal, text_eq_T=text == T_bytes, crc_ok=crc_ok,
                        secs=round(time.time() - t0, 2)))
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1:]]
    assert len(ids) <= 8
    for i in ids:
        for r in run(i):
            print(json.dumps(r), flush=True)
