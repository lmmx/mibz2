#!/usr/bin/env python3
"""R8 intra-block-chains: decode-order models, tau-restricted greedy LZ77 and the B2 select census.

Configs per block:
  seq        : one chain from p (tau = t). Reproduces LZ77 z (census-text) and the R5 N1 B2 stream.
  M1C8, M1C16: C equal text segments, byte-lockstep (tau = loc*C + seg). IDEALISED: anchors at known text
               offsets (needs isa samples nobody has; used only to isolate the source-restriction penalty).
  M2C8K64, M2C16K128: anchors = p + K-1 width-1 runs at row quantiles (known rows, unknown offsets; each anchor
               row is always computed by a select, B2, so a per-slot flag bit detects arrival); K segments taken
               in anchor-row order by C byte-paced lanes (list schedule); tau = (start + loc)*K + seg.
Restricted LZ (i): source s allowed iff tau[s] < tau[t] (decoded before; byte pacing keeps the lag along the copy);
  phrase capped at the segment end (forced cut) and at n - max(s, t). Greedy is optimal per segment (suffix-closed).
  (ii) (M1 only): additionally s < t, i.e. a sequential text-order consumer (K of the OPL).
B2 census: first visits in tau order (segment starts free); select = psi(x_{q-1}); source pre-row = nearest row
  decoded before on each side (nesting: minimal piece distance for that side); window steps from the source's line.
ANALYSIS ORACLES: sa, lcp, isa for counting only.
usage: python3 chains.py [--ii] ID... >> chains.jsonl     (<= 8 ids; ~30-60 s per block)
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R8/intra-block-chains")
import ibc  # noqa: E402

# OPL K_class copy prices by length (map/prices.md s4; OPL K_class): le16 0.52; le32 0.72 + miss 3.65;
# le64 1.02 + 3.65; > 64 long visit 9.4305 + 0.017/B beyond 99.8 B
def copy_ns(ln, is_copy):
    ln = ln.astype(np.float64)
    c = np.where(ln <= 16, 0.52, np.where(ln <= 32, 0.72 + 3.65, np.where(ln <= 64, 1.02 + 3.65,
                 9.4305 + 0.017 * np.maximum(0, ln - 99.8))))
    lit = 0.52  # literal: one le16 store
    return float(np.where(is_copy, c, lit).sum())


def census(b, T_, tau, seg, a, psv, nsv, run_rows, sizes=(256, 192, 128)):
    n = b.n
    isa = b.isa()
    order = np.argsort(tau, kind="stable")
    Rt = run_rows[isa]                      # run (L-order) of x_t
    _, fi = np.unique(Rt[order], return_index=True)
    fv = order[fi]                          # first-visit positions in tau order (one per run)
    starts = set(a.tolist())
    free_anchor = np.array([q in starts for q in fv.tolist()])
    q = fv[~free_anchor]
    q = q[np.argsort(tau[q], kind="stable")]  # stream in decode order
    y = isa[q - 1]
    sF = T_["sF"]; line_of = T_["line_of"]; par = T_["par"]; ford = T_["ford"]
    pb = ibc.piece_of_rows(sF, y)
    assert (ford[par[pb]] == Rt[q]).all()   # target piece is the F-image of x_q's run
    lb = line_of[pb]
    res = dict(events=int(len(q)), anchors_first=int(free_anchor.sum()), r=int(len(np.unique(run_rows))))
    sides = []
    dps = []
    for nb in (psv, nsv):
        ys = nb[y]
        ok = ys >= 0
        ps = np.where(ok, ibc.piece_of_rows(sF, np.maximum(ys, 0)), -1)
        assert (ps[ok] != pb[ok]).all()     # B2: source pre-row never in the target's (unvisited) piece
        dl = np.where(ok, lb - line_of[np.maximum(ps, 0)], 1 << 40)
        sides.append(dl)
        dps.append(np.where(ok, np.abs(pb - ps), 1 << 40))
    d_lo, d_hi = sides
    none = (np.abs(d_lo) >= (1 << 39)) & (np.abs(d_hi) >= (1 << 39))   # no decoded row yet (chain's first step)
    res["no_source"] = int(none.sum())
    d_lo = np.where(none, 0, d_lo)
    adl = np.minimum(np.abs(d_lo), np.abs(d_hi))
    use_lo = np.abs(d_lo) <= np.abs(d_hi)
    dmin = np.where(use_lo, d_lo, d_hi)
    # interpolation predictor from the source line's bounds (held in the strand state):
    # outside [Fbase, Fend) of line la, predict la +- ceil(distance / line width), then step +-1
    lstart = T_["lstart"]
    Fb = sF[lstart]; Fe = np.append(Fb[1:], n); nl = len(lstart)
    la = lb - dmin
    W = Fe[la] - Fb[la]
    fwd = y >= Fe[la]; bwd = y < Fb[la]
    kf = -(-(y - Fe[la] + 1) // W); kb = -(-(Fb[la] - y) // W)
    lp = np.where(fwd, la + kf, np.where(bwd, la - kb, la))
    lp = np.clip(lp, 0, nl - 1)
    err = np.abs(lb - lp)
    g = np.where(err <= 3, err, 2 * np.ceil(np.log2(np.maximum(err, 1))))
    loads_i = np.where(fwd | bwd, 1 + g, 1)
    res["loads_interp_mean"] = float(loads_i.mean())
    # tier 2: predicted jump |lp - la| >= 4 -> row directory dirL[y >> 9] (2 B per 512 rows, ~3.5 KiB, L1) giving
    # the line holding row k*512 and the next; interpolate inside; the directory read is priced as one more
    # lane-step (a per-lane load, not free)
    G = 512
    nb_ = (n + G - 1) // G
    dirL = np.searchsorted(Fb, np.arange(nb_ + 1) * G, side="right") - 1
    dirL = np.clip(dirL, 0, nl - 1)
    kq = y // G
    l0 = dirL[kq]; l1 = dirL[np.minimum(kq + 1, nb_)]
    lp2 = l0 + ((y - kq * G) * (l1 - l0 + 1)) // G
    lp2 = np.clip(lp2, l0, l1)
    err2 = np.abs(lb - lp2)
    g2 = np.where(err2 <= 3, err2, 2 * np.ceil(np.log2(np.maximum(err2, 1))))
    far = np.abs(lp - la) >= 4
    loads_t = np.where(far, 2 + g2, loads_i)
    res["far_share"] = float(far.mean())
    res["loads_tier2_mean"] = float(loads_t.mean())
    res["tier2_err_hist"] = np.bincount(np.minimum(np.where(far, err2, 0), 9), minlength=10).tolist()
    res["dir_KiB"] = 2 * (nb_ + 1) / 1024
    res["interp_err_hist"] = np.bincount(np.minimum(np.where(fwd | bwd, err, 0), 9), minlength=10).tolist()
    res["interp_gt1"] = float(((fwd | bwd) & (err >= 1)).mean())
    # the same interpolation predictor from EACH side's nearest decoded row (a parse's copy fixes the side; its
    # source row is at least as far as that side's nearest, so 'min' is a floor and 'side-blind' a central guess)
    per_side = []
    for dl in (d_lo, d_hi):
        okd = np.abs(dl) < (1 << 39)
        las = np.where(okd, lb - np.where(okd, dl, 0), lb)
        Ws = Fe[las] - Fb[las]
        fw = okd & (y >= Fe[las]); bw = okd & (y < Fb[las])
        lps = np.where(fw, las + (-(-(y - Fe[las] + 1) // Ws)), np.where(bw, las - (-(-(Fb[las] - y) // Ws)), las))
        lps = np.clip(lps, 0, nl - 1)
        es = np.abs(lb - lps)
        gs = np.where(es <= 3, es, 2 * np.ceil(np.log2(np.maximum(es, 1))))
        per_side.append((np.where(fw | bw, 1 + gs, 1).astype(float), okd))
    (a0, o0), (a1, o1) = per_side
    both = o0 & o1
    res["loads_interp_minside"] = float(np.where(both, np.minimum(a0, a1), np.where(o0, a0, a1)).mean())
    res["loads_interp_maxside"] = float(np.where(both, np.maximum(a0, a1), np.where(o0, a0, a1)).mean())
    res["loads_interp_blind"] = float(np.where(both, 0.5 * (a0 + a1), np.where(o0, a0, a1)).mean())
    adx = np.maximum(np.where(np.abs(d_lo) < (1 << 39), np.abs(d_lo), -1),
                     np.where(np.abs(d_hi) < (1 << 39), np.abs(d_hi), -1))
    adx = np.where(adx < 0, adl, adx)       # worse existing side
    dp = np.where(use_lo, dps[0], dps[1])
    res["dpiece_min_hist"] = np.bincount(np.minimum(dp, 9), minlength=10).tolist()
    for nm, ad in (("min", adl), ("max", adx)):
        h = np.bincount(np.minimum(ad, 9), minlength=10)
        res[f"dline_{nm}_hist"] = h.tolist()
        loads = np.where(ad == 0, 1, np.where(ad <= 3, ad, 1 + 2 * np.ceil(np.log2(np.maximum(ad, 1)))))
        res[f"loads_{nm}_mean"] = float(loads.mean())
        res[f"gt1_{nm}"] = float((ad >= 2).mean())       # needs > 1 line even with line bounds in the state
        res[f"gt1naive_{nm}"] = float((ad >= 1).mean())  # needs > 1 line if the source line must be re-read
    # LRU on the min-side search streams (table lines -> 64 B cache lines)
    stream = []
    for x0, x1 in zip(la.tolist(), lb.tolist()):
        for t_ in ibc.gallop_lines(x0, x1):
            stream.append((t_ * 16) // 64)
    res["stream_len"] = len(stream)
    for kb in sizes:
        res[f"miss_{kb}k"] = ibc.lru_misses(stream, kb * 1024) / len(q)
    st2 = []
    for x0, x1, o in zip(lp.tolist(), lb.tolist(), (fwd | bwd).tolist()):
        if not o:
            st2.append((x1 * 16) // 64)
            continue
        st2.append((x0 * 16) // 64)
        if x0 != x1:
            for t_ in ibc.gallop_lines(x0, x1):
                st2.append((t_ * 16) // 64)
    res["stream_interp_len"] = len(st2)
    for kb in sizes:
        res[f"miss_interp_{kb}k"] = ibc.lru_misses(st2, kb * 1024) / len(q)
    # reference: R5 N1 model (4 B/run F-order table, target entry only)
    fpos = np.empty(len(ford), np.int64)
    fpos[ford] = np.arange(len(ford))
    ref = ((fpos[Rt[q]] * 4) // 64).tolist()
    res["n1ref_miss_256k"] = ibc.lru_misses(ref, 256 * 1024) / len(q)
    # per-segment events (lane balance)
    ev_seg = np.bincount(seg[q], minlength=len(a))
    res["ev_seg_max_over_mean"] = float(ev_seg.max() / ev_seg.mean()) if len(a) > 1 else 1.0
    res["_ev_seg"] = ev_seg
    return res


def main(argv):
    do_ii = "--ii" in argv
    ids = [int(x) for x in argv if not x.startswith("--")][:8]
    for i in ids:
        t0 = time.time()
        b = ibc.B.load(i)
        n = b.n
        sa = b.sa
        T_ = ibc.build(b, "F4", check=True)
        st, ln, _ = b.runs()
        run_rows = np.repeat(np.arange(len(st)), ln)
        rmq = ibc.LcpRMQ(b.lcp)
        tpos = np.arange(n, dtype=np.int64)
        configs = [("seq", None)]
        for C in (8, 16):
            configs.append((f"M1C{C}", C))
        for C, K in ((16, 128), (8, 512), (16, 1024)):
            configs.append((f"M2C{C}K{K}", (C, K)))
        base_z = None
        for name, prm in configs:
            t1 = time.time()
            out = dict(block=i, config=name, n=n, r=len(st), table_KiB=16 * len(T_["lstart"]) / 1024,
                       B_per_run=16 * len(T_["lstart"]) / len(st))
            if name == "seq":
                a = np.array([0], np.int64)
                tau = tpos.copy(); seg = np.zeros(n, np.int64); lanes = 1
            elif name.startswith("M1"):
                C = prm
                a = ibc.seg_equal(n, C)
                tau, seg, loc = ibc.tau_lockstep(n, a)
                lanes = C
            else:
                C, K = prm
                a, seg_of_anchor, rows = ibc.seg_anchor_rows(b, K)
                proc = seg_of_anchor.tolist()  # text-segment indices in anchor-row order, root first
                tau, seg, loc, start, mk = ibc.tau_listsched(n, a, proc, C)
                lanes = C
                out["K"] = len(a)
                out["byte_eff"] = n / (C * mk)
            key = tau[sa].astype(np.int64)
            assert len(np.unique(key)) == n
            psv, nsv = ibc.nearest_smaller(key.astype(np.int32) if key.max() < 2**31 else key)
            ends = np.append(a[1:], n)
            segt = np.searchsorted(a, tpos, side="right") - 1
            cap = ends[segt] - tpos
            LPF, SRC = ibc.lpf_from_ns(sa, rmq, psv, nsv, cap, n)
            if name.startswith("M2"):
                # source must not run into a text segment that may not be decoded in time (conservative cap)
                okc = SRC >= 0
                sc = np.where(okc, ends[segt[np.maximum(SRC, 0)]] - SRC, n)
                LPF = np.where(okc, np.minimum(LPF, sc), LPF)
            ph, pl, ps = ibc.greedy_segments(LPF, SRC, a, n)
            isc = ps >= 0
            out["z_i"] = int(len(ph))
            out["copies_i"] = int(isc.sum())
            out["cross_src_i"] = float((isc & (segt[np.maximum(ps, 0)] != segt[ph])).sum() / max(1, isc.sum()))
            out["later_src_i"] = float((isc & (ps > ph)).sum() / max(1, isc.sum()))
            out["Kcopy_ms_i"] = copy_ns(pl, isc) / 1e6
            # consumer source distance (bytes written between source and target write) by OPL class
            Kseg = len(a)
            if name == "seq":
                dw = ph - ps
            else:
                dw = lanes * ((tau[ph] - tau[np.maximum(ps, 0)]) // Kseg)
            dw = dw[isc]
            out["src_cls_i"] = [float((dw <= 32768).mean()), float(((dw > 32768) & (dw <= 262144)).mean()),
                                float((dw > 262144).mean())]
            out["Ksrc_ms_i"] = float((np.where(dw <= 32768, 0.67, np.where(dw <= 262144, 1.33, 4.45))).sum() / 1e6)
            cls = np.digitize(pl, [17, 33, 65])
            out["len_cls_i"] = np.bincount(cls, minlength=4).tolist()
            if name == "seq":
                base_z = len(ph)
                # cross-check with census-text LPF + greedy
                LPF0, SRC0, _ = ibc.ct.lpf(sa, b.lcp)
                st0, _ = ibc.ct.greedy(LPF0)
                assert len(st0) == base_z, (len(st0), base_z)
            out["z_ratio_i"] = len(ph) / base_z
            if do_ii and name.startswith("M1"):
                C = prm
                LPF2 = np.zeros(n, np.int64); SRC2 = np.full(n, -1, np.int64)
                segr = segt[sa]
                BIG = int(key.max()) + 1
                rk = np.arange(n, dtype=np.int64)
                for j in range(C):
                    kj = np.where(segr <= j, key, BIG + rk)
                    p2, n2 = ibc.nearest_smaller(kj.astype(np.int64) if kj.max() >= 2**31 else kj.astype(np.int32))
                    Lj, Sj = ibc.lpf_from_ns(sa, rmq, p2, n2, cap, n, rank_mask=(segr == j))
                    m = segt == j
                    LPF2[m] = Lj[m]; SRC2[m] = Sj[m]
                ph2, pl2, ps2 = ibc.greedy_segments(LPF2, SRC2, a, n)
                isc2 = ps2 >= 0
                assert (ps2[isc2] < ph2[isc2]).all()
                out["z_ii"] = int(len(ph2))
                out["z_ratio_ii"] = len(ph2) / base_z
                out["Kcopy_ms_ii"] = copy_ns(pl2, isc2) / 1e6
                out["cross_src_ii"] = float((isc2 & (segt[np.maximum(ps2, 0)] != segt[ph2])).sum() / max(1, isc2.sum()))
                dw2 = (ph2 - ps2)[isc2]
                out["src_cls_ii"] = [float((dw2 <= 32768).mean()), float(((dw2 > 32768) & (dw2 <= 262144)).mean()),
                                     float((dw2 > 262144).mean())]
                out["Ksrc_ms_ii"] = float((np.where(dw2 <= 32768, 0.67, np.where(dw2 <= 262144, 1.33, 4.45))).sum() / 1e6)
            cen = census(b, T_, tau, seg, a, psv, nsv, run_rows)
            ev_seg = cen.pop("_ev_seg")
            out.update(cen)
            if name.startswith("M2"):
                # event-paced list schedule efficiency on the same processing order
                free = [0] * lanes
                for sidx in proc:
                    li = min(range(lanes), key=lambda zz: free[zz])
                    free[li] += int(ev_seg[sidx])
                out["event_eff"] = float(ev_seg.sum() / (lanes * max(free)))
                lens = np.diff(np.append(a, n))
                out["seg_len_max_over_mean"] = float(lens.max() / lens.mean())
            elif name.startswith("M1"):
                out["event_eff"] = float(ev_seg.mean() / ev_seg.max())
            out["sec"] = round(time.time() - t1, 1)
            print(json.dumps(out), flush=True)
        print(json.dumps(dict(block=i, total_sec=round(time.time() - t0, 1))), flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
