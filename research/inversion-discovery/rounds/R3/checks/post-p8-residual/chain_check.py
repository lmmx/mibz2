"""Chain precomposition models x prefix reuse (checker; runs-only paths from p8ref.Col, oracle-free).
Per band path y_0..y_{w-1} (P8 band starts), lookup sites j = 0..w-1 (site w-1 = terminal LFR lookup excluded below,
counted as 'finish'); a 'step site' j in 0..w-2 maps y_j -> y_{j+1}.
  fine fragment at y_j (j >= 1): S_{j-1} ∩ piece(y_j), S_{j-1} = strip whose rows contain y_j (record, target);
  candidate's fragment at y_0: thin L-run(x) ∩ piece(x)  (needs a per-thin-run table).
  STf(y) := piece(y) is a strip piece and psi(fragment(y)) lies in one F-piece.
  coarse single-target sg(j) (principal's native): strip S_{j-1} lies wholly inside one F-piece (j >= 1).
Models (dependent lookups over step sites):
  V1 candidate (combo.py): site 0 always; site j >= 1 iff not STf(y_{j-1}) (site-0 fragment = thin run).
  V2 record-implementable: as V1 but site 1 needs a lookup unless S_0 is coarse single-target.
  V3 principal native csteps: count step sites j >= 1 unless sg(j) and sg(j-1)... (csteps += !(sg && prev_sg)).
Also: prefix reuse own sites (j >= r), and both. Table sizes: (strip, target) entries; thin-run fragments used."""
import sys, json, bisect
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/post-p8-residual')
import blocks as B
import p8ref as P

for a in sys.argv[1:]:
    bid = int(a)
    b = B.load(bid)
    col = P.Col(b.L, b.p, 16)
    pieces, pstart = col.pieces, col.pstart
    L = col.L
    n = col.n
    # strip segments (L-row ranges) indexed by their F-piece: piece k (kind 0) = LF(S), S = [s, s+len-1]
    def piece_of(y):
        return bisect.bisect_right(pstart, y) - 1
    # coarse single target per strip piece k: rows of S (as F rows) inside one F-piece
    def S_of(k):
        f0, f1, kind, d = pieces[k]
        s = d[0]
        return s, s + (f1 - f0)
    sg_cache = {}
    def sg(k):
        if k not in sg_cache:
            s, e = S_of(k)
            sg_cache[k] = piece_of(s) == piece_of(e)
        return sg_cache[k]
    # fine ST: fragment = [lo, hi] ⊆ piece q, q strip piece -> image rows inside one piece
    def st_interval(lo, hi, q):
        f0, f1, kind, d = pieces[q]
        if kind != 0:
            return False
        s = d[0]
        return piece_of(s + lo - f0) == piece_of(s + hi - f0)
    # thin-run bounds for site-0 fragments
    head = np.ones(n, bool); head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    bands, ctr = P.simulate(col, per_band=True)
    _, ctr_r = P.simulate(col, reuse=True, per_band=True)
    rlist = [q[2] for q in ctr_r['per_band']]
    tot = dict(steps=0, V1=0, V2=0, V3=0, reuse=0, V1r=0, V2r=0, bands=len(bands))
    entries = set(); thin_frags = set()
    for bi, (x, dr, word, a_, I) in enumerate(bands):
        # path rows and the strip piece used at each step
        y = x; path = [x]; used = []
        while True:
            k = piece_of(y)
            if pieces[k][2] == 1:
                break
            used.append(k)
            f0, f1, kind, d = pieces[k]
            y = d[0] + (y - f0)
            path.append(y)
        w = len(path)                     # path[0..w-1]; step sites 0..w-2
        ns = w - 1
        if ns <= 0:
            continue
        # STf at y_j for j = 0..w-2
        STf = []
        for j in range(ns):
            q = piece_of(path[j])
            f0, f1, kind, d = pieces[q]
            if j == 0:
                ri = bisect.bisect_right(st, path[0]) - 1
                rs = st[ri]; re_ = (st[ri + 1] - 1) if ri + 1 < len(st) else n - 1
                lo, hi = max(rs, f0), min(re_, f1)
                thin_frags.add((ri, q))
            else:
                s, e = S_of(used[j - 1])
                lo, hi = max(s, f0), min(e, f1)
                entries.add((used[j - 1], q))
            STf.append(st_interval(lo, hi, q))
        # V1: site 0 always; site j>=1 iff not STf(j-1)
        v1 = [True] + [not STf[j - 1] for j in range(1, ns)]
        # V2: site 1 needs lookup unless S_0 coarse single-target
        v2 = list(v1)
        if ns >= 2:
            v2[1] = not sg(used[0])
        # V3: principal csteps over steps: step j (0-based) counts unless sg(j) and sg(j-1); sg for step 0 = False
        sgl = [False] + [sg(used[j - 1]) for j in range(1, ns)]
        v3 = [True] + [not (sgl[j] and sgl[j - 1]) for j in range(1, ns)]
        r = rlist[bi]
        tot['steps'] += ns; tot['V1'] += sum(v1); tot['V2'] += sum(v2); tot['V3'] += sum(v3)
        tot['reuse'] += ns - r
        # with reuse: own sites j >= r; site r always looks up (fresh row), later sites by rule
        own1 = [j == r or v1[j] for j in range(r, ns)]
        own2 = [j == r or v2[j] for j in range(r, ns)]
        tot['V1r'] += sum(own1); tot['V2r'] += sum(own2)
    out = dict(block=bid, **tot)
    for k in ('V1', 'V2', 'V3', 'reuse', 'V1r', 'V2r'):
        out['ratio_' + k] = tot[k] / tot['steps']
    out['table_entries_strip_target'] = len(entries)
    out['strip_pieces'] = col.stats['strip_pieces']
    out['thin_run_fragments_used_site0'] = len(thin_frags)
    print(json.dumps(out), flush=True)
