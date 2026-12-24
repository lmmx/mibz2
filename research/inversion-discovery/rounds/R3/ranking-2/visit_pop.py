#!/usr/bin/env python3
"""R3 RANKING-2 seed census: where do Open's visits sit (identifier vs non-identifier literal, inline, long),
and how many lie wholly inside text-LZ77 phrases >= 64 B / >= 256 B (the copy-hybrid prize population)?
sa, lcp, T are ANALYSIS ORACLES (counting only). Identifier visit = literal visit in a tour-order literal
streak >= 32 (census-tour 2.2 definition). LZ77 = greedy, LPF from sa/lcp (map/census-tour/census.py lpf/lz77).
Replay: python3 rounds/R3/ranking-2/visit_pop.py 5 43 71 93 257 285 315 327 > rounds/R3/ranking-2/visit_pop.out"""
import sys, json
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-tour")
import blocks as B
from census import lpf, lz77

def streak_len(flag):
    """length of the maximal run of True containing each position (0 where False)"""
    f = flag.astype(np.int8)
    d = np.diff(np.concatenate(([0], f, [0])))
    s, e = np.flatnonzero(d == 1), np.flatnonzero(d == -1)
    out = np.zeros(len(flag), np.int64)
    ln = e - s
    idx = np.repeat(np.arange(len(s)), ln)
    pos = np.concatenate([np.arange(a, b) for a, b in zip(s, e)]) if len(s) else np.zeros(0, np.int64)
    out[pos] = ln[idx]
    return out

def byte_class(c):
    cls = np.full(len(c), 5, np.int8)                      # 5 = other ASCII
    cls[(c >= 48) & (c <= 57)] = 0                          # digit
    cls[((c >= 97) & (c <= 102)) | ((c >= 65) & (c <= 70))] = 1   # hex letter
    let = ((c >= 97) & (c <= 122)) | ((c >= 65) & (c <= 90))
    cls[let & (cls == 5)] = 2                               # other letter
    cls[np.isin(c, np.frombuffer(b'{}[]:,"', np.uint8))] = 3  # JSON structural
    cls[c >= 128] = 4                                       # UTF-8 byte
    return cls

CN = ["digit", "hexlet", "letter", "struct", "utf8", "other"]
tot = {}
def add(k, v):
    tot[k] = tot.get(k, 0) + int(v)

for i in map(int, sys.argv[1:]):
    b = B.load(i); n = b.n
    mask = b.open_retained(16)
    rows, t, lens = b.tour(mask)
    m = len(rows)
    lit = lens == 1
    sl = streak_len(lit)
    ident = lit & (sl >= 32)
    nlit = lit & ~ident
    inl = (lens >= 2) & (lens <= 16)
    lng = lens > 16
    st, ln, _ = b.runs()
    width = np.repeat(ln, ln)[rows]
    best = lpf(b.sa.astype(np.int64), b.lcp, cap=n)
    z, starts = lz77(best)
    starts = np.asarray(starts, np.int64)
    ph = np.diff(np.append(starts, n))
    k = np.searchsorted(starts, t, side="right") - 1
    inside = (t + lens) <= (starts[k] + ph[k])
    plen = ph[k]
    rec = dict(block=i, n=int(n), m=int(m), z=int(z))
    for name, sel in (("ident", ident), ("nlit", nlit), ("inline", inl), ("long", lng)):
        rec[name] = int(sel.sum()); add(name, sel.sum())
        for L_ in (64, 256):
            c = int((sel & inside & (plen >= L_)).sum()); rec[f"{name}_in{L_}"] = c; add(f"{name}_in{L_}", c)
    for L_ in (64, 256):
        c = int((ph >= L_).sum()); rec[f"phr{L_}"] = c; add(f"phr{L_}", c)
        c = int((inside & (plen >= L_)).sum()); add(f"all_in{L_}", c)
        add(f"bytes_in{L_}", int(ph[ph >= L_].sum()))
    add("m", m); add("n", n); add("z", z)
    # non-identifier literal visits: thin-run width class and byte class
    w = width[nlit]
    for lo, hi in ((1, 1), (2, 7), (8, 16)):
        add(f"nlit_w{lo}_{hi}", ((w >= lo) & (w <= hi)).sum())
    cls = byte_class(b.T[t[nlit]])
    for c_ in range(6):
        add(f"nlit_{CN[c_]}", (cls == c_).sum())
    # streak length mix of non-identifier literal visits
    s_ = sl[nlit]
    for lo, hi in ((1, 1), (2, 7), (8, 31)):
        add(f"nlit_streak{lo}_{hi}", ((s_ >= lo) & (s_ <= hi)).sum())
    print(json.dumps(rec), flush=True)

M = tot["m"]
print("POOLED", json.dumps(tot))
print(f"pooled m {M}: ident {tot['ident']/M:.3f} nlit {tot['nlit']/M:.3f} inline {tot['inline']/M:.3f} long {tot['long']/M:.3f}")
for L_ in (64, 256):
    print(f">= {L_} B phrases: {tot[f'phr{L_}']} ({tot[f'phr{L_}']/M:.4f} m), bytes {tot[f'bytes_in{L_}']/tot['n']:.3f} of n; "
          f"visits wholly inside {tot[f'all_in{L_}']/M:.3f} m; of which ident {tot[f'ident_in{L_}']/M:.3f} nlit {tot[f'nlit_in{L_}']/M:.3f} "
          f"inline {tot[f'inline_in{L_}']/M:.3f} long {tot[f'long_in{L_}']/M:.3f}; nlit inside / nlit {tot[f'nlit_in{L_}']/tot['nlit']:.3f}")
nl = tot["nlit"]
print("nlit width classes: " + " ".join(f"{k[5:]} {tot[k]/nl:.3f}" for k in tot if k.startswith("nlit_w")))
print("nlit byte classes: " + " ".join(f"{c} {tot['nlit_'+c]/nl:.3f}" for c in CN))
print("nlit streak lengths: " + " ".join(f"{k[5:]} {tot[k]/nl:.3f}" for k in tot if k.startswith("nlit_streak")))
