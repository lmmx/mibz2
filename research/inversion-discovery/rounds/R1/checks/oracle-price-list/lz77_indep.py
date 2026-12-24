#!/usr/bin/env python3
"""Independent LZ77 (checker for R1 oracle-price-list). TEXT ONLY: uses the capture T (an analysis
oracle) but NOT sa/lcp/isa and NOT census-text's ct module. Exact greedy self-referential LZ77 of the
linear pre-RLE1 text (overlap allowed: source start j < t, source may run into the phrase), source = the
MOST RECENT j achieving the longest match (the candidate's choice). Method: bigram position index, then
candidate filtering char by char, then vectorised lcp of the surviving candidates.

Per block it records z, literals, the candidate's 4x3 histogram (length class x source-distance class),
long excess bytes over 99.8 B, and hazards the candidate does not price: overlapping copies (d < l),
copies needing a pattern fill (d < 16 and d < l, or d < 32/64 for wider vectors), and store-forwarding
exposure (source starts within the last 64 / 256 B written).
Usage: python3 lz77_indep.py ID [ID ...] -> appends out/lz77_indep.jsonl
"""
import json, os, sys, time
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
L1, L2 = 32 * 1024, 256 * 1024
LONG_REF = 99.8


def lz77(T):
    n = len(T)
    Ti = T.astype(np.int64)
    key = Ti[:-1] * 256 + Ti[1:]
    order = np.argsort(key, kind='stable')          # positions grouped by bigram, ascending inside
    skey = key[order]
    gstart = np.searchsorted(skey, key, side='left')  # group start for the bigram at each position
    # rank of position j inside its group (positions ascending): pos_in_group[j]
    pig = np.empty(n - 1, np.int64)
    pig[order] = np.arange(n - 1) - np.searchsorted(skey, skey, side='left')
    # previous occurrence of the same single byte
    o1 = np.argsort(Ti, kind='stable')
    prev1 = np.full(n, -1, np.int64)
    same = Ti[o1[1:]] == Ti[o1[:-1]]
    prev1[o1[1:][same]] = o1[:-1][same]
    ar = np.arange(4096)
    starts, lens, srcs = [], [], []
    t = 0
    while t < n:
        if t <= n - 2:
            g0 = gstart[t]
            cnt = pig[t]                      # number of earlier positions with the same bigram
        else:
            cnt = 0
        if cnt == 0:
            j = prev1[t]
            starts.append(t); lens.append(1 if j >= 0 else 0); srcs.append(int(j))
            t += 1
            continue
        c = order[g0:g0 + cnt]               # all j < t with T[j:j+2] == T[t:t+2]
        k = 2
        maxlen = n - t
        while True:
            if k >= maxlen:
                l = maxlen; src = int(c.max()); break
            if len(c) <= 256:
                res = np.full(len(c), -1, np.int64)
                alive = np.arange(len(c)); off = k; W = 32
                while len(alive) and off < maxlen:
                    w = min(W, maxlen - off)
                    A = T[c[alive, None] + off + ar[:w]]
                    Bv = T[t + off:t + off + w]
                    neq = A != Bv
                    anyn = neq.any(axis=1)
                    first = np.argmax(neq, axis=1)
                    res[alive[anyn]] = off + first[anyn]
                    alive = alive[~anyn]
                    off += w
                    W = min(W * 2, 4096)
                res[alive] = maxlen
                l = int(res.max()); src = int(c[res == l].max()); break
            m = T[c + k] == T[t + k]
            if not m.any():
                l = k; src = int(c.max()); break
            c = c[m]; k += 1
        starts.append(t); lens.append(l); srcs.append(src)
        t += l
    return np.array(starts, np.int64), np.array(lens, np.int64), np.array(srcs, np.int64)


def hist(l, d):
    lc = np.select([l <= 16, l <= 32, l <= 64], [0, 1, 2], 3)
    dc = np.select([d <= L1, d <= L2], [0, 1], 2)
    h = np.zeros((4, 3), np.int64)
    np.add.at(h, (lc, dc), 1)
    return h.tolist(), float(np.maximum(l[l > 64] - LONG_REF, 0).sum())


def verify(T, st, ln, sr):
    """decode the parse with forward byte-copy semantics and compare with T (exact, whole block)"""
    n = len(T)
    out = np.zeros(n, np.uint8)
    for s, l, q in zip(st.tolist(), ln.tolist(), sr.tolist()):
        if l == 0:
            out[s] = T[s]          # literal: the byte itself is the record
            continue
        d = s - q
        if d >= l:
            out[s:s + l] = out[q:q + l]
        else:                      # self-overlap: period d
            reps = -(-l // d)
            out[s:s + l] = np.tile(out[q:s], reps)[:l]
    return int((out != T).sum())


def run(i):
    t0 = time.time()
    b = B.load(i)
    T, n = b.T, b.n
    st, ln, sr = lz77(T)
    cp = ln > 0
    lit = int((~cp).sum())
    l, d = ln[cp], (st - sr)[cp]
    h, exc = hist(l, d)
    o = dict(id=i, n=n, z=int(len(st)), literals=lit, copies=int(cp.sum()), hist=h, long_excess=exc,
             sum_len=int(ln.sum() + lit), mean_len=round(n / len(st), 3),
             overlap_d_lt_l=int((d < l).sum()), patfill_d_lt16=int(((d < 16) & (d < l)).sum()),
             patfill_d_lt32=int(((d < 32) & (d < l)).sum()), patfill_d_lt64=int(((d < 64) & (d < l)).sum()),
             d_lt16=int((d < 16).sum()), d_lt64=int((d < 64).sum()), d_lt256=int((d < 256).sum()),
             d_lt1024=int((d < 1024).sum()),
             len1=int((l == 1).sum()), len_le4=int((l <= 4).sum()), len_le8=int((l <= 8).sum()),
             bytes_overlap=int(l[d < l].sum()),
             verify_bad=verify(T, st, ln, sr))
    # length-class outcome sequence: mispredict model for a 2-level branch tree (<=16? then <=32? <=64?)
    lc = np.select([ln <= 16, ln <= 32, ln <= 64], [0, 1, 2], 3)
    o['class_changes'] = int((lc[1:] != lc[:-1]).sum())
    o['gt16_after_le16'] = int(((lc[1:] > 0) & (lc[:-1] == 0)).sum())
    o['secs'] = round(time.time() - t0, 2)
    np.savez_compressed(os.path.join(HERE, 'out', f'lz77_b{i:03d}.npz'), st=st, ln=ln, sr=sr)
    return o


if __name__ == '__main__':
    os.makedirs(os.path.join(HERE, 'out'), exist_ok=True)
    with open(os.path.join(HERE, 'out', 'lz77_indep.jsonl'), 'a') as f:
        for a in sys.argv[1:]:
            o = run(int(a))
            f.write(json.dumps(o) + '\n'); f.flush()
            print(o['id'], 'z', o['z'], 'lit', o['literals'], 'bad', o['verify_bad'], 'ovl', o['overlap_d_lt_l'],
                  'pf16', o['patfill_d_lt16'], 'd<64', o['d_lt64'], 'secs', o['secs'], flush=True)
