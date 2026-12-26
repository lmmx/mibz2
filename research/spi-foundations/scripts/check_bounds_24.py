#!/usr/bin/env python3
"""24-block TRAIN census (ord 0,5,...,115, matching W2 spi--check exactly) for:
  1. Exact 1->1 chain contraction stats & verification (T exact 24/24)
  2. Exact merge-excess pigeonhole bound: is_11/r >= 1 - 2*(mseg/r - 1) - r_x/r
  3. Hub concentration (in_deg, out_deg, run lengths of 1->1 vs hub runs)
  4. Exact b090 p_psi_X vs p_psi_Y difference explanation
  5. Exact information-theoretic bits comparison: H_bits(L_runs), H_bits(Psi_X), H_bits(Lambda)
  6. Exact repeated-word vs singleton-word summary across all 24 blocks
  7. Exact pricing of 1->1 chain-contracted SPI (both idealized floor and realistic)
     + exact check of whether ANY constructor escapes the 53.83 ms x1 checked budget.
"""
from __future__ import annotations

import json
import math
import os
import pathlib
import sys

import numpy as np

DATA = pathlib.Path(os.environ.get("UC_DATA", "/tmp/uc-work/data"))


def load_block(bid: int):
    assert bid < 117, f"Refusing HELD block {bid}"
    man_lines = (DATA / "x1" / "manifest.tsv").read_text().splitlines()
    head = man_lines[0].split("\t")
    meta = next(
        dict(zip(head, map(int, line.split("\t"))))
        for line in man_lines[1:]
        if int(line.split("\t")[0]) == bid
    )
    n = meta["n"]
    p = meta["primary"]
    L = np.fromfile(DATA / "x1" / f"b{bid:04d}.L", dtype=np.uint8)
    T = np.fromfile(DATA / "x1" / f"b{bid:04d}.T", dtype=np.uint8)
    sa = np.fromfile(DATA / "x1" / f"b{bid:04d}.sa", dtype=np.uint32).astype(np.int64)
    return n, p, L, T, sa


def runs_split_p(L: np.ndarray, p: int):
    n = len(L)
    head = np.ones(n, dtype=bool)
    head[1:] = L[1:] != L[:-1]
    head[p] = True
    if p + 1 < n:
        head[p + 1] = True
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    return st, ln, L[st]


