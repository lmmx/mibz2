"""R3 forward-band-sim: exact forward simulation of band-start paths (P8), independent of band_sim.py.

Inputs actually consumed by the mechanism: L (as maximal runs), p.  Everything the simulation uses is
derived from them (runs, R, fragments, C, psi/LF restricted to piece starts).  sa / isa / T are NOT used by
the mechanism; they are used only (a) by the Open replay's oracle check in verify.py (not here) and
(b) nowhere else in this file.  Open's sealed bands come from an exact replay of Open's arena, right-end
elimination and seal, copied from map/open-structure/verify.py (which matches block-costs.tsv on 17 columns).

usage: python3 fsim.py ID [ID ...]   -> one JSON line per block on stdout
"""
from __future__ import annotations

import csv
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

LIMIT = 16
INLINE = 16
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"


def costs_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return r
    raise KeyError(i)


# ---------------------------------------------------------------------------------------------------
# Open replay (copied from map/open-structure/verify.py run(): split, arena, elimination, seal)
# returns list of bands (I-start k, width, D-start dst, word bytes incl. bucket byte)
# ---------------------------------------------------------------------------------------------------
def open_bands(b):
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    pieces = []
    for s, w, c in zip(st.tolist(), ln.tolist(), by.tolist()):
        if w <= LIMIT:
            pieces.append((s, c, w, True))
        elif s <= p < s + w:
            if s < p:
                pieces.append((s, c, p - s, False))
            pieces.append((p, c, 1, True))
            if p + 1 < s + w:
                pieces.append((p + 1, c, s + w - p - 1, False))
        else:
            pieces.append((s, c, w, False))
    R = b.open_retained(LIMIT)
    m = int(R.sum())
    thin = np.bincount(L[R], minlength=256)
    thin_base = np.concatenate(([0], np.cumsum(thin)))[:256]
    strips = []
    seen = [0] * 256
    for s, c, w, k in pieces:
        if k:
            seen[c] += w
        else:
            strips.append((s, c, w, seen[c]))
    ns = len(strips)
    width = [0] + [s[2] for s in strips]
    word = [b""] + [bytes([s[1]]) for s in strips]
    top_dom, bot_dom = [], []
    x = 0
    for si, (s, c, w, tb) in enumerate(strips):
        if x < s:
            width.append(s - x); word.append(b""); g = len(width) - 1
            top_dom.append(g); bot_dom.append(g)
        top_dom.append(si + 1)
        x = s + w
    if x < n:
        width.append(n - x); word.append(b""); g = len(width) - 1
        top_dom.append(g); bot_dom.append(g)
    img = sorted(range(ns), key=lambda j: (strips[j][1], j))
    top_img, bot_img = [], []
    x = 0
    for j in img:
        s, c, w, tb = strips[j]
        rank = int(thin_base[c]) + tb
        if x < rank:
            width.append(rank - x); word.append(b""); g = len(width) - 1
            top_img.append(g); bot_img.append(g)
        bot_img.append(j + 1)
        x = rank
    if x < m:
        width.append(m - x); word.append(b""); g = len(width) - 1
        top_img.append(g); bot_img.append(g)
    top = top_img + top_dom
    bot = bot_dom + bot_img
    N = len(width)
    prv = [[0] * N, [0] * N]
    nxt = [[0] * N, [0] * N]
    for side, lst in ((0, top), (1, bot)):
        prev = 0
        for u in lst:
            nxt[side][prev] = u; prv[side][u] = prev; prev = u
        nxt[side][prev] = 0; prv[side][0] = prev

    def pop_tail(u, side):
        q = prv[side][u]; nxt[side][q] = 0; prv[side][0] = q

    def insert(at, u, side):
        nx = nxt[side][at]
        prv[side][u] = at; nxt[side][u] = nx; nxt[side][at] = u; prv[side][nx] = u

    def cut(u, side):
        a, z = prv[side][u], nxt[side][u]
        nxt[side][a] = z; prv[side][z] = a

    steps = 0
    put_bytes = 0
    left = n
    while left:
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        steps += 1
        left -= w
        if xx == yy:
            pop_tail(xx, 0); pop_tail(xx, 1)
            continue
        wx, wy = word[xx], word[yy]
        if wx and wy:
            put_bytes += len(wx) + len(wy)
        nw = wx + wy
        if aw <= bw:
            pop_tail(xx, 0); insert(yy, xx, 0); word[xx] = nw
            if aw == bw:
                cut(yy, 0); pop_tail(yy, 1)
            else:
                width[yy] = bw - w
        else:
            pop_tail(yy, 1); insert(xx, yy, 1); word[yy] = nw
            width[xx] = aw - w
    final_top = []
    u = nxt[0][0]
    while u:
        final_top.append(u); u = nxt[0][u]
    bot_start = {}
    acc = 0
    u = nxt[1][0]
    while u:
        bot_start[u] = acc; acc += width[u]; u = nxt[1][u]
    bands = []
    it = iter(final_top)
    nid = next(it); in_node = 0; k = 0
    for a in range(256):
        end = k + int(thin[a])
        while k < end:
            wdt = min(end - k, width[nid] - in_node)
            bands.append((k, wdt, bot_start[nid] + in_node, word[nid] + bytes([a])))
            in_node += wdt; k += wdt
            if in_node == width[nid]:
                nid = next(it, None); in_node = 0
    return dict(bands=bands, steps=steps, put_bytes=put_bytes, init_nodes=N - 1, final_nodes=len(final_top),
                strips=ns, m=m)


