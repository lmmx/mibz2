"""Checker: run the independent FT kernel (ftk.py) on captured blocks.

Per block: (1) mechanism from runs + p; (2) Open replay validated against block-costs.tsv; (3) band-list equality
FT vs Open (D-start, width, I-start, word incl. bucket byte); (4) end-to-end: tour through FT's bands from D(p),
spelled text == captured T, RLE1 + CRC-32 == stored CRC; (5) exact event counts by category; (6) alternative
primaries inside thick runs (start / middle / end row of the widest thick run): FT == Open replay (bands only).
usage: python3 run_blocks.py ID ... (<= 8 ids)
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/forward-band-sim")
import blocks as B  # noqa: E402
import ftk  # noqa: E402


def one(n, st, ln, ch, p):
    pieces = ftk.split_pieces(st, ln, ch, p, ftk.LIMIT)
    T = ftk.build(n, pieces)
    bands, ev, splits, lrc, stat = ftk.kernel(T)
    ob, cnt = ftk.open_replay(n, pieces)
    fb = sorted(bands)
    return pieces, T, bands, ev, splits, lrc, stat, ob, cnt, fb


def run(i):
    t0 = time.time()
    b = B.load(i)
    n, p = b.n, b.p
    Lnp = b.L
    head = np.ones(n, bool); head[1:] = Lnp[1:] != Lnp[:-1]
    st = np.flatnonzero(head); ln = np.diff(np.append(st, n)); ch = Lnp[st]
    st, ln, ch = st.tolist(), ln.tolist(), ch.tolist()
    pieces, T, bands, ev, splits, lrc, stat, ob, cnt, fb = one(n, st, ln, ch, p)
    cr = ftk.costs_row(i)
    keys = ("steps", "puts", "put_bytes", "bands", "bands_short", "bands_long", "init_nodes", "final_nodes", "strips", "m")
    replay_vs_tsv = {k: (cnt[k], int(cr[k])) for k in keys if cnt[k] != int(cr[k])}
    equal = fb == ob
    # emission order: D-starts increasing; I-starts are a permutation (seal order needs a reorder)
    Ds = [x[0] for x in bands]; Is = [x[2] for x in bands]
    d_sorted = all(Ds[j] < Ds[j + 1] for j in range(len(Ds) - 1))
    i_desc = sum(1 for j in range(len(Is) - 1) if Is[j + 1] < Is[j])
    # end-to-end: tour + RLE1 + CRC
    text, tsteps, m = ftk.spell(bands, pieces, n, p)
    t_ok = text == b.T.tobytes()
    post, unfinished = ftk.unrle1(text)
    crc_ok = ftk.crc_bzip2(post) == b.crc
    tab_ok = ftk.check_table(T, Lnp)
    words = [x[3] for x in bands]
    v0_steps = sum(len(w) - 1 for w in words)
    out = dict(block=i, n=n, m=T.m, p=p, bands=len(bands), equal_open=equal, replay_vs_tsv=replay_vs_tsv,
               table_ok=tab_ok, tour_text_eq_T=t_ok, tour_steps=tsteps, rle1_unfinished=unfinished, crc_ok=crc_ok,
               emitted_D_sorted=d_sorted, emitted_I_descents=i_desc,
               v0_steps=v0_steps, open_steps=int(cr["steps"]), open_put_bytes=int(cr["put_bytes"]),
               ev=ev, splits=splits, leaf_rigid_chain=lrc, **T.stats, **stat,
               lookup_overflow=T.over, scan_hist=T.scan_hist)
    out["events_all"] = sum(ev.values())
    out["segments"] = ev["root"] + ev["rrem"]
    # alternative primaries inside thick runs (any (L, p) must give Open-identical bands)
    thick = [(s, w) for s, w in zip(st, ln) if w > ftk.LIMIT]
    alt = []
    if thick:
        s, w = max(thick, key=lambda x: x[1])
        for pp in (s, s + w // 2, s + w - 1):
            r = one(n, st, ln, ch, pp)
            alt.append(dict(p=pp, equal=r[-1] == r[-3], bands=len(r[2]), over=r[1].over, cycles=r[1].stats["rigid_cycles"]))
    out["alt_primaries"] = alt
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1:]]
    assert len(ids) <= 8
    for i in ids:
        print(json.dumps(run(i)), flush=True)
