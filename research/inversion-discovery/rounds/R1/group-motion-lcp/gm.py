"""group-motion-lcp: laws G1-G7 checks and LCP-group anatomy on captured blocks (ANALYSIS ORACLES sa/lcp/T/isa).

Usage:  python3 gm.py [--nolaws] OUT.jsonl ID [ID ...]      (one JSON line per block)
        python3 gm.py --laws ID                     (law checks only)

Definitions (see ../group-motion-lcp.md):
  heads: rows h with h == 0 or L[h-1] != L[h]; Phi cuts = sa[heads].
  brk(x), x in [0, n-1): first j >= 1 with psi^j(x+1) a head = next Phi cut after sa[x+1] minus sa[x+1].
  Group of an LZ77 copy phrase (t, l): G = [a, b), the maximal row interval containing isa[t] with
  lcp[y] >= l for a < y < b (rotation lcp: psi motion is cyclic).
  PS(G)      = l + sum_{x in [a, b-1)} max(0, l - brk(x))          (piece-levels, one move per piece per level)
  PS_band(G) = sum_{x in G} #{i in [s(x), l): retained(psi^i(x))}   s(a) = 0, s(x) = brk(x-1) (capped at l)
               (moves needed if pieces travel through Open's bands: a piece pays only at retained levels)
  vis(x)     = #{i in [0, l): retained(psi^i(x))}                    (Open visits inside member x's occurrence)
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402


def heads_mask(L):
    h = np.ones(len(L), bool)
    h[1:] = L[1:] != L[:-1]
    return h


def brk_pairs(b, isa):
    n = b.n
    hm = heads_mask(b.L)
    cuts = np.sort(b.sa[hm].astype(np.int64))
    tt = b.sa[1:].astype(np.int64)  # time of the upper row x+1
    idx = np.searchsorted(cuts, tt, side="right")
    nc = np.where(idx < len(cuts), cuts[np.minimum(idx, len(cuts) - 1)], cuts[0] + n)
    return nc - tt, hm, cuts


def group_bounds(lv, x, l, n):
    """vectorised: a = largest y <= x with lcp[y] < l; b = smallest y > x with lcp[y] < l (or n)."""
    # right
    pos = x + 1
    for j in reversed(range(len(lv))):
        s = 1 << j
        ok = pos + s <= n
        idx = np.flatnonzero(ok)
        m = lv[j][pos[idx]] >= l[idx]
        pos[idx[m]] += s
    bnd = pos
    pos = x.copy()
    for j in reversed(range(len(lv))):
        s = 1 << j
        ok = pos - s + 1 >= 0
        idx = np.flatnonzero(ok)
        m = lv[j][pos[idx] - s + 1] >= l[idx]
        pos[idx[m]] -= s
    return pos, bnd


def law_checks(b, isa, brk, hm, rng, npairs=4000, ngroups=200):
    n = b.n
    sa = b.sa.astype(np.int64)
    lcp = b.lcp.astype(np.int64)
    res = {}
    # G4: pair persistence equals the brk formula, and brk <= lcp+1
    cand = np.flatnonzero(lcp[1:] >= 1)  # pairs (x, x+1) with lcp[x+1] >= 1
    xs = rng.choice(cand, size=min(npairs, len(cand)), replace=False)
    bad = 0
    bad_bound = 0
    for x in xs.tolist():
        lam = int(lcp[x + 1])
        J = min(lam + 1, 4096)
        t0, t1 = sa[x], sa[x + 1]
        j = np.arange(1, J + 1)
        r0 = isa[(t0 + j) % n]
        r1 = isa[(t1 + j) % n]
        adj = r1 == r0 + 1
        nadj = np.flatnonzero(~adj)
        first_break = int(j[nadj[0]]) if len(nadj) else None
        bk = int(brk[x])
        if bk > lam + 1:
            bad_bound += 1
        # law: adjacency holds for j < brk and fails at j = brk (when brk <= J)
        if bk <= J:
            if first_break != bk:
                bad += 1
        else:
            if first_break is not None:
                bad += 1
    res["G4_pairs"] = int(len(xs))
    res["G4_bad"] = bad
    res["G4_bound_bad"] = bad_bound
    # G6: explicit pieces of psi^i(G) for random groups (intervals of rows with lcp >= l inside)
    lv = ct.sparse_table(lcp.astype(np.int32))
    bad6 = 0
    tried = 0
    for _ in range(ngroups * 5):
        if tried >= ngroups:
            break
        x = int(rng.integers(1, n - 1))
        l = int(min(lcp[x], 300))
        if l < 2:
            continue
        a, bb = group_bounds(lv, np.array([x]), np.array([l]), n)
        a, bb = int(a[0]), int(bb[0])
        if bb - a > 400:
            continue
        tried += 1
        rows = np.arange(a, bb)
        t = sa[rows]
        ps_explicit = 0
        for i in range(l):
            img = isa[(t + i) % n]
            assert np.all(np.diff(img) > 0)  # G3 order preservation
            pieces = 1 + int(np.count_nonzero(np.diff(img) != 1))
            ps_explicit += pieces
        ps_formula = l + int(np.maximum(0, l - brk[a:bb - 1]).sum())
        if ps_explicit != ps_formula:
            bad6 += 1
    res["G6_groups"] = tried
    res["G6_bad"] = bad6
    # G1: an F-interval in one bucket maps to an interval iff psi(a), psi(b-1) in the same maximal run
    psi = b.psi()
    st, ln, _ = b.runs()
    runid = np.repeat(np.arange(len(st)), ln)
    F = b.F()
    bad1 = 0
    for _ in range(2000):
        a = int(rng.integers(0, n - 1))
        w = int(rng.integers(1, 64))
        bb = min(n, a + w)
        if F[a] != F[bb - 1]:
            continue
        img = psi[a:bb]
        contiguous = bool(np.all(np.diff(img) == 1))
        same_run = runid[img[0]] == runid[img[-1]]
        if contiguous != same_run:
            bad1 += 1
    res["G1_bad"] = bad1
    # G7: contiguous pieces at level >= 1 lie in one maximal run (retained uniformly)
    return res


def analyse(i, L0s=(16, 64, 256), with_laws=True):
    t_start = time.time()
    b = B.load(i)
    n = b.n
    isa = b.isa()
    sa = b.sa.astype(np.int64)
    lcp = b.lcp.astype(np.int64)
    brk, hm, cuts = brk_pairs(b, isa)
    ret = b.open_retained()
    ret_time = ret[isa].astype(np.int64)  # retained flag by time
    Rc = np.concatenate(([0], np.cumsum(np.concatenate((ret_time, ret_time)))))
    out = {"id": i, "n": n, "r": int(hm.sum()), "m": int(ret.sum())}
    if with_laws:
        out["laws"] = law_checks(b, isa, brk, hm, np.random.default_rng(i))
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    copy = LPF[st] > 0
    out["z"] = int(len(st))
    lv = ct.sparse_table(lcp.astype(np.int32))
    for L0 in L0s:
        sel = np.flatnonzero(copy & (ln >= L0))
        t = st[sel]
        l = ln[sel].astype(np.int64)
        x = isa[t]
        a, bb = group_bounds(lv, x.copy(), l, n)
        k = bb - a
        # dedupe groups by (a, l)
        key = a * (n + 1) + l
        uk, first, inv, served = np.unique(key, return_index=True, return_inverse=True, return_counts=True)
        ga, gl, gk = a[first], l[first], k[first]
        G = len(uk)
        # PS(G): concatenated member pairs
        tot_pairs = int((gk - 1).sum())
        tot_members = int(gk.sum())
        rec = {"L0": L0, "phrases": int(len(sel)), "bytes": int(l.sum()), "groups": G,
               "members_total": tot_members}
        if tot_members > 60_000_000:
            rec["skipped_large"] = True
            out[f"L{L0}"] = rec
            continue
        gid_m = np.repeat(np.arange(G), gk)
        off_m = np.arange(tot_members) - np.repeat(np.cumsum(gk) - gk, gk)
        xm = ga[gid_m] + off_m  # member rows
        lm = gl[gid_m]
        # s(x): 0 for the first member, else min(brk(x-1), l)
        sm = np.where(off_m == 0, 0, np.minimum(brk[np.maximum(xm - 1, 0)], lm))
        ps = np.bincount(gid_m, weights=(lm - sm)).astype(np.int64)  # = l + sum (l - brk)^+
        t0 = sa[xm]
        vis_m = Rc[t0 + lm] - Rc[t0]
        band_m = Rc[t0 + lm] - Rc[t0 + sm]
        ps_band = np.bincount(gid_m, weights=band_m).astype(np.int64)
        vis_g = np.bincount(gid_m, weights=vis_m).astype(np.int64)
        # rigid life of a group = min over internal pairs of brk (capped at l); k = 1 cannot occur for copies
        brk_m = np.where(off_m == 0, np.iinfo(np.int64).max, brk[np.maximum(xm - 1, 0)])
        rig = np.full(G, np.iinfo(np.int64).max, np.int64)
        np.minimum.at(rig, gid_m, brk_m)
        rig = np.minimum(rig, gl)
        # pieces at the last shared level l-1 and at the resume level l
        last_pieces = np.bincount(gid_m, weights=(sm <= gl[gid_m] - 1) & (off_m > 0)).astype(np.int64) + 1
        # served phrases: visits inside target occurrence; twin life of target (best adjacent pair in G)
        vis_t = Rc[t + l] - Rc[t]
        up = np.where(x + 1 < bb, brk[np.minimum(x, n - 2)], 0)
        dn = np.where(x - 1 >= a, brk[np.maximum(x - 1, 0)], 0)
        twin = np.minimum(np.maximum(up, dn), l)
        vis_twin = Rc[t + twin] - Rc[t]
        rec.update({
            "k_mean_groups": float(gk.mean()), "k_median_groups": float(np.median(gk)),
            "k_p90_groups": float(np.percentile(gk, 90)), "k_max": int(gk.max()),
            "k_mean_phrases": float(k.mean()), "k_median_phrases": float(np.median(k)),
            "served_mean": float(served.mean()), "served_max": int(served.max()),
            "groups_served1": int((served == 1).sum()),
            "sum_l_groups": int(gl.sum()), "sum_kl_groups": int((gk * gl).sum()),
            "PS": int(ps.sum()), "PS_band": int(ps_band.sum()), "vis_members": int(vis_g.sum()),
            "rigid_sum": int(rig.sum()), "rigid_frac_mean": float((rig / gl).mean()),
            "rigid_frac_bytes": float(rig.sum() / gl.sum()),
            "last_pieces_mean": float(last_pieces.mean()), "last_pieces_over_k": float(last_pieces.sum() / gk.sum()),
            "vis_served": int(vis_t.sum()), "twin_bytes": int(twin.sum()), "vis_twin": int(vis_twin.sum()),
            "dist1_phrases": int((DIST[t] == 1).sum()),
            "start_retained": int(ret[x].sum()),
        })
        # served-only pruning: track only pieces that contain LZ77 targets of this group
        lvb = ct.sparse_table(brk.astype(np.int64))
        o = np.lexsort((x, inv))            # phrases sorted by (group, row)
        gs, xs_, ts, ls_ = inv[o], x[o], t[o], l[o]
        firstp = np.ones(len(o), bool)
        firstp[1:] = gs[1:] != gs[:-1]
        sp = np.zeros(len(o), np.int64)
        nf = np.flatnonzero(~firstp)
        if len(nf):
            lo = xs_[nf - 1]
            hi = xs_[nf] - 1
            sp[nf] = np.minimum(ct.rmq(lvb, lo, hi), ls_[nf])
        rec["PS_served"] = int((ls_ - sp).sum())
        rec["PS_band_served"] = int((Rc[ts + ls_] - Rc[ts + sp]).sum())
        # leaders (first served member in row order) vs non-leaders: exact V2 ceiling inputs
        vt = Rc[ts + ls_] - Rc[ts]
        rec["vis_leaders"] = int(vt[firstp].sum())
        rec["vis_nonleaders"] = int(vt[~firstp].sum())
        rec["post_nonleaders"] = int((Rc[ts + ls_] - Rc[ts + sp])[~firstp].sum())
        rec["n_nonleaders"] = int((~firstp).sum())
        rec["bytes_nonleaders"] = int(ls_[~firstp].sum())
        # source-rigid prefix: rows of target and its nearest-in-rank earlier maximal source stay rigid for
        # min(brk over the pairs between them) levels (G4/G6); visits of the target inside that prefix
        srow = isa[SRC[t]]
        lo2 = np.minimum(srow, x)
        hi2 = np.maximum(srow, x) - 1
        rs = np.minimum(ct.rmq(lvb, lo2, hi2), l)
        rec["src_rigid_bytes"] = int(rs.sum())
        rec["vis_src_rigid"] = int((Rc[t + rs] - Rc[t]).sum())
        rec["src_in_group"] = int(((srow >= a) & (srow < bb)).sum())
        del lvb
        # PS split: rigid part l (one piece) vs post-break part
        rec["PS_postbreak"] = int(ps.sum() - gl.sum())
        # histogram of k over groups
        edges = [2, 3, 4, 5, 9, 17, 65, 257, 1025, 1 << 40]
        h = np.histogram(gk, bins=edges)[0]
        rec["k_hist_groups"] = dict(zip(["2", "3", "4", "5-8", "9-16", "17-64", "65-256", "257-1024", ">1024"],
                                        map(int, h)))
        # rigid fraction histogram (by group)
        fr = rig / gl
        h2 = np.histogram(fr, bins=[0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0 + 1e-9])[0]
        rec["rigid_frac_hist"] = list(map(int, h2))
        out[f"L{L0}"] = rec
    out["secs"] = round(time.time() - t_start, 1)
    return out


if __name__ == "__main__":
    if sys.argv[1] == "--laws":
        for i in map(int, sys.argv[2:]):
            b = B.load(i)
            isa = b.isa()
            brk, hm, cuts = brk_pairs(b, isa)
            print(i, law_checks(b, isa, brk, hm, np.random.default_rng(i)), flush=True)
        sys.exit(0)
    nolaws = sys.argv[1] == "--nolaws"
    args = sys.argv[2:] if nolaws else sys.argv[1:]
    dst = args[0]
    with open(dst, "a") as f:
        for i in map(int, args[1:]):
            o = analyse(i, with_laws=not nolaws)
            f.write(json.dumps(o) + "\n")
            f.flush()
            print(json.dumps(o)[:400], flush=True)