# ---------------------------------------------------------------------------------------------------
# Mechanism: F-piece table + forward simulation from band starts in row order
# ---------------------------------------------------------------------------------------------------
def piece_table(b):
    """F-piece table from L and p only.  Returns dict of numpy arrays.

    fragments: thick runs (width > LIMIT) split at p; fpos, fend, fbyte.
    F-pieces (F-row axis = row axis [0,n)): strip images LF(fragment) and maximal LF(R) blocks inside one
    F-bucket.  pstart (sorted), ptype (1 strip image, 0 LF(R) block), pfrag, pbyte, pdelta (strip: psi(j) =
    j + pdelta), pI (R block: I-rank of the successor of F-row pstart).  first[f] = piece containing fpos[f].
    """
    n, p, L = b.n, b.p, b.L
    R = b.open_retained(LIMIT)
    thick = ~R
    head = np.ones(n, bool)
    head[1:] = (L[1:] != L[:-1]) | (thick[1:] & ~thick[:-1])
    fmask = thick & head
    fpos = np.flatnonzero(fmask)
    # fragment end: next non-thick row or next fragment start
    brk = np.flatnonzero(np.diff(np.concatenate((thick.astype(np.int8), [0]))) == -1) + 1  # ends of thick stretches
    # end of fragment k = min(next fmask after fpos, next stretch end after fpos)
    nxt_f = np.append(fpos[1:], n)
    se = brk[np.searchsorted(brk, fpos, side="right")]
    fend = np.minimum(nxt_f, se)
    fbyte = L[fpos]
    nf = len(fpos)
    # LF of fragment starts: C[c] + #rows of byte c before fpos (computed by per-byte prefix count)
    # (a decoder gets this from Pass 1's per-byte counters; here vectorised from L)
    psi = b.psi()  # stable argsort of L (from L only)
    lf = np.empty(n, np.int64); lf[psi] = np.arange(n)
    fimg = lf[fpos]
    # F-row labels: strip id of psi(j) or -1 for LF(R)
    fid = np.full(n, -1, np.int64)
    fid[thick] = np.cumsum(fmask)[thick] - 1
    lab = fid[psi]
    F = L[psi]
    newp = np.ones(n, bool)
    newp[1:] = (lab[1:] != lab[:-1]) | (F[1:] != F[:-1])
    pstart = np.flatnonzero(newp)
    pidx = np.cumsum(newp) - 1
    np_ = len(pstart)
    pend = np.append(pstart[1:], n)
    pfrag = lab[pstart]
    ptype = (pfrag >= 0).astype(np.int8)
    pbyte = F[pstart]
    pdelta = np.zeros(np_, np.int64)
    sp = ptype == 1
    pdelta[sp] = fpos[pfrag[sp]] - pstart[sp]
    assert np.all(fimg[pfrag[sp]] == pstart[sp])
    # I-start of R blocks: number of LF(R) rows before pstart
    isR = lab < 0
    cumR = np.concatenate(([0], np.cumsum(isR)))
    pI = cumR[pstart]
    first = pidx[fpos]
    lastp = pidx[fend - 1]
    return dict(n=n, R=R, fpos=fpos, fend=fend, fbyte=fbyte, pstart=pstart, pend=pend, ptype=ptype,
                pfrag=pfrag, pbyte=pbyte, pdelta=pdelta, pI=pI, pidx=pidx, first=first, lastp=lastp,
                nf=nf, np=np_)