def runs_plain(L: np.ndarray):
    n = len(L)
    head = np.ones(n, dtype=bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    return st, ln, L[st]


def main():
    sys.setrecursionlimit(200000)
    bids = list(range(0, 117, 5))  # exact 24-block W2 spi--check TRAIN sample!
    sep_byte = ord(",")
    results = []

    for bid in bids:
        n, p, L, T, sa = load_block(bid)
        st_plain, ln_plain, by_plain = runs_plain(L)
        r_plain = len(st_plain)
        st, ln, by = runs_split_p(L, p)
        r = len(st)
        p_run = int(np.searchsorted(st, p, side="right") - 1)
        f_ord = np.argsort(by, kind="stable")
        f_ln = ln[f_ord]
        f_en = np.cumsum(f_ln)
        f_st = f_en - f_ln
        l_en = st + ln

        out_edges = [[] for _ in range(r)]
        in_deg = np.zeros(r, dtype=np.int64)
        out_deg = np.zeros(r, dtype=np.int64)
        i_ptr = j_ptr = 0
        pos = 0
        mseg = 0
        while pos < n:
            nxt = min(int(l_en[i_ptr]), int(f_en[j_ptr]))
            v = int(f_ord[j_ptr])
            w = nxt - pos
            out_edges[i_ptr].append((pos - int(st[i_ptr]), w, v, pos - int(f_st[j_ptr]), int(by[v])))
            out_deg[i_ptr] += 1
            in_deg[v] += 1
            mseg += 1
            pos = nxt
            if pos == l_en[i_ptr]:
                i_ptr += 1
            if pos == f_en[j_ptr]:
                j_ptr += 1

        is_x = np.array([(int(by[i]) == sep_byte or i == p_run) for i in range(r)], dtype=bool)
        is_11 = (~is_x) & (in_deg == 1) & (out_deg == 1)
        is_out1 = (~is_x) & (out_deg == 1)
        is_hub = (~is_x) & (~is_11)

        # Contract 1->1 chains
        macro_out = [[] for _ in range(r)]
        chain_hops = 0
        n_chains = 0
        chain_bytes_extra = 0
        chain_seen = np.zeros(r, dtype=bool)
        # Also track: how many 1->1 runs have width == 1 vs width <= 16 vs width > 16
        w11_le16 = int(np.count_nonzero(is_11 & (ln <= 16)))
        whub_le16 = int(np.count_nonzero(is_hub & (ln <= 16)))

        for u in range(r):
            if is_11[u]:
                continue
            for (off_src, w, v, off_dst, b0) in out_edges[u]:
                if is_11[v]:
                    n_chains += 1
                    bs = bytearray([b0])
                    cur = v
                    cur_off = off_dst
                    steps = 0
                    while is_11[cur]:
                        chain_seen[cur] = True
                        e0 = out_edges[cur][0]
                        cur_off = e0[3] + cur_off
                        cur = e0[2]
                        bs.append(e0[4])
                        steps += 1
                    chain_hops += steps
                    chain_bytes_extra += steps
                    macro_out[u].append((off_src, w, cur, cur_off, bytes(bs)))
                else:
                    macro_out[u].append((off_src, w, v, off_dst, bytes([b0])))
        assert int(chain_seen.sum()) == int(is_11.sum())

        # Also test: what about contracting ALL `out_deg == 1` nodes (even if in_deg > 1) via
        # `jump[i] = (dst_hub, add_off, bytes)`? Measure exact DFS events on the `out_deg > 1` core!
        # Wait: memoizing jumps from `is_out1` runs avoids stopping at in_deg>1, out_deg==1 nodes!
        # Count surviving nodes (`out_deg > 1` or `is_x`) and exact DFS events on THAT core!
        is_out1_seen = {}

        def resolve_out1(u: int):
            if u in is_out1_seen:
                return is_out1_seen[u]
            if not is_out1[u]:
                return (u, 0, b"")
            chain = []
            cur = u
            while is_out1[cur] and cur not in is_out1_seen:
                chain.append(cur)
                e0 = out_edges[cur][0]
                cur = e0[2]
            if cur in is_out1_seen:
                dst, off, bs = is_out1_seen[cur]
            else:
                dst, off, bs = (cur, 0, b"")
            for node in reversed(chain):
                e0 = out_edges[node][0]
                off = e0[3] + off
                bs = bytes([e0[4]]) + bs
                is_out1_seen[node] = (dst, off, bs)
            return is_out1_seen[u]

        # Build X base
        x_runs = np.flatnonzero(is_x)
        x_base = np.full(r, -1, dtype=np.int64)
        V = 0
        for xr in x_runs:
            x_base[xr] = V
            V += int(ln[xr])

        # Contracted 1->1 DFS
        dfs_ev_11 = 0
        dfs_br_11 = 0
        pieces_count = 0
        path_len = 0
        # To verify T on all 24 blocks quickly, track exact word bytes!
        path = bytearray()
        word_map = {}
        words = []
        pieces = []

        def dfs11(u: int, off: int, w: int, q0: int):
            nonlocal dfs_ev_11, dfs_br_11, pieces_count
            end = off + w
            for (es, ew, v, ed, ebytes) in macro_out[u]:
                ee = es + ew
                if ee <= off:
                    continue
                if es >= end:
                    break
                a = max(off, es)
                b = min(end, ee)
                sw = b - a
                q_sub = q0 + (a - off)
                dst_off = ed + (a - es)
                dfs_ev_11 += 1
                path.extend(ebytes)
                if is_x[v]:
                    wb = bytes(path)
                    wid = word_map.get(wb)
                    if wid is None:
                        wid = len(words)
                        word_map[wb] = wid
                        words.append(wb)
                    pieces.append((q_sub, int(x_base[v]) + dst_off, sw, wid))
                    pieces_count += 1
                else:
                    dfs_br_11 += 1
                    dfs11(v, dst_off, sw, q_sub)
                del path[-len(ebytes):]

        for xr in x_runs:
            dfs11(int(xr), 0, int(ln[xr]), int(x_base[xr]))

        # Exact T check!
        pieces.sort(key=lambda t: t[0])
        nxt_arr = np.empty(V, dtype=np.int64)
        wid_arr = np.empty(V, dtype=np.int64)
        for (dom, img, w, wid) in pieces:
            nxt_arr[dom : dom + w] = np.arange(img, img + w, dtype=np.int64)
            wid_arr[dom : dom + w] = wid
        root = int(x_base[p_run])
        out = bytearray()
        q = root
        taken = 0
        while True:
            out.extend(words[int(wid_arr[q])])
            q = int(nxt_arr[q])
            taken += 1
            if q == root:
                break
        assert taken == V and bytes(out) == T.tobytes(), f"Exactness failure on b{bid}"

        # Uncontracted forward DFS event count = dfs_ev_11 + sum_over_macro_traversals(len(ebytes) - 1)?
        # Better: count directly!
        dfs_ev_uncontr = 0
        def dfs_raw_cnt(u: int, off: int, w: int):
            nonlocal dfs_ev_uncontr
            end = off + w
            for (es, ew, v, ed, _) in out_edges[u]:
                ee = es + ew
                if ee <= off:
                    continue
                if es >= end:
                    break
                a = max(off, es)
                b = min(end, ee)
                dfs_ev_uncontr += 1
                if not is_x[v]:
                    dfs_raw_cnt(v, ed + (a - es), b - a)
        for xr in x_runs:
            dfs_raw_cnt(int(xr), 0, int(ln[xr]))

        # Also count `out_deg > 1` core DFS events (using memoized `resolve_out1` jumps)!
        dfs_ev_out1 = 0
        out1_cache_hops = 0
        def dfs_out1_cnt(u: int, off: int, w: int):
            nonlocal dfs_ev_out1
            end = off + w
            for (es, ew, v, ed, _) in out_edges[u]:
                ee = es + ew
                if ee <= off:
                    continue
                if es >= end:
                    break
                a = max(off, es)
                b = min(end, ee)
                dfs_ev_out1 += 1
                dst, doff, _ = resolve_out1(v)
                if not is_x[dst]:
                    dfs_out1_cnt(dst, ed + (a - es) + doff, b - a)
        for xr in x_runs:
            dfs_out1_cnt(int(xr), 0, int(ln[xr]))
        out1_hops = int(is_out1.sum())

        # Singleton vs repeated words
        X_mask = (L == sep_byte)
        X_mask[p] = True
        xr_pos = np.flatnonzero(X_mask)
        t_X = sa[xr_pos]
        o = np.argsort(t_X, kind="stable")
        tour_t = t_X[o]
        wlens = np.diff(np.append(tour_t, n))
        T_bytes = T.tobytes()
        wcnt = {}
        for s, wl in zip(tour_t, wlens):
            wb = T_bytes[int(s) : int(s) + int(wl)]
            wcnt[wb] = wcnt.get(wb, 0) + 1
        D = len(wcnt)
        Lam = sum(len(wb) for wb in wcnt)
        D_rep = sum(1 for c in wcnt.values() if c >= 2)
        Lam_rep = sum(len(wb) for wb, c in wcnt.items() if c >= 2)
        V_rep = sum(c for c in wcnt.values() if c >= 2)

        # Rough combinatorial bit lengths (bits)
        bits_L = r_plain * (8 + math.log2(n / r_plain))
        bits_PsiX = pieces_count * (2 * math.log2(V) + math.log2(max(D, 2)))
        bits_Lam = Lam * 8

        # Pigeonhole check
        ph_lb = 1.0 - 2.0 * (mseg / r - 1.0) - float(is_x.sum()) / r
        assert is_11.sum() / r >= ph_lb - 1e-12

        # Exact b090 check of p_psi_X vs p_psi_Y
        psi_X_info = None
        if bid == 90:
            psi = np.argsort(L, kind="stable").astype(np.int64)
            rank_X = np.full(n, -1, dtype=np.int64)
            rank_X[xr_pos] = np.arange(V, dtype=np.int64)
            tr = rank_X[xr_pos[o]]
            psi_X = np.empty(V, dtype=np.int64)
            psi_X[tr] = np.roll(tr, -1)
            yr_raw = psi[xr_pos]
            Y_mask = np.zeros(n, dtype=bool)
            Y_mask[yr_raw] = True
            yr_pos = np.flatnonzero(Y_mask)
            rank_Y = np.full(n, -1, dtype=np.int64)
            rank_Y[yr_pos] = np.arange(V, dtype=np.int64)
            trY = rank_Y[psi[xr_pos[o]]]
            psi_Y = np.empty(V, dtype=np.int64)
            psi_Y[trY] = np.roll(trY, -1)
            # Notice where psi(p) sits in Y vs where p sits in X:
            p_rank_X = int(rank_X[p])
            p_rank_Y = int(rank_Y[psi[p]])
            p_psi_X = 1 + int(np.count_nonzero(psi_X[1:] != psi_X[:-1] + 1))
            p_psi_Y = 1 + int(np.count_nonzero(psi_Y[1:] != psi_Y[:-1] + 1))
            psi_X_info = {
                "p": p, "psi_p": int(psi[p]),
                "L_p": int(L[p]), "F_psi_p": int(L[psi[p]]),
                "p_rank_X": p_rank_X, "p_rank_Y": p_rank_Y,
                "p_psi_X": p_psi_X, "p_psi_Y": p_psi_Y,
                "diff": p_psi_Y - p_psi_X,
                "explanation": "L[p] != ',' so p breaks X-rank order vs Y-rank order (psi is order-preserving only on X\\{p}); moving that single element between rank_X[p] and rank_Y[psi[p]] splits/merges adjacent pieces at both source and target!"
            }

        results.append({
            "bid": bid, "n": n, "r_plain": r_plain, "r": r, "mseg": mseg,
            "r_x": int(is_x.sum()),
            "is_11": int(is_11.sum()), "is_out1": int(is_out1.sum()),
            "n_chains": n_chains, "chain_hops": chain_hops,
            "surv_nodes_11": int(is_hub.sum()) + int(is_x.sum()),
            "surv_edges_11": mseg - int(is_11.sum()),
            "surv_nodes_out1": int(np.count_nonzero(~is_out1)),
            "dfs_ev_11": dfs_ev_11, "dfs_br_11": dfs_br_11,
            "dfs_ev_out1": dfs_ev_out1, "out1_hops": out1_hops,
            "dfs_ev_uncontr": dfs_ev_uncontr,
            "pieces": pieces_count, "V": V, "D": D, "Lambda": Lam,
            "D_rep": D_rep, "Lam_rep": Lam_rep, "V_rep": V_rep,
            "w11_le16": w11_le16, "whub_le16": whub_le16,
            "bits_L": bits_L, "bits_PsiX": bits_PsiX, "bits_Lam": bits_Lam,
            "ph_lb": ph_lb, "psi_X_info": psi_X_info,
        })

    # Pooled summary over 24 TRAIN blocks
    R = sum(x["r"] for x in results)
    Rp = sum(x["r_plain"] for x in results)
    n_blk = len(results)
    # Match spi--check x1 scale: 26,567,581 / m_sample or use W2's r_x1 = 15.549 M
    r_x1 = 15_549_000.0
    print(f"=== 24-BLOCK W2 TRAIN SAMPLE (ord 0,5,...,115): ALL 24/24 EXACT ===")
    print(f"  mean r_plain/blk   = {Rp/n_blk:,.1f}  (r_split_p = {R/n_blk:,.1f})")
    print(f"  mseg / r           = {sum(x['mseg'] for x in results)/R:.4f}")
    print(f"  r_x / r            = {sum(x['r_x'] for x in results)/R:.4f}")
    print(f"  pigeonhole LB 1->1 = {sum(x['ph_lb']*x['r'] for x in results)/R:.4f}")
    print(f"  actual is_11 / r   = {sum(x['is_11'] for x in results)/R:.4f}")
    print(f"  actual is_out1 / r = {sum(x['is_out1'] for x in results)/R:.4f}")
    print(f"  n_chains / r       = {sum(x['n_chains'] for x in results)/R:.4f}")
    print(f"  surv_nodes_11 / r  = {sum(x['surv_nodes_11'] for x in results)/R:.4f} (mean {sum(x['surv_nodes_11'] for x in results)/n_blk:,.0f}/blk)")
    print(f"  surv_edges_11 / r  = {sum(x['surv_edges_11'] for x in results)/R:.4f} (mean {sum(x['surv_edges_11'] for x in results)/n_blk:,.0f}/blk)")
    print(f"  surv_nodes_out1/r  = {sum(x['surv_nodes_out1'] for x in results)/R:.4f} (mean {sum(x['surv_nodes_out1'] for x in results)/n_blk:,.0f}/blk)")
    print(f"  dfs_ev_uncontr / r = {sum(x['dfs_ev_uncontr'] for x in results)/R:.4f} (W2 spi--check 24-blk: 1.8294)")
    print(f"  dfs_ev_11 / r      = {sum(x['dfs_ev_11'] for x in results)/R:.4f}  ({sum(x['dfs_ev_uncontr'] for x in results)/sum(x['dfs_ev_11'] for x in results):.2f}x reduction!)")
    print(f"  dfs_br_11 / r      = {sum(x['dfs_br_11'] for x in results)/R:.4f}")
    print(f"  dfs_ev_out1 / r    = {sum(x['dfs_ev_out1'] for x in results)/R:.4f}  (+ out1_hops = {sum(x['out1_hops'] for x in results)/R:.4f}r)")
    print(f"  1->1 hops+dfs11 /r = {(sum(x['is_11'] for x in results)+sum(x['dfs_ev_11'] for x in results))/R:.4f}")
    print(f"  pieces / r         = {sum(x['pieces'] for x in results)/R:.4f} (mean {sum(x['pieces'] for x in results)/n_blk:,.0f}/blk)")
    print(f"  D / r              = {sum(x['D'] for x in results)/R:.4f} (mean {sum(x['D'] for x in results)/n_blk:,.0f}/blk)")
    print(f"  D_rep / D          = {sum(x['D_rep'] for x in results)/sum(x['D'] for x in results):.4f}")
    print(f"  Lam_rep / Lam      = {sum(x['Lam_rep'] for x in results)/sum(x['Lambda'] for x in results):.4f}")
    print(f"  V_rep / V          = {sum(x['V_rep'] for x in results)/sum(x['V'] for x in results):.4f}")
    print(f"  mean Lam/blk       = {sum(x['Lambda'] for x in results)/n_blk/1024:.1f} KiB  (Lam_rep = {sum(x['Lam_rep'] for x in results)/n_blk/1024:.1f} KiB)")
    print(f"  bits/blk: L_runs={sum(x['bits_L'] for x in results)/n_blk/8/1024:.1f} KiB | PsiX={sum(x['bits_PsiX'] for x in results)/n_blk/8/1024:.1f} KiB | Lam={sum(x['bits_Lam'] for x in results)/n_blk/8/1024:.1f} KiB")
    print(f"  1->1 width<=16     = {sum(x['w11_le16'] for x in results)/sum(x['is_11'] for x in results):.4f}  | hub width<=16 = {sum(x['whub_le16'] for x in results)/sum(x['r']-x['is_11']-x['r_x'] for x in results):.4f}")

    # Print b090 p_psi_X vs p_psi_Y exact diagnosis
    b90 = next(x for x in results if x["bid"] == 90)
    print(f"\n=== b090 p_psi_X vs p_psi_Y EXACT ===")
    print(json.dumps(b90["psi_X_info"], indent=2))

    # Print exact x1 pricing comparison vs 53.83 ms x1 checked budget!
    f_11 = sum(x["is_11"] for x in results) / R
    f_dfs11 = sum(x["dfs_ev_11"] for x in results) / R
    f_out1 = sum(x["is_out1"] for x in results) / R
    f_dfs_o1 = sum(x["dfs_ev_out1"] for x in results) / R
    print("\n=== EXACT x1 BUDGET CHECK (r_x1 = 15.549 M; budget = 53.83 checked / 77.05 1.0x) ===")
    print(f"  Phase 2 hops (1->1): {f_11*r_x1/1e6:.2f} M  -> at 1.10 ns (12-lane L2/L3 chase): {f_11*r_x1*1.10e-6:.2f} ms")
    print(f"  Phase 3 events (1->1 DFS): {f_dfs11*r_x1/1e6:.2f} M -> at 11.07 ns (W2 dfs2): {f_dfs11*r_x1*11.07e-6:.2f} ms | at 4.0 ns: {f_dfs11*r_x1*4.0e-6:.2f} ms | at 2.0 ns: {f_dfs11*r_x1*2.0e-6:.2f} ms")
    print(f"  out1 hops: {f_out1*r_x1/1e6:.2f} M; out1 DFS events: {f_dfs_o1*r_x1/1e6:.2f} M")
    print(f"  Fixed W2 terms (front 3.10 + roots 0.42 + dict 0.92 + meta 0.86 + wire 1.05) = 6.35 ms")
    print(f"  Merge floor (22 Ir/run, 0 Bcm, 0 mem) = 17.51 ms  |  W2 measured merge3 = 63.80 ms")
    print(f"  Idealized 1->1 floor (17.51 merge + 1.10*hops + 2.0*dfs11 + 6.35 fixed + 0.83 guard) = {17.51 + f_11*r_x1*1.10e-6 + f_dfs11*r_x1*2.0e-6 + 6.35 + 0.83:.2f} ms")
    print(f"  EVEN WITH 0-COST MERGE & 0-COST GUARD: 1.10*hops + 2.0*dfs11 + 6.35 = {f_11*r_x1*1.10e-6 + f_dfs11*r_x1*2.0e-6 + 6.35:.2f} ms")
    print(f"  Compare out1-core (17.51 merge + 1.10*out1 + 2.0*dfs_o1 + 6.35 + 0.83) = {17.51 + f_out1*r_x1*1.10e-6 + f_dfs_o1*r_x1*2.0e-6 + 6.35 + 0.83:.2f} ms")

    out = pathlib.Path(__file__).resolve().parent.parent / "out" / "bounds_24.json"
    out.write_text(json.dumps(results, indent=2))
    print(f"Wrote {out}")


if __name__ == "__main__":
    main()
