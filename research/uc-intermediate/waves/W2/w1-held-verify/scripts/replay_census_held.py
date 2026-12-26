"""Exact Open construction counts (elim_replay.replay) for retained-set variants, per block, both regimes.
Variants: L16 (shipped), L18/L20/L24/L32 (global LIMIT raise), T1w8 (thin tower interiors of width >= 8 converted
to strips), PF1 (perforated strips: thin c-pieces of c h c h ... c stretches, single-row holes, c-rows >= 17,
converted to strips). Admission per Open's cap (src/open.rs:2339-2420, cells_lazy.rs:28) with the capture's
records count. Usage: python3 replay_census.py SSET > out.jsonl  (TRAIN for x1, DEV for distinct)"""
import sys, json
from multiprocessing import Pool
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/waves/W1/short-context-blocks")   # W2 checker copy: import the W1 replay library unchanged
import blocks as B
from elim_replay import replay
from towers_replay import tower_flags


def cap_m(records, n):
    lazy = records * 20 < n * 3 and records * 64 >= n
    if lazy and records * 10 < n:
        return None                                   # Cap::NONE
    if lazy or (records * 64 >= n and records * 100 < n * 21):
        return min(256_000, n * 27 // 100)            # Cap::dense(n), strips <= 16,384
    return -1                                         # not Open (never on the captures)


def perforated_runs(st, by, ln, p, H=1, MINROWS=17):
    R = len(by); i = 0; out = []
    byl, lnl = by.tolist(), ln.tolist()
    while i < R:
        c = byl[i]; idx = [i]; j = i
        while j + 2 < R and lnl[j + 1] <= H and byl[j + 2] == c:
            j += 2; idx.append(j)
        if len(idx) >= 2 and sum(lnl[k] for k in idx) >= MINROWS:
            out += [k for k in idx if lnl[k] <= 16]
            i = j + 1
        else:
            i += 1
    return out


def one(args):
    sset, i = args
    b = B.load(i, sset)
    man = {x["ord"]: x for x in B.manifest(sset)}[i]
    st, ln, by, exact, img, img_of_thin = tower_flags(b)
    runs = list(zip(by.tolist(), ln.tolist()))
    start_to_k = {int(s): k for k, s in enumerate(st.tolist())}
    pr = int(np.searchsorted(st, b.p, side="right") - 1)
    out = dict(sset=sset, id=i, n=b.n, r=len(st), records=man["records"], cap_m=cap_m(man["records"], b.n))
    for L in (16, 18, 20, 24, 32):
        out[f"L{L}"] = replay(runs, b.p, b.n, limit=L)
        out[f"L{L}"]["wide_thin_runs"] = int(((ln > 16) & (ln <= L)).sum())

    def conv(ks):
        cs = set(int(k) for k in ks if k != pr and ln[k] <= 16)
        r = replay(runs, b.p, b.n, lambda pos, c, w: start_to_k.get(pos) not in cs)
        r["conv_runs"] = len(cs); r["conv_rows"] = int(sum(int(ln[k]) for k in cs))
        return r
    out["T1w8"] = conv(np.flatnonzero(img_of_thin & exact & (ln >= 8)))
    out["PF1"] = conv(perforated_runs(st, by, ln, b.p))
    return out


if __name__ == "__main__":
    sset = sys.argv[1]
    ids = B.split(sset)[int(sys.argv[2]) if len(sys.argv) > 2 else 0]   # W2 checker copy: split index (0 TRAIN/DEV, 1 HELD)
    with Pool(1) as p:
        for row in p.imap(one, [(sset, i) for i in ids]):
            print(json.dumps(row), flush=True)