def simulate(b, T):
    """Walk R in row order; one forward simulation per band start.  Returns bands and per-step records."""
    n = b.n
    R = T["R"]
    pstart = T["pstart"].tolist(); pend = T["pend"].tolist(); ptype = T["ptype"].tolist()
    pfrag = T["pfrag"].tolist(); pbyte = T["pbyte"].tolist(); pdelta = T["pdelta"].tolist()
    pI = T["pI"].tolist(); pidx = T["pidx"]; first = T["first"].tolist()
    # R components (maximal row intervals of R)
    r8 = R.astype(np.int8)
    d = np.diff(np.concatenate(([0], r8, [0])))
    cs = np.flatnonzero(d == 1); ce = np.flatnonzero(d == -1)
    Dpre = np.concatenate(([0], np.cumsum(R)))  # D(x) = Dpre[x]
    bands = []          # (Dstart, width, Istart, word bytes, steps)
    step_src = []       # per thick step: source piece P (strip image)
    step_dst = []       # landing piece P'
    step_z = []         # landing row z
    band_of_step = []
    nb = 0
    for c0, c1 in zip(cs.tolist(), ce.tolist()):
        x = c0
        # j = 0 piece: sequential merge in a native lane (pidx lookup here)
        while x < c1:
            P = int(pidx[x])
            y = x
            dr = min(c1 - x - 1, pend[P] - y - 1)
            word = [pbyte[P]]
            j = 0
            while ptype[P] == 1:
                z = y + pdelta[P]
                # move-structure scan from the piece holding the fragment start
                Q = first[pfrag[P]]
                while pend[Q] <= z:
                    Q += 1
                step_src.append(P); step_dst.append(Q); step_z.append(z); band_of_step.append(nb)
                dr = min(dr, pend[Q] - z - 1)
                word.append(pbyte[Q])
                y = z; P = Q; j += 1
            Ist = pI[P] + (y - pstart[P])
            bands.append((int(Dpre[x]), dr + 1, Ist, bytes(word), j))
            nb += 1
            x += dr + 1
    return dict(bands=bands, cs=cs, ce=ce, step_src=np.array(step_src, np.int64),
                step_dst=np.array(step_dst, np.int64), step_z=np.array(step_z, np.int64),
                band_of_step=np.array(band_of_step, np.int64))


def stats(b, T, S):
    n = b.n
    pstart = T["pstart"]; first = T["first"]; pfrag = T["pfrag"]; pidx = T["pidx"]; lastp = T["lastp"]
    bands = S["bands"]
    w = np.array([len(bd[3]) for bd in bands])
    ht = np.array([bd[1] for bd in bands])
    src, dst, z = S["step_src"], S["step_dst"], S["step_z"]
    out = {}
    out["bands"] = len(bands)
    out["bands_lit"] = int((w == 1).sum()); out["bands_short"] = int(((w > 1) & (w <= INLINE)).sum())
    out["bands_long"] = int((w > INLINE).sum())
    out["steps"] = int((w - 1).sum())
    assert out["steps"] == len(src)
    out["steps_short"] = int((w - 1)[(w > 1) & (w <= INLINE)].sum()); out["steps_long"] = int((w - 1)[w > INLINE].sum())
    out["word_bytes"] = int(w.sum())
    out["fragments"] = int(T["nf"]); out["fpieces"] = int(T["np"])
    out["fpieces_strip"] = int(T["ptype"].sum()); out["fpieces_R"] = int(T["np"] - T["ptype"].sum())
    out["components"] = int(len(S["cs"]))
    # bands per component (serial dependency chain between band starts inside one R component)
    dst_b = np.array([bd[0] for bd in bands])
    Dcs = np.concatenate(([0], np.cumsum(b.open_retained(LIMIT))))[S["cs"]]
    comp = np.searchsorted(Dcs, dst_b, side="right") - 1
    bpc = np.bincount(comp, minlength=len(S["cs"]))
    out["bands_per_comp_hist_1_2_3_4_5plus"] = np.bincount(np.minimum(bpc, 5), minlength=6)[1:].tolist()
    # j=0 segments: component cut by F-piece boundaries (known before any simulation, sequential merge)
    R = T["R"]; rows = np.flatnonzero(R)
    prevR = np.concatenate(([False], R[:-1]))
    seg_start = R & (~prevR | np.concatenate(([True], pidx[1:] != pidx[:-1])))
    out["segments_j0"] = int(seg_start.sum())
    # scan from fragment-start piece
    scan = dst - first[pfrag[src]]
    out["scan_hist_0_8_9plus"] = np.bincount(np.minimum(scan, 9), minlength=10).tolist()
    out["scan_mean"] = float(scan.mean()) if len(scan) else 0.0
    out["scan_max"] = int(scan.max()) if len(scan) else 0
    # 2-level index: idx[z >> k] = piece holding row (z >> k) << k, scan to pidx[z]
    for k in (4, 5, 6, 7, 8):
        s2 = dst - pidx[(z >> k) << k]
        out[f"idx{k}_hist_0_1_2_3plus"] = np.bincount(np.minimum(s2, 3), minlength=4).tolist()
        out[f"idx{k}_max"] = int(s2.max()) if len(s2) else 0
    # rigid steps: source piece's fragment inside one F-piece
    rigid_piece = (lastp == first)                  # per fragment
    rig = rigid_piece[pfrag[src]]
    out["steps_rigid"] = int(rig.sum())
    out["frag_rigid"] = int(rigid_piece.sum())
    # super-steps after rigid-chain precomposition (per band: #branching + 1 if last transition rigid)
    bos = S["band_of_step"]
    nbr = np.bincount(bos[~rig], minlength=len(bands))
    lastrig = np.zeros(len(bands), bool)
    if len(src):
        endstep = np.flatnonzero(np.append(bos[1:] != bos[:-1], True))
        lastrig[bos[endstep]] = rig[endstep]
    out["super_steps"] = int(nbr.sum() + lastrig.sum())
    # chain words: sum over strip pieces of rigid-chain length (bytes to precompose, duplicated per piece)
    out["frag_overlap_mean"] = float(np.mean(lastp - first + 1))
    return out, rig, scan


