"""Check of R4 offset-rule-visits: RIF (rigid-image fusion) recomputed from the DECODER's view.

Input per block: Open's links from openc.links(L, p) (runs + p only; real seal codes).  Two twin notions:
  code : the realisable test links[a+1] == links[a] + 1  (same CODE, next + 1), eq = same code   <- decoder
  cont : the inventor's oracle notion (equal word CONTENT; the inventor used lcp)                 <- oracle
static(Wmin): units = maximal D-runs of fusable pairs f2(a) = tw(a) & eq(succ a); F = rows of units of width
>= Wmin; protected = mark D(p) AND Open's 96 anchors (out_tail_tour.rs:978); Y = succ(F) - protected.
Heads = kept rows whose successor is in Y.  Groups = maximal D-runs of heads with equal PART CODE SEQUENCES
(decoder: one composite code per group); for comparison also equal composite CONTENT (poly hash of bytes).
Events = intervals of the BFS interval walk (depth >= 1), same definition as the inventor's rif2/rif3 walk.
Exactness: the contracted tour from the mark, spelled ONLY from group composite words built from code_word
(no T), compared with T (oracle used only to compare).  Lanes: Open's 96-anchor lane accounting with
taken == m* and trace_cycle.  Also: walked rows vs |Y|, code space, per-part composite construction counts,
Lemma-L2 per-code-rigidity coverage, near-reuse of removed visits (oracle tour order; counting only).
usage: python3 rifc.py ID [ID ...]   -> one JSON line per block
"""
from __future__ import annotations

import json
import math
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/offset-rule-visits")
import blocks as B  # noqa: E402
import openc  # noqa: E402

NANCH = 96
M1, M2, P1, P2 = 2147483629, 2147483587, 1000003, 999983


