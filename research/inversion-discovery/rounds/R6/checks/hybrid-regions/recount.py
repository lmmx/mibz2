"""Independent recount of hybrid-regions class/visit/seam counts (own implementation; sa used as oracle only)."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B
AID = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF$-": AID[ch] = True
tot = {}
def add(k, v): tot[k] = tot.get(k, 0) + v
for bid in map(int, sys.argv[1:]):
    b = B.load(bid); n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    F = np.sort(L)
    thin = ln <= 16
    cls_run = np.full(len(st), 3)
    fi = AID[F[st]] & AID[F[st + ln - 1]] & AID[by]
    cls_run[thin & fi] = 0
    cls_run[thin & ~fi & (ln == 1)] = 1
    cls_run[thin & ~fi & (ln > 1)] = 2
    runid = np.repeat(np.arange(len(st)), ln)
    crow = cls_run[runid]
    R = crow != 3
    if crow[p] == 3: crow[p] = 1; R[p] = True
    psi = b.psi()
    lit = R & R[psi]
    # tour order: rows of R sorted by time
    rows = np.flatnonzero(R)
    order = rows[np.argsort(b.sa[rows])]
    t = b.sa[order]
    gap = np.diff(np.append(t, t[0] + n))  # bytes spelled per visit
    c = crow[order]
    cn = np.roll(c, -1)
    add('n', n); add('m', len(rows)); add('r', len(st))
    for k, name in enumerate(['I', 'N1', 'N2', 'T']):
        add(name + '_runs', int((cls_run == k).sum()))
        add(name + '_visits', int((crow[R] == k).sum()))
        add(name + '_lit', int((lit & (crow == k)).sum()))
        add(name + '_bytes', int(gap[c == k].sum()))
    add('seam_thin', int((c != cn).sum()))
    add('seam_IN', int(((c == 0) != (cn == 0)).sum()))
    add('seam_N1N2', int((((c == 1) & (cn == 2)) | ((c == 2) & (cn == 1))).sum()))
    tc = crow.copy(); tc[~R] = 3
    add('text_thin_thick', int(((tc[1:] == 3) != (tc[:-1] == 3)).sum()))
print(json.dumps(tot, indent=0))
