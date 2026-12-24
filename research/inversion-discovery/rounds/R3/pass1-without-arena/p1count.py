"""R3 pass1-without-arena: Pass 1 record classes, and P8's inputs derived from Pass 1's outputs alone.

For each block:
  A. Pass 1 as shipped (construct_first_slot8): records by class (thin width 1, thin 2..16, thick first record,
     127-continuation), loop iterations (= maximal runs), thin/thick branch transitions, 127-merge-loop trip counts,
     queue chunk allocations (push_slow, CHUNK = 1008 ranks) and epoch-boundary runs, primary split.
  B. P8's input contract built ONLY from Pass 1 outputs (strip list pos, w, c, tb; per-byte counts; mark) plus
     C = prefix sums of Runs.counts (known before Pass 1, from the MTF front):
       strip image F-start f_s = C[c] + tb_s + TR_c(s)             (TR_c = thick rows of byte c before s, L order)
       F-pieces = strip images + image gaps, split at bucket boundaries   (P8's "F-piece table")
       image-gap I-start = base_c + (g - C[c]) - TR_c(images before g)
       L-side tiling = fragments + domain gaps (R-components); domain-gap D-start = g0 - thick rows before g0
       mark D(p) = p - thick rows before p
     and verified EXACTLY against oracles (lf, psi, R mask). Also Open's arena node count (init_nodes) as a
     cross-check that the strip list carries exactly the arena's information.
  C. Move pointers pidx(L-interval start) = F-piece containing that row (merge of the two tilings), its length,
     and the alternative directory dir[x >> b] (b = 6, 7, 8): cells and pieces per cell.
  D. (oracle, counting only, method of principal/screens/scan_len.py) band-start path steps z and the scan lengths
     from the per-fragment pointer and from the directory.
ANALYSIS ONLY: lf, psi, sa, isa are oracles used for verification and for counting P8 steps.
Usage: python3 p1count.py ID [ID ...]   (<= 8 blocks)   -> one JSON line per block on stdout."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

CAP, LIMIT, CHUNK, EPOCH = 127, 16, 1008, 1 << 16


def hist(a, edges=(0, 1, 2, 3, 4, 9)):
    """counts of a == 0, 1, 2, 3, in [4, 9), >= 9"""
    a = np.asarray(a)
    out = [int((a == e).sum()) for e in edges[:4]]
    out.append(int(((a >= 4) & (a < 9)).sum()))
    out.append(int((a >= 9).sum()))
    return out


def run(i):
    b = B.load(i)
    n, p, L = b.n, b.p, b.L
    man = {x['id']: x for x in B.manifest()}[i]
    st, ln, ch = b.runs()
    st = st.astype(np.int64); ln = ln.astype(np.int64); ch = ch.astype(np.int64)
    o = dict(block=i, n=int(n), r=int(len(st)))
    # ---------------- A. Pass 1 as shipped ------------------------------------------------------------
    nrec = (ln + CAP - 1) // CAP
    thin = ln <= LIMIT
    o['records'] = int(nrec.sum()); o['manifest_records'] = man['records']; o['manifest_runs'] = man['runs']
    o['thin1'] = int((ln == 1).sum()); o['thin2_16'] = int(((ln >= 2) & thin).sum())
    o['thick'] = int((~thin).sum()); o['cont'] = int((nrec[~thin] - 1).sum())
    assert o['thin1'] + o['thin2_16'] + o['thick'] + o['cont'] == o['records'] == man['records']
    assert o['r'] == man['runs']
    trips = nrec[~thin] - 1
    o['thick_ge127'] = int((ln[~thin] >= CAP).sum())            # take_thick enters the merge loop
    o['trip_1_2_3_4p'] = [int((trips == 1).sum()), int((trips == 2).sum()), int((trips == 3).sum()), int((trips >= 4).sum())]
    o['thick_w17_126'] = int(((~thin) & (ln < CAP)).sum())
    cls = (~thin).astype(np.int8)                                  # loop iteration = maximal run
    o['transitions'] = int((cls[1:] != cls[:-1]).sum())
    o['thick_after_thick'] = int(((cls[1:] == 1) & (cls[:-1] == 1)).sum())
    # primary and fragments (thick runs split at p, never reclassified)
    k = int(np.searchsorted(st, p, 'right') - 1)
    o['p_run_width'] = int(ln[k]); o['p_in_thick'] = bool(ln[k] > LIMIT)
    tpos, tw, tc = st[~thin], ln[~thin], ch[~thin]
    if ln[k] > LIMIT:
        j = int(np.searchsorted(tpos, st[k]))
        ps, pw = [], []
        if p > st[k]:
            ps.append(st[k]); pw.append(p - st[k])
        if p + 1 < st[k] + ln[k]:
            ps.append(p + 1); pw.append(st[k] + ln[k] - p - 1)
        tpos = np.concatenate((tpos[:j], np.array(ps, np.int64), tpos[j + 1:]))
        tw = np.concatenate((tw[:j], np.array(pw, np.int64), tw[j + 1:]))
        tc = np.concatenate((tc[:j], np.full(len(ps), ch[k], np.int64), tc[j + 1:]))
    ns = len(tpos)
    o['strips'] = int(ns)
    R = b.open_retained(LIMIT)
    m = int(R.sum()); o['m'] = m
    assert m == n - int(tw.sum())
    Rrows = np.flatnonzero(R).astype(np.int64)
    thin_cnt = np.bincount(L[Rrows], minlength=256).astype(np.int64)
    base = np.concatenate(([0], np.cumsum(thin_cnt)))[:256]
    # queue chunk allocations (each byte's first chunk and each full chunk go through push_slow)
    o['chunks'] = int(np.ceil(thin_cnt / CHUNK).sum())
    # thin runs whose ranks end at or cross an epoch boundary (epoch_ok false -> push_slow)
    Dcum = np.concatenate(([0], np.cumsum(R)))                    # D-rank of row x = Dcum[x]
    tst, tln = st[thin], ln[thin]
    m0 = Dcum[tst]
    o['epoch_runs'] = int((((m0 & (EPOCH - 1)) + tln) >= EPOCH).sum())
    # store mix (bytes written) per class, shipped kernel
    o['store_bytes_thin'] = int(36 * (o['thin1'] + o['thin2_16']))   # 32 B iota + 4 B slot cursor
    o['store_bytes_thick'] = int(20 * ns)                           # 12 B strip + thick[a], thick_rows[a]
    # ---------------- B. P8 contract from Pass 1 outputs only ------------------------------------------
    C = np.concatenate(([0], np.cumsum(np.bincount(L, minlength=256))))  # Runs.counts -> bucket starts (257)
    # tb_s: thin rows of byte c before pos_s (Pass 1's running count; here by a stable key search)
    keyR = np.sort(L[Rrows].astype(np.int64) * n + Rrows)
    Igl = np.searchsorted(keyR, tc * n + tpos)                       # base_c + tb_s
    tb = Igl - base[tc]
    oF = np.argsort(tc, kind='stable')                               # F order of strip images
    tw_o, tc_o = tw[oF], tc[oF]
    cs = np.cumsum(tw_o) - tw_o
    g0 = np.searchsorted(tc_o, tc_o, 'left')
    TR = np.empty(ns, np.int64); TR[oF] = cs - cs[g0]                # thick rows of byte c before s
    f = C[tc] + tb + TR                                              # strip image F-start
    lf = b.lf()
    o['check_f_eq_lf'] = bool((f == lf[tpos]).all())
    # F-pieces from the contract
    nonempty = np.flatnonzero(C[1:] > C[:-1])
    BF = np.unique(np.concatenate((C[nonempty], f, f + tw)))
    BF = BF[BF < n]
    o['fpieces'] = int(len(BF))
    is_img = np.isin(BF, f)
    o['fpieces_strip'] = int(is_img.sum()); o['fpieces_gap'] = int((~is_img).sum())
    # oracle F-pieces (principal scan_len.py definition): label change or F byte change
    frag = np.full(n, -1, np.int64)
    fid = np.repeat(np.arange(ns), tw)
    rows_thick = np.repeat(tpos, tw) + (np.arange(int(tw.sum())) - np.repeat(np.cumsum(tw) - tw, tw))
    frag[rows_thick] = fid
    lab = np.empty(n, np.int64); lab[lf] = frag
    F = np.sort(L, kind='stable')
    newp = np.ones(n, bool); newp[1:] = (lab[1:] != lab[:-1]) | (F[1:] != F[:-1])
    o['check_fpieces_eq_oracle'] = bool(np.array_equal(np.flatnonzero(newp), BF))
    # image-gap I-starts from tb (contract) vs oracle I-rank of psi(g)
    g = BF[~is_img]
    cg = np.searchsorted(C, g, 'right') - 1                          # bucket of each gap
    f_o = f[oF]
    CW = np.concatenate(([0], np.cumsum(tw_o)))
    TRB = np.concatenate(([0], np.cumsum(np.bincount(tc, weights=tw, minlength=256).astype(np.int64))))
    Igap = base[cg] + (g - C[cg]) - (CW[np.searchsorted(f_o, g)] - TRB[cg])
    psi = b.psi()
    Iorc = np.empty(n, np.int64); Iorc[:] = -1
    keyorder = np.argsort(L[Rrows].astype(np.int64) * n + Rrows, kind='stable')
    Iorc[Rrows[keyorder]] = np.arange(m)
    y = psi[g]
    o['check_gap_I_eq_oracle'] = bool((R[y].all()) and (Iorc[y] == Igap).all())
    # L-side tiling: fragments + domain gaps; D-starts of domain gaps; mark
    BL = np.unique(np.concatenate(([0], tpos, tpos + tw)))
    BL = BL[BL < n]
    is_frag = np.isin(BL, tpos)
    o['lpieces'] = int(len(BL)); o['domain_gaps'] = int((~is_frag).sum())
    dg = BL[~is_frag]
    TA = np.concatenate(([0], np.cumsum(tw)))
    Dg = dg - TA[np.searchsorted(tpos, dg)]                          # thick rows before dg = widths of strips starting before
    o['check_gap_D_eq_oracle'] = bool((Dg == Dcum[dg]).all())
    markD = p - TA[np.searchsorted(tpos, p)]
    o['check_mark'] = bool(markD == Dcum[p] and R[p])
    # Open's arena (retained coordinates: image gaps from successive differences of base_c + tb, NOT split at buckets)
    imgrank = np.sort(base[tc] + tb)
    xs = np.concatenate(([0], imgrank)); xe = np.concatenate((imgrank, [m]))
    open_img_gaps = int((xe > xs).sum())
    o['open_img_gaps'] = open_img_gaps
    o['init_nodes_model'] = int(ns + o['domain_gaps'] + open_img_gaps)
    # zero-width (empty) gaps, kept as slots by Open's arena, dropped by P8's tables
    o['zero_domain_gaps'] = int(ns + 1 - o['domain_gaps'])
    o['zero_img_gaps_open'] = int(ns + 1 - open_img_gaps)
    # ---------------- C. move pointers and directory ----------------------------------------------------
    pidx_all = np.cumsum(np.isin(np.arange(n), BF)) - 1              # F-piece of every row (oracle-free given BF)
    o['merge_steps'] = int(len(BL) + len(BF))
    for bits in (5, 6, 7, 8):
        cells = (n + (1 << bits) - 1) >> bits
        first = pidx_all[np.arange(cells) << bits]
        last = pidx_all[np.minimum(((np.arange(cells) + 1) << bits) - 1, n - 1)]
        o[f'dir{bits}_cells'] = int(cells)
        o[f'dir{bits}_pieces_per_cell_mean'] = float((last - first + 1).mean())
    # ---------------- D. band-start path steps (oracle; principal's maximal G-band definition) -----------
    sa = b.sa.astype(np.int64); isa = b.isa()
    tR = sa[Rrows]; pos_ = np.sort(tR)
    kk = np.searchsorted(pos_, tR, side='right')
    nxt = np.where(kk < m, pos_[np.minimum(kk, m - 1)], pos_[0] + n)
    w = nxt - tR
    head = np.zeros(n, bool); head[st] = True
    Ht = head[isa].astype(np.int64); CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    a, a2 = Rrows[:-1], Rrows[1:]
    same = (a2 == a + 1) & (w[:-1] == w[1:]) & ((CH[tR[1:] + w[1:]] - CH[tR[1:] + 1]) == 0) & (F[a] == F[a2])
    bst = np.concatenate(([True], ~same))
    o['bands_sim'] = int(bst.sum())
    t0 = tR[bst]; ws = w[bst]
    tot = int((ws - 1).sum()); o['steps'] = tot
    rep = np.repeat(np.arange(len(ws)), ws - 1)
    off = np.arange(tot) - np.repeat(np.cumsum(ws - 1) - (ws - 1), ws - 1) + 1
    z = isa[(t0[rep] + off) % n]
    assert (frag[z] >= 0).all()
    sc_frag = pidx_all[z] - pidx_all[tpos[frag[z]]]
    o['scan_frag_hist'] = hist(sc_frag); o['scan_frag_mean'] = float(sc_frag.mean())
    for bits in (5, 6, 8):
        sc_dir = pidx_all[z] - pidx_all[(z >> bits) << bits]
        o[f'scan_dir{bits}_hist'] = hist(sc_dir); o[f'scan_dir{bits}_mean'] = float(sc_dir.mean())
    # band starts: F-piece lookups needed at j = 0 (first band start of each R-component uses the merge pointer)
    xb = Rrows[bst]
    o['band_starts_first_in_component'] = int(np.isin(xb, dg).sum())
    return o


if __name__ == '__main__':
    ids = [int(a) for a in sys.argv[1:]]
    assert len(ids) <= 8
    for i in ids:
        print(json.dumps(run(i)), flush=True)
