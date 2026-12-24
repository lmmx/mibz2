"""Independent recount for the spell-settle-census check (R9).
Uses only tour return-word lengths from the analysis oracle sa (counting only), T for word content and
RLE1/CRC replay. No Open replay: class by word length (1 literal, 2..16 inline, >16 LONG)."""
import sys, json, binascii, numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

REV8 = np.array([int(f'{i:08b}'[::-1], 2) for i in range(256)], np.uint8)
def rev32(x): return int(f'{x:032b}'[::-1], 2)
def crc_bzip2(b): return rev32(binascii.crc32(REV8[b].tobytes()))

def rle1(T):
    """greedy bzip2 RLE1 decode; returns expanded bytes and quartet start positions"""
    n = len(T); eq = np.zeros(n, bool)
    if n >= 4: eq[:n-3] = (T[:n-3] == T[1:n-2]) & (T[1:n-2] == T[2:n-1]) & (T[2:n-1] == T[3:])
    cand = np.flatnonzero(eq)
    q = []; last = -1
    for c in cand:
        if c >= last:
            q.append(int(c)); last = c + 5
    q = np.array(q, np.int64)
    parts = []; prev = 0
    for s in q:
        assert s + 4 < n, 'RunUnfinished'
        parts.append(T[prev:s+4]); parts.append(np.full(int(T[s+4]), T[s], np.uint8)); prev = s + 5
    parts.append(T[prev:])
    return np.concatenate(parts), q

def one(i):
    b = B.load(i)
    rows, t, lens = b.tour(b.open_retained())
    assert t[0] == 0 and rows[0] == b.p
    m = len(lens); cls = np.where(lens == 1, 0, np.where(lens <= 16, 1, 2))
    lg = cls == 2
    out, q = rle1(b.T)
    crc_ok = crc_bzip2(out) == b.crc
    # quartets inside one word vs across a seam
    wid = np.searchsorted(t, np.arange(b.n), side='right') - 1
    inside = int(np.sum(wid[q] == wid[q + 3])) if len(q) else 0
    # distinct long words by content
    words = {bytes(b.T[s:s+l]) for s, l in zip(t[lg], lens[lg])}
    longcls = lg.astype(np.int8)
    trans = int(np.sum(longcls[1:] != longcls[:-1]))
    litcls = (cls == 0).astype(np.int8)
    lit_trans = int(np.sum(litcls[1:] != litcls[:-1]))
    seam_eq = int(np.sum(b.T[t[1:] - 1] == b.T[t[1:]]))
    # long runs
    lr = int(np.sum(lg & ~np.concatenate(([False], lg[:-1]))))
    return dict(id=i, n=b.n, N=len(out), crc_ok=bool(crc_ok), m=m,
                lit=int((cls == 0).sum()), inl=int((cls == 1).sum()), lng=int(lg.sum()),
                long_bytes=int(lens[lg].sum()), long_ceil32=int(np.sum((lens[lg] + 31) // 32)),
                long_max=int(lens.max()), distinct_long=len(words), long_trans=trans, lit_trans=lit_trans,
                long_runs=lr, frames=len(q), q_inside=inside, seam_eq=seam_eq)

if __name__ == '__main__':
    tot = {}
    for a in sys.argv[1:]:
        r = one(int(a)); print(json.dumps(r), flush=True)
        for k, v in r.items():
            if isinstance(v, (int,)) and not isinstance(v, bool) and k != 'id': tot[k] = tot.get(k, 0) + v
            if k == 'long_max': tot[k] = max(tot.get(k, 0), v) if False else tot[k]
    print('TOTAL', json.dumps(tot))