def compare(OB, S):
    ob = sorted((dst, wdt, k, wd) for (k, wdt, dst, wd) in OB["bands"])
    sb = sorted((d, w, i, wd) for (d, w, i, wd, _) in S["bands"])
    if ob == sb:
        return dict(equal=True, open_bands=len(ob), sim_bands=len(sb))
    oset = set(ob); sset = set(sb)
    oD = set(x[0] for x in ob); sD = set(x[0] for x in sb)
    return dict(equal=False, open_bands=len(ob), sim_bands=len(sb), only_open=len(oset - sset),
                only_sim=len(sset - oset), Dbreaks_only_open=sorted(oD - sD)[:20], Dbreaks_only_sim=sorted(sD - oD)[:20])


def run(i, do_open=True):
    t0 = time.time()
    b = B.load(i)
    T = piece_table(b)
    S = simulate(b, T)
    st, _, _ = stats(b, T, S)
    out = dict(block=i, n=b.n, m=int(T["R"].sum()), r=int(len(b.runs()[0])))
    out.update(st)
    cr = costs_row(i)
    out["open_bands_tsv"] = int(cr["bands"]); out["open_steps_tsv"] = int(cr["steps"])
    out["open_put_bytes_tsv"] = int(cr["put_bytes"]); out["open_short_tsv"] = int(cr["bands_short"])
    out["open_long_tsv"] = int(cr["bands_long"])
    if do_open:
        OB = open_bands(b)
        out["open_replay_bands"] = len(OB["bands"]); out["open_replay_steps"] = OB["steps"]
        out["cmp"] = compare(OB, S)
    out["secs"] = round(time.time() - t0, 1)
    return out