def runs_true(x):
    d = np.diff(np.concatenate(([0], x.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    return s, e - s


def expand(st, ln):
    if len(st) == 0:
        return np.zeros(0, np.int64)
    return np.repeat(st, ln) + (np.arange(ln.sum()) - np.repeat(np.cumsum(ln) - ln, ln))


def anchors(dp, m):
    return np.array([(dp + i * m // NANCH) % m for i in range(NANCH)], np.int64)


def word_hash_tables(code_word, ncodes):
    """per code: poly hash of its bytes and base^len (two moduli), for composite CONTENT equality"""
    h1 = np.zeros(ncodes, np.int64); h2 = np.zeros(ncodes, np.int64)
    p1 = np.ones(ncodes, np.int64); p2 = np.ones(ncodes, np.int64)
    for c, wd in code_word.items():
        a1 = a2 = 0
        for byte in wd:
            a1 = (a1 * 257 + byte + 1) % M1
            a2 = (a2 * 263 + byte + 1) % M2
        h1[c], h2[c] = a1, a2
        p1[c], p2[c] = pow(257, len(wd), M1), pow(263, len(wd), M2)
    return h1, h2, p1, p2


def rif(lk, variant, wmin, prot, wh):
    m, succ, code, ell = lk["m"], lk["succ"], lk["code"], lk["ell"]
    cid = code if variant == "code" else lk["cont"]
    eqv = cid[1:] == cid[:-1]
    tw = eqv & (succ[1:] == succ[:-1] + 1)
    f2 = tw & (succ[:-1] < m - 1) & eqv[np.minimum(succ[:-1], m - 2)]
    us, ul = runs_true(f2)
    uw = ul + 1
    sel = uw >= wmin
    F = np.zeros(m, bool)
    F[expand(us[sel], uw[sel])] = True
    Y = np.zeros(m, bool)
    Y[succ[F]] = True
    Y[prot] = False
    heads = np.flatnonzero(~Y & Y[succ])
    nh = len(heads)
    # twin runs of width >= wmin (C2 accesses) and all twin runs
    ts, tl = runs_true(tw)
    runs_sel = int((tl + 1 >= wmin).sum())
    # ---- chains: part code sequence hash, depth, composite length, chain end ---------------------------
    h1c, h2c, p1c, p2c = wh
    H1 = code[heads] % M1; H2 = code[heads] % M2          # part-sequence hash (codes)
    C1 = h1c[code[heads]].copy(); C2 = h2c[code[heads]].copy()   # composite content hash (bytes)
    clen = ell[heads].copy()
    depth = np.zeros(nh, np.int64)
    nstar = np.full(nh, -1, np.int64)
    nlong_parts = (ell[heads] > 16).astype(np.int64)
    y = succ[heads].copy()
    act = np.arange(nh)
    walked = 0
    while len(act):
        yy = y[act]
        cy = code[yy]
        H1[act] = (H1[act] * P1 + cy) % M1
        H2[act] = (H2[act] * P2 + cy) % M2
        C1[act] = (C1[act] * p1c[cy] + h1c[cy]) % M1
        C2[act] = (C2[act] * p2c[cy] + h2c[cy]) % M2
        clen[act] += ell[yy]
        nlong_parts[act] += ell[yy] > 16
        depth[act] += 1
        walked += len(act)
        nx = succ[yy]
        go = Y[nx]
        nstar[act[~go]] = nx[~go]
        y[act] = nx
        act = act[go]
        if walked > m:
            raise RuntimeError("chain longer than m")
    # ---- groups: maximal D-runs of heads with equal part sequences (decoder) / equal content ------------
    adj = heads[1:] == heads[:-1] + 1
    same_seq = adj & (depth[1:] == depth[:-1]) & (H1[1:] == H1[:-1]) & (H2[1:] == H2[:-1])
    same_cont = adj & (clen[1:] == clen[:-1]) & (C1[1:] == C1[:-1]) & (C2[1:] == C2[:-1])
    first = np.ones(nh, bool)
    first[1:] = ~same_seq
    gidx = np.cumsum(first) - 1                        # group of each head (decoder grouping)
    ng = int(first.sum())
    glen = clen[first]
    gparts = depth[first] + 1
    glongparts = nlong_parts[first]
    ng_cont = int(nh - same_cont.sum())
    # ---- interval-walk events (depth >= 1), inventor's definition -----------------------------------------
    pred = np.empty(m, np.int64)
    pred[succ] = np.arange(m)
    dep = np.full(m, -1, np.int64)
    iid = np.full(m, -1, np.int64)
    dep[heads] = 0
    hstart = np.ones(nh, bool)
    hstart[1:] = ~adj
    iid[heads] = np.cumsum(hstart) - 1
    nid = int(hstart.sum())
    fr = heads
    events = 0
    k = 0
    ev_w = []
    while True:
        k += 1
        nx = succ[fr]
        nx = np.sort(nx[Y[nx]])
        if not len(nx):
            break
        dep[nx] = k
        g = np.zeros(len(nx), bool)
        ok = nx >= 1
        yy = nx[ok]
        q = yy - 1
        g[ok] = (dep[q] == k) & Y[q] & (pred[q] == pred[yy] - 1) & (iid[pred[q]] == iid[pred[yy]])
        st = ~g
        ids = np.cumsum(st) - 1 + nid
        nid += int(st.sum())
        iid[nx] = ids
        events += int(st.sum())
        s_idx = np.flatnonzero(st)
        ev_w.append(np.diff(np.append(s_idx, len(nx))))
        fr = nx
    ev_w = np.concatenate(ev_w) if ev_w else np.zeros(0, np.int64)
    # ---- contracted next* for every kept row --------------------------------------------------------------
    keep = ~Y
    nxt_star = succ.copy()
    nxt_star[heads] = nstar
    assert (keep[nxt_star[keep]]).all()
    mstar = int(keep.sum())
    return dict(F=F, Y=Y, heads=heads, gidx=gidx, first=first, nstar=nstar, depth=depth, clen=clen,
                nxt_star=nxt_star, keep=keep, mstar=mstar,
                stats=dict(removed=int(Y.sum()), removed_per_m=round(float(Y.sum()) / m, 4), heads=nh,
                           walked=int(walked), walked_eq_Y=bool(walked == int(Y.sum())), twins=int(tw.sum()),
                           f2=int(f2.sum()), units_sel=int(sel.sum()), runs_sel=runs_sel, events=events,
                           event_w_mean=round(float(ev_w.mean()), 3) if len(ev_w) else 0.0, max_depth=int(k - 1),
                           groups=ng, groups_cont=ng_cont, groups_long=int((glen > 16).sum()),
                           group_parts=int(gparts.sum()), group_parts_long=int(glongparts.sum()),
                           group_parts_inl=int(gparts.sum() - glongparts.sum()),
                           long_bytes=int(glen[glen > 16].sum()), inline_groups=int((glen <= 16).sum()),
                           dict_bytes=int(glen[glen > 16].sum() + 16 * (glen <= 16).sum())))


def replay(lk, rr, T):
    """contracted tour from the mark spelled from group composite words (built from code_word, first head
    of each group); compare with T."""
    m, code, succ = lk["m"], lk["code"], lk["succ"]
    cw = lk["code_word"]
    heads, gidx, first, depth = rr["heads"], rr["gidx"], rr["first"], rr["depth"]
    gword = {}
    for j in np.flatnonzero(first).tolist():
        h = int(heads[j])
        parts = [cw[int(code[h])]]
        y = int(succ[h])
        for _ in range(int(depth[j])):
            parts.append(cw[int(code[y])])
            y = int(succ[y])
        gword[int(gidx[j])] = b"".join(parts)
    head_pos = np.full(m, -1, np.int64)
    head_pos[heads] = np.arange(len(heads))
    nxt = rr["nxt_star"]
    dp = lk["dp"]
    out = bytearray()
    x = dp
    vis = 0
    while True:
        j = head_pos[x]
        out += gword[int(gidx[j])] if j >= 0 else cw[int(code[x])]
        vis += 1
        x = int(nxt[x])
        if x == dp or vis > m:
            break
    return dict(replay_exact=bool(len(out) == len(T) and bytes(out) == T.tobytes()), visits=vis,
                visits_eq_mstar=bool(vis == rr["mstar"]))


def lanes(lk, rr, at):
    """Open's anchored lane accounting on the contracted links (taken, followers, trace_cycle)."""
    m = lk["m"]
    nxt = rr["nxt_star"]
    is_anchor = np.full(m, -1, np.int64)
    is_anchor[at] = np.arange(NANCH)
    follower = [NANCH] * NANCH
    taken = 0
    for i in range(NANCH):
        x = int(at[i])
        ln = 0
        while True:
            ln += 1
            x = int(nxt[x])
            if is_anchor[x] >= 0:
                break
            if ln > m:
                return dict(accept=False, why="no sentinel")
        taken += ln
        follower[i] = int(is_anchor[x])
    part, seen, ok = 0, set(), True
    for _ in range(NANCH):
        if part in seen:
            ok = False
            break
        seen.add(part)
        part = follower[part]
    ok = ok and part == 0
    return dict(taken=taken, taken_eq_mstar=bool(taken == rr["mstar"]), one_cycle=ok,
                accept=bool(ok and taken == rr["mstar"]))


def rigid_cover(lk):
    """Lemma L2: rows x whose successor band is entered from a single band and is a rigid translation
    (succ consecutive over the whole band): upper bound on chase-time per-code-rigid skips."""
    m, succ, bandof = lk["m"], lk["succ"], lk["bandof"]
    nb = int(bandof.max()) + 1
    rigid = np.ones(nb, bool)
    brk = np.flatnonzero((np.diff(succ) != 1) & (bandof[1:] == bandof[:-1]))
    rigid[bandof[brk]] = False
    tb = bandof[succ]                                  # band of the successor of each row
    lo = np.full(nb, np.iinfo(np.int64).max); hi = np.full(nb, -1)
    np.minimum.at(lo, bandof, tb); np.maximum.at(hi, bandof, tb)
    single = lo == hi                                  # all rows of the band map into one band
    ok = single[bandof] & rigid[tb]
    return round(float(ok.mean()), 4)


def reuse_near(lk, rr_list, b):
    """share of visits (Open's tour order) whose link line (16 links) was touched in the previous 4096 visits"""
    R = lk["rows_d"]
    mask = np.zeros(b.n, bool)
    mask[R] = True
    trows, tt, tl = b.tour(mask)
    D = np.full(b.n, -1, np.int64); D[R] = np.arange(lk["m"])
    trk = D[trows]
    lines = trk // 16
    n = len(lines)
    o = np.lexsort((np.arange(n), lines))
    ls = lines[o]
    gap = np.full(n, 1 << 40, np.int64)
    same = ls[1:] == ls[:-1]
    gg = np.diff(o)
    gs = np.full(n, 1 << 40, np.int64)
    gs[1:][same] = gg[same]
    gap[o] = gs
    near = gap <= 4096
    jof = np.empty(lk["m"], np.int64); jof[trk] = np.arange(n)
    res = dict(near_all=round(float(near.mean()), 4))
    for name, rr in rr_list:
        res[name] = round(float(near[jof[np.flatnonzero(rr["Y"])]].mean()), 4) if rr["Y"].any() else None
    return res


def analyse(i):
    t0 = time.time()
    b = B.load(i)
    lk = openc.links(b.L, b.p)
    m = lk["m"]
    at = anchors(lk["dp"], m)
    wh = word_hash_tables(lk["code_word"], lk["n_codes"])
    bits = math.ceil(math.log2(m))
    rec = dict(id=i, n=b.n, m=m, bands=lk["bands"], open_codes=lk["n_codes"], bits=bits,
               code_limit=2 ** (31 - bits), long_visits=int((lk["ell"] > 16).sum()),
               lit_visits=int((lk["ell"] == 1).sum()), rigid_cover=rigid_cover(lk))
    fam = {}
    keep_rr = []
    for variant in ("code", "cont"):
        for wmin in (4, 6, 8):
            for protname, prot in (("anch", at), ("mark", np.array([lk["dp"]]))):
                if protname == "mark" and not (variant == "cont" and wmin == 6):
                    continue
                rr = rif(lk, variant, wmin, prot, wh)
                st = rr["stats"]
                kept_long = int((rr["clen"] > 16).sum() + ((lk["ell"] > 16) & rr["keep"]).sum()
                                - ((lk["ell"][rr["heads"]] > 16)).sum())
                st["long_after"] = kept_long
                st["d_long"] = kept_long - rec["long_visits"]
                st["mstar"] = rr["mstar"]
                st["code_space"] = round((lk["n_codes"] + st["groups"]) / rec["code_limit"], 3)
                name = f"{variant}{wmin}" + ("" if protname == "anch" else "_markonly")
                if variant == "code":
                    st.update(replay(lk, rr, b.T))
                    st.update(lanes(lk, rr, at))
                    keep_rr.append((name, rr))
                elif wmin == 6:
                    keep_rr.append((name, rr))
                fam[name] = st
    rec.update(reuse_near(lk, keep_rr, b))
    rec["fam"] = fam
    rec["secs"] = round(time.time() - t0, 1)
    return rec


if __name__ == "__main__":
    for i in map(int, sys.argv[1:]):
        print(json.dumps(analyse(i)), flush=True)