# ---------------------------------------------------------------------------------------------------
# Variants (counting only; all inputs are the mechanism's own tables and its simulated paths)
# ---------------------------------------------------------------------------------------------------
def variants(b, T, S):
    out = {}
    pstart = T["pstart"]; pend = T["pend"]; ptype = T["ptype"]; pfrag = T["pfrag"]; pbyte = T["pbyte"]
    first = T["first"]; lastp = T["lastp"]; pidx = T["pidx"]
    src, dst, z, bos = S["step_src"], S["step_dst"], S["step_z"], S["band_of_step"]
    bands = S["bands"]; nb = len(bands)
    np_ = len(pstart)
    overlap = lastp - first + 1                    # F-pieces overlapping each fragment
    rigid_f = overlap == 1
    # ---- branching steps only: scan distribution and overlap distribution (step weighted) ----------
    br = ~rigid_f[pfrag[src]]
    sc = (dst - first[pfrag[src]])[br]
    ov = overlap[pfrag[src]][br]
    out["branch_steps"] = int(br.sum())
    out["branch_scan_hist_0_1_2_3_4_5_8_9plus"] = [int((sc == 0).sum()), int((sc == 1).sum()), int((sc == 2).sum()),
                                                   int((sc == 3).sum()), int((sc == 4).sum()),
                                                   int(((sc >= 5) & (sc <= 8)).sum()), int((sc >= 9).sum())]
    out["branch_overlap_hist_2_3_4_5_8_9_16_17plus"] = [int((ov == 2).sum()), int((ov == 3).sum()), int((ov == 4).sum()),
                                                        int(((ov >= 5) & (ov <= 8)).sum()), int(((ov >= 9) & (ov <= 16)).sum()),
                                                        int((ov >= 17).sum())]
    # branchless binary search depth over the fragment's overlap list: ceil(log2(overlap))
    out["branch_bsearch_depth_mean"] = float(np.ceil(np.log2(ov)).mean()) if len(ov) else 0.0
    # 2-level index restricted to branching steps
    for k in (4, 6, 8):
        s2 = (dst - pidx[(z >> k) << k])[br]
        out[f"branch_idx{k}_hist_0_1_2_3plus"] = np.bincount(np.minimum(s2, 3), minlength=4).tolist()
    # ---- rigid chains: per strip piece, number of rigid transitions before a branching/R piece -----
    succ = np.full(np_, -1, np.int64)
    sp = np.flatnonzero(ptype == 1)
    rp = sp[rigid_f[pfrag[sp]]]
    succ[rp] = first[pfrag[rp]]
    clen = np.zeros(np_, np.int64)
    # memoised chain length (forest; iterate in an order that resolves successors first)
    done = np.zeros(np_, bool)
    done[succ < 0] = True
    succ_l = succ.tolist(); clen_l = [0] * np_; done_l = done.tolist()
    maxdepth = 0
    for P0 in rp.tolist():
        if done_l[P0]:
            continue
        stack = []
        P = P0
        while not done_l[P]:
            stack.append(P); P = succ_l[P]
        base = clen_l[P]
        for Q in reversed(stack):
            base += 1; clen_l[Q] = base; done_l[Q] = True
        maxdepth = max(maxdepth, len(stack))
    clen = np.array(clen_l)
    out["rigid_pieces"] = int(len(rp)); out["chain_len_sum"] = int(clen.sum()); out["chain_len_max"] = int(clen.max())
    indeg = np.bincount(succ[rp], minlength=np_)
    out["rigid_forest_indeg_gt1"] = int((indeg > 1).sum())
    leaves = rp[indeg[rp] == 0]
    out["chain_store_leafpaths"] = int(clen[leaves].sum())   # bytes if each leaf-to-root path is one string
    # super-step segment lengths (bytes copied per super-step from chain store + 1 landing byte)
    # per band: walk its steps; a super-step = maximal run of rigid transitions + one branching transition
    seglens = []
    rig_s = rigid_f[pfrag[src]].tolist(); bos_l = bos.tolist()
    run_ = 0
    for k in range(len(rig_s)):
        run_ += 1
        endb = (k + 1 == len(rig_s)) or (bos_l[k + 1] != bos_l[k])
        if not rig_s[k] or endb:
            seglens.append(run_); run_ = 0
    seglens = np.array(seglens)
    out["super_steps_check"] = int(len(seglens))
    out["superstep_bytes_hist_1_2_3_4_8_9_16_17_32_33plus"] = [int((seglens == 1).sum()), int((seglens == 2).sum()),
        int((seglens == 3).sum()), int(((seglens >= 4) & (seglens <= 8)).sum()), int(((seglens >= 9) & (seglens <= 16)).sum()),
        int(((seglens >= 17) & (seglens <= 32)).sum()), int((seglens >= 33).sum())]
    # ---- suffix sharing (perfect memo): distinct suffixes of band piece itineraries -----------------
    seqs = [[] for _ in range(nb)]
    starts0 = []
    for bi, bd in enumerate(bands):
        pass
    # first piece of each band: pidx at its start row (row = D^-1(Dstart))
    rowsR = np.flatnonzero(T["R"])
    x0 = rowsR[np.array([bd[0] for bd in bands])]
    P0 = pidx[x0].tolist()
    dst_l = dst.tolist()
    for k in range(len(dst_l)):
        seqs[bos_l[k]].append(dst_l[k])
    intern = {}
    trans_states = 0
    for bi in range(nb):
        seq = [P0[bi]] + seqs[bi]
        sid = -1
        for j in range(len(seq) - 1, -1, -1):
            key = (seq[j], sid)
            v = intern.get(key)
            if v is None:
                v = len(intern); intern[key] = v
                if j < len(seq) - 1:
                    trans_states += 1
            sid = v
    out["distinct_suffix_states"] = len(intern)
    out["memo_perfect_steps"] = trans_states            # transitions computed once each
    # ---- single-slot memo per piece (most recent future cylinder), bands in D order ---------------
    # cylinder of step j: rows [y_j - Lm_j, y_j + Rm_j] with suffix minima of left/right piece margins
    executed = 0; hits = 0
    memo = {}
    ys_all = [[] for _ in range(nb)]
    z_l = z.tolist()
    for k in range(len(z_l)):
        ys_all[bos_l[k]].append(z_l[k])
    pstart_l = pstart.tolist(); pend_l = pend.tolist()
    for bi in range(nb):
        seq = [P0[bi]] + seqs[bi]
        ys = [int(x0[bi])] + ys_all[bi]
        w = len(seq)
        # suffix minima
        Lm = [0] * w; Rm = [0] * w
        lm = rm = 1 << 60
        for j in range(w - 1, -1, -1):
            lm = min(lm, ys[j] - pstart_l[seq[j]]); rm = min(rm, pend_l[seq[j]] - 1 - ys[j])
            Lm[j] = lm; Rm[j] = rm
        # walk with memo
        hitj = None
        for j in range(w - 1):
            mm = memo.get(seq[j])
            if mm is not None and mm[0] <= ys[j] <= mm[1]:
                hitj = j; break
            executed += 1
        if hitj is not None:
            hits += 1
        upto = w - 1 if hitj is None else hitj
        for j in range(upto):
            memo[seq[j]] = (ys[j] - Lm[j], ys[j] + Rm[j])
    out["memo1_executed_steps"] = executed; out["memo1_hits"] = hits
    # ---- word dedup -------------------------------------------------------------------------------
    wl = [bd[3] for bd in bands]
    longw = [x for x in wl if len(x) > INLINE]; shortw = [x for x in wl if 1 < len(x) <= INLINE]
    out["long_distinct"] = len(set(longw)); out["short_distinct"] = len(set(shortw))
    out["long_bytes"] = int(sum(len(x) for x in longw)); out["long_distinct_bytes"] = int(sum(len(x) for x in set(longw)))
    lw = np.array([len(x) for x in longw]) if longw else np.array([0])
    out["long_w_mean"] = float(lw.mean()); out["long_w_p50"] = float(np.median(lw)); out["long_w_max"] = int(lw.max())
    return out


def run2(i):
    t0 = time.time()
    b = B.load(i)
    T = piece_table(b)
    S = simulate(b, T)
    st, _, _ = stats(b, T, S)
    out = dict(block=i, n=b.n, m=int(T["R"].sum()), r=int(len(b.runs()[0])))
    out.update(st)
    out.update(variants(b, T, S))
    cr = costs_row(i)
    for k in ("bands", "steps", "put_bytes", "bands_short", "bands_long", "strips", "init_nodes", "final_nodes", "puts", "long_spells"):
        out["tsv_" + k] = int(cr[k])
    OB = open_bands(b)
    out["cmp"] = compare(OB, S)
    out["secs"] = round(time.time() - t0, 1)
    return out


def kernel_counts(b, T, S):
    """Counts for the native kernel design: compressed super-steps, idx_k + SIMD-8 scan tails, segments."""
    out = {}
    n = b.n
    pstart = T["pstart"]; pend = T["pend"]; ptype = T["ptype"]; pfrag = T["pfrag"]; first = T["first"]
    lastp = T["lastp"]; pidx = T["pidx"]
    src, dst, z, bos = S["step_src"], S["step_dst"], S["step_z"], S["band_of_step"]
    bands = S["bands"]; nb = len(bands)
    rigid_f = (lastp == first)
    rig = rigid_f[pfrag[src]]
    # super-step boundaries: a super-step ends at each branching transition, or at the band's last transition
    endb = np.append(bos[1:] != bos[:-1], True) if len(bos) else np.zeros(0, bool)
    ss_end = (~rig) | endb
    out["super_steps"] = int(ss_end.sum())
    out["super_branch"] = int((~rig).sum())                 # super-steps that end with a scan
    out["super_endR_rigid"] = int((rig & endb).sum())       # super-steps ending in R through a rigid chain (no scan)
    # scan length from idx_k for branching transitions (z = landing row in the branching fragment)
    zb = z[~rig]; db = dst[~rig]
    for k in (6, 7, 8, 9):
        s2 = db - pidx[(zb >> k) << k]
        h = np.bincount(np.minimum(s2, 16), minlength=17)
        out[f"bidx{k}_hist_0_15_16plus"] = h.tolist()
        out[f"bidx{k}_ge8"] = int((s2 >= 8).sum()); out[f"bidx{k}_ge16"] = int((s2 >= 16).sum())
        out[f"idx{k}_entries"] = int((n + (1 << k) - 1) >> k)
    # rigid forest stats
    out["fragments"] = int(T["nf"]); out["frag_rigid"] = int(rigid_f.sum())
    out["fpieces"] = int(T["np"]); out["fpieces_R"] = int((ptype == 0).sum())
    # emitted bytes per super-step (byte of the start piece + its rigid chain)
    sl = []
    cnt = 0
    for k in range(len(ss_end)):
        cnt += 1
        if ss_end[k]:
            sl.append(cnt); cnt = 0
    sl = np.array(sl) if sl else np.zeros(1, int)
    out["ss_bytes_le16"] = int((sl <= 16).sum()); out["ss_bytes_gt16"] = int((sl > 16).sum()); out["ss_bytes_max"] = int(sl.max())
    # segments (j=0 cuts): literal segments are whole literal bands
    R = T["R"]
    prevR = np.concatenate(([False], R[:-1]))
    seg_start = R & (~prevR | np.concatenate(([True], pidx[1:] != pidx[:-1])))
    ss = np.flatnonzero(seg_start)
    lit_seg = ptype[pidx[ss]] == 0
    out["segments"] = int(len(ss)); out["segments_literal"] = int(lit_seg.sum())
    w = np.array([len(bd[3]) for bd in bands])
    out["bands_lit"] = int((w == 1).sum()); out["bands_nonlit"] = int((w > 1).sum())
    # bands per non-literal segment (serial chain inside a lane task)
    rowsR = np.flatnonzero(R)
    bstart_rows = rowsR[np.array([bd[0] for bd in bands])]
    segid = np.searchsorted(ss, bstart_rows, side="right") - 1
    bps = np.bincount(segid[w > 1], minlength=len(ss))[~lit_seg]
    out["nonlit_seg_bands_hist_1_2_3_4plus"] = [int((bps == 1).sum()), int((bps == 2).sum()), int((bps == 3).sum()), int((bps >= 4).sum())]
    # super-steps per band: max and mean (lane occupancy)
    ssb = np.bincount(bos[ss_end], minlength=nb)
    out["super_per_nonlit_band_mean"] = float(ssb[w > 1].mean()); out["super_per_band_max"] = int(ssb.max())
    out["max_fpieces_u16"] = bool(T["np"] < 65536)
    return out


def run3(i):
    t0 = time.time()
    b = B.load(i)
    T = piece_table(b)
    S = simulate(b, T)
    st, _, _ = stats(b, T, S)
    out = dict(block=i, n=b.n, m=int(T["R"].sum()), r=int(len(b.runs()[0])), bands=st["bands"], steps=st["steps"],
               steps_rigid=st["steps_rigid"], bands_short=st["bands_short"], bands_long=st["bands_long"],
               word_bytes=st["word_bytes"])
    out.update(kernel_counts(b, T, S))
    cr = costs_row(i)
    for k in ("bands", "steps", "strips", "init_nodes", "final_nodes", "put_bytes"):
        out["tsv_" + k] = int(cr[k])
    out["bands_eq_tsv"] = out["bands"] == out["tsv_bands"]
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    if sys.argv[1] == "kern":
        for a in sys.argv[2:]:
            print(json.dumps(run3(int(a))), flush=True)
        sys.exit(0)
    fn = run2 if sys.argv[1] == "full" else run
    for a in sys.argv[2:] if sys.argv[1] == "full" else sys.argv[1:]:
        print(json.dumps(fn(int(a))), flush=True)
