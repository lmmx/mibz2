#!/usr/bin/env python3
"""Independent structural census of separator-parse inverse BWT (SPI) on real Open blocks.

Measures invariants NOT covered by the W1/W2 campaign:
  1. Exact Q' piece count and L_word run count (p_self vs D vs V vs r vs r_c).
  2. Exact F-run <-> L-run common refinement N_ref and joint (in_deg, out_deg) distribution,
     plus maximal unary-chain core size (after contracting in=1,out=1 non-sep runs).
  3. Reduction A: two-sided WordIET run-elimination `elimToSet X_c` exact composition count
     (replacing d_in incoming and d_out outgoing intervals by at most d_in + d_out - 1 pieces)
     under multiple elimination orders:
       - unary_min_exp: eliminate min(d_in, d_out)==1 first, else min(d_in + d_out - 2)
       - min_width: smallest run length first
       - max_width: widest run length first (Open-style)
       - row_order: sequential row order
  4. Compact (Patricia) prefix trie size (<= 2D - 1) vs uncompacted N_trie vs N_frag vs Lambda.
  5. Exact permutation-vs-dictionary breakdown and G1* check across separator bytes.

STRICT SPLIT DISCIPLINE: only reads TRAIN blocks (ord < 117) unless --allow-held is passed.
"""
from __future__ import annotations

import argparse
import heapq
import json
import os
import pathlib
import sys
import time
from collections import Counter

import numpy as np


def load_manifest(data_dir: pathlib.Path, sset: str):
    rows = (data_dir / sset / "manifest.tsv").read_text().splitlines()
    head = rows[0].split("\t")
    return [dict(zip(head, map(int, r.split("\t")))) for r in rows[1:]]


def load_block(data_dir: pathlib.Path, sset: str, entry: dict):
    bid = entry["ord"]
    L = np.fromfile(data_dir / sset / f"b{bid:04d}.L", dtype=np.uint8)
    assert len(L) == entry["n"]
    return entry["n"], entry["primary"], L


def maximal_runs(L: np.ndarray):
    n = len(L)
    if n == 0:
        return np.empty(0, np.int64), np.empty(0, np.int64), np.empty(0, np.uint8)
    chg = np.flatnonzero(L[1:] != L[:-1]) + 1
    st = np.concatenate(([0], chg))
    en = np.concatenate((chg, [n]))
    return st, en - st, L[st]


def compute_lf(L: np.ndarray):
    n = len(L)
    counts = np.bincount(L, minlength=256)
    C = np.zeros(256, np.int64)
    C[1:] = np.cumsum(counts[:-1])
    # Vectorized stable counting sort gives psi; invert for lf
    order = np.argsort(L, kind="stable")
    lf = np.empty(n, np.int64)
    lf[order] = np.arange(n, dtype=np.int64)
    return lf, order, C, counts


def build_refinement_graph(st, ln, by, C, counts):
    """Build exact F-run <-> L-run common refinement intervals in O(r).

    Each L-run k = [st[k], st[k]+ln[k]) maps under LF to a contiguous F-interval
    [lf_st[k], lf_st[k]+ln[k]) inside bucket B_{by[k]}.
    Returns list of refined intervals (l_run, f_run, width) where f_run is the L-run
    whose LF-image covers this subinterval of row space!
    """
    r = len(st)
    n = int(st[-1] + ln[-1]) if r > 0 else 0
    # Compute L-run LF starts by byte
    cur = C.copy()
    lf_st = np.empty(r, np.int64)
    # Sort runs by (byte, row_order) using stable radix/counting sort
    rc = np.bincount(by, minlength=256)
    fb = np.zeros(257, np.int64)
    fb[1:] = np.cumsum(rc)
    pos = fb[:-1].copy()
    f_run_id = np.empty(r, np.int64)
    f_st = np.empty(r, np.int64)
    f_ln = np.empty(r, np.int64)
    for k in range(r):
        b = int(by[k])
        p = int(pos[b])
        pos[b] = p + 1
        f_run_id[p] = k
        f_st[p] = int(st[k])
        f_ln[p] = int(ln[k])
        lf_st[k] = int(cur[b])
        cur[b] += int(ln[k])

    # Two-pointer merge of L-tiling (st, ln) and F-tiling (LF-images of f_run_id)
    # For row interval [a, b) inside L-run k and inside LF(f_k):
    #   LF maps row a in f_k to... wait: f_k is the run whose LF-image covers [a, b)
    #   so psi maps [a, b) (inside L-run k) -> [f_st[fi] + (a - fs), ...) inside L-run f_k!
    li = 0
    fi = 0
    ls = 0
    le = int(ln[0])
    fs = 0
    fe = int(f_ln[0])
    out_deg = np.zeros(r, np.int32)  # psi-direction out-degree of L-run k (number of F-pieces covering k)
    in_deg = np.zeros(r, np.int32)   # psi-direction in-degree of L-run f_k (number of L-runs inside LF(f_k))
    edges = []  # (l_run_k, l_start_off, width, target_run_f_k, target_off)
    n_ref = 0
    while li < r and fi < r:
        a = ls if ls > fs else fs
        b = le if le < fe else fe
        w = b - a
        if w > 0:
            fk = int(f_run_id[fi])
            out_deg[li] += 1
            in_deg[fk] += 1
            edges.append((li, a, w, fk, int(f_st[fi]) + (a - fs)))
            n_ref += 1
        if le < fe:
            li += 1
            if li < r:
                ls = le
                le += int(ln[li])
        elif fe < le:
            fi += 1
            if fi < r:
                fs = fe
                fe += int(f_ln[fi])
        else:
            li += 1
            fi += 1
            if li < r:
                ls = le
                le += int(ln[li])
            if fi < r:
                fs = fe
                fe += int(f_ln[fi])
    return n_ref, out_deg, in_deg, edges, f_run_id, f_st, f_ln, lf_st


def compute_spi_stats(L: np.ndarray, p: int, sep: int, st, ln, by, lf, psi):
    """Exact SPI stats on separator class X_c = {L == sep} U {p}."""
    n = len(L)
    X = (L == sep)
    p_extra = not bool(X[p])
    X[p] = True
    x_rows = np.flatnonzero(X)
    V = len(x_rows)
    # Count Q' pieces (maximal constant-L runs on x_rows)
    Lx = L[x_rows]
    q_pieces = 1 + int(np.sum(Lx[1:] != Lx[:-1])) if V > 0 else 0
    # Number of separator L-runs
    r_c = int(np.sum(by == sep))
    # Map row -> X-rank
    xrank = np.full(n, -1, np.int64)
    xrank[x_rows] = np.arange(V, dtype=np.int64)

    # Walk psi from p to verify single cycle and collect exact return words & pieces
    # For speed, only build word dicts when V is reasonable (all Wikidata blocks have V <= 250K)
    cur = p
    # Precompute next X row and word length for each X row using one walk of length n
    nxt_xr = np.empty(V, np.int64)
    w_len = np.empty(V, np.int64)
    w_start_pos = np.empty(V, np.int64)
    T = np.empty(n, np.uint8)
    F = L[np.argsort(L, kind="stable")]
    # Wait: use exact psi walk once (n ~ 900K takes ~0.15s in Python/C? No, write fast loop via memoryview/bytes!)
    # Even faster: we can do it cleanly in numpy? No, single cycle is sequential; use pure list/bytearray
    psi_l = psi.tolist()
    F_l = F.tolist()
    X_l = X.tolist()
    xrank_l = xrank.tolist()

    pos = 0
    cur_xr = xrank_l[p]
    visit_order = []
    word_bytes_list = []
    buf = bytearray()
    steps = 0
    while steps < n:
        buf.append(F_l[cur])
        nxt = psi_l[cur]
        steps += 1
        if X_l[nxt]:
            ny = xrank_l[nxt]
            nxt_xr[cur_xr] = ny
            w_len[cur_xr] = len(buf)
            word_bytes_list.append((cur_xr, bytes(buf)))
            buf.clear()
            cur_xr = ny
            if nxt == p:
                break
        cur = nxt
    single_cycle = (steps == n and cur_xr == xrank_l[p] and len(word_bytes_list) == V)

    # Intern distinct words (and count word occurrences & Lambda)
    word_map = {}
    wid_of_xr = np.full(V, -1, np.int64)
    words = []
    lam = 0
    for xr, wb in word_bytes_list:
        wid = word_map.get(wb)
        if wid is None:
            wid = len(words)
            word_map[wb] = wid
            words.append(wb)
            lam += len(wb)
        wid_of_xr[xr] = wid
    D = len(words)

    # Exact p_self (maximal L_word runs = contiguous dom, contiguous img, same word id)
    if V > 0:
        same = (wid_of_xr[1:] == wid_of_xr[:-1]) & (nxt_xr[1:] == nxt_xr[:-1] + 1)
        p_self = V - int(np.sum(same))
        # Also count word-bucket pieces (only splitting on wid change, ignoring img gaps)
        p_word_only = 1 + int(np.sum(wid_of_xr[1:] != wid_of_xr[:-1]))
    else:
        p_self = 0
        p_word_only = 0

    # Compact (Patricia) prefix trie node count and uncompacted prefix trie node count
    words_sorted = sorted(words)
    n_trie = 0
    n_patricia_splits = 0
    prev = b""
    # Track LCPs between consecutive sorted words; distinct LCP values inside branches give internal nodes
    lcps = []
    for w in words_sorted:
        m = min(len(prev), len(w))
        lcp = 0
        while lcp < m and prev[lcp] == w[lcp]:
            lcp += 1
        n_trie += len(w) - lcp
        if prev:
            lcps.append(lcp)
        prev = w
    # Count internal nodes of compact prefix trie (exact via stack over sorted LCPs)
    stack = [0]
    internal = 0
    for lcp in lcps:
        popped = False
        while stack and stack[-1] > lcp:
            stack.pop()
            popped = True
        if not stack or stack[-1] < lcp:
            stack.append(lcp)
            internal += 1
    n_patricia = D + internal  # leaves + branching internal nodes (excluding root if empty)

    # Check G1* (3 consecutive 1-byte sep words)
    sep_wb = bytes([sep])
    sep_wid = word_map.get(sep_wb, -1)
    g1_star_refuse = False
    if sep_wid >= 0:
        is_sep_xr = (wid_of_xr == sep_wid)
        for xr in np.flatnonzero(is_sep_xr):
            y1 = nxt_xr[xr]
            if is_sep_xr[y1]:
                y2 = nxt_xr[y1]
                if is_sep_xr[y2]:
                    g1_star_refuse = True
                    break

    return {
        "V": V,
        "r_c": r_c,
        "p_extra": p_extra,
        "q_pieces": q_pieces,
        "D": D,
        "lambda": lam,
        "p_self": p_self,
        "p_word_only": p_word_only,
        "n_trie": n_trie,
        "n_patricia": n_patricia,
        "single_cycle": single_cycle,
        "g1_star_refuse": g1_star_refuse,
    }


def simulate_iet_elimination(r, st, ln, by, edges, kp, sep, order="unary_min_exp"):
    """Exact two-sided WordIET run-elimination eliminating all runs j not in X_c.

    Every non-terminal node j holds:
      - `ins`: sorted contiguous list of incoming pieces (partitioning [st[j], st[j]+ln[j]) via image)
      - `outs`: sorted contiguous list of outgoing pieces (partitioning [st[j], st[j]+ln[j]) via domain)
    Wait: each piece is (src_node, dst_node, src_off, dst_off, width).
    Actually, inside run j, `outs` are the subintervals partitioning [st[j], st[j]+ln[j]) mapped by psi
    to `dst_node`. `ins` are the subintervals partitioning [st[j], st[j]+ln[j]) coming from `src_node`
    (i.e. LF-images inside F-buckets!).
    Eliminating node j replaces `ins` and `outs` by their common refinement (at most d_in + d_out - 1
    pieces!), connecting src -> dst directly!
    Wait: any node j == kp is NOT eliminated (since p is always retained; or split kp into {p} and rest,
    here we keep the entire run kp retained, which is strictly fewer eliminations — a valid lower bound
    on compositions for keeping X_c!).
    """
    # Build doubly-linked interval partitions for each node j in 0..r-1
    # Each piece id maps to [src, src_a, w, dst, dst_a]
    # Keep per-node lists of piece ids sorted by dst_a (`ins`) and src_a (`outs`).
    # Since eliminating a node only merges its sorted `ins` and `outs` locally, use Python lists!
    # Also keep exact active edge count and composition count!
    retain = [bool(by[k] == sep or k == kp) for k in range(r)]
    # Store pieces in flat arrays (dynamically appended)
    p_src = []
    p_dst = []
    p_sa = []   # relative offset in src run (0..ln[src])
    p_da = []   # relative offset in dst run (0..ln[dst])
    p_w = []
    p_alive = []

    ins = [[] for _ in range(r)]
    outs = [[] for _ in range(r)]

    for li, a, w, fk, ta in edges:
        pid = len(p_src)
        sa = a - int(st[li])
        da = ta - int(st[fk])
        p_src.append(li)
        p_dst.append(fk)
        p_sa.append(sa)
        p_da.append(da)
        p_w.append(w)
        p_alive.append(True)
        outs[li].append(pid)
        ins[fk].append(pid)

    # Sort each node's `ins` by p_da and `outs` by p_sa (outs are already sorted from merge!)
    for j in range(r):
        if len(ins[j]) > 1:
            ins[j].sort(key=lambda pid: p_da[pid])
        if len(outs[j]) > 1:
            outs[j].sort(key=lambda pid: p_sa[pid])

    # Track live counts (avoid O(d) scans unless needed)
    done = retain[:]
    elim_steps = 0
    total_refined = 0
    total_unary_steps = 0
    total_branch_steps = 0
    total_new_pieces_created = 0
    max_live_edges = len(edges)
    live_edges = len(edges)
    max_degree_seen = 0
    # Note: we do NOT need to re-sort src's outs or dst's ins on every splice if we replace
    # the single old piece id with the list of split pieces in place!
    # Wait: replacing in-place in a list of length <= ~10 is O(1); if a node grows large (super-hub),
    # track list version or bisect! For exact simulation on r ~ 50K, let's check how large max_deg gets.
    def replace_in_list(lst, old_pid, new_pids):
        if len(new_pids) == 1:
            for idx, v in enumerate(lst):
                if v == old_pid:
                    lst[idx] = new_pids[0]
                    return
        else:
            for idx, v in enumerate(lst):
                if v == old_pid:
                    lst[idx:idx + 1] = new_pids
                    return

    # Priority queue (lazy deletion via version array)
    ver = [0] * r
    pq = []

    def priority(j):
        di = len(ins[j])
        do = len(outs[j])
        if order == "unary_min_exp":
            # Unary (min<=1) first with 0 penalty; otherwise delta = di + do - 2, break ties by min(di,do)
            mn = di if di < do else do
            if mn <= 1:
                return (0, di + do, j)
            return (1, di + do - 2, mn, j)
        elif order == "min_exp":
            return (di + do - 2, di * do, j)
        elif order == "min_width":
            return (int(ln[j]), di + do, j)
        elif order == "max_width":
            return (-int(ln[j]), di + do, j)
        elif order == "row_order":
            return (j,)
        raise ValueError(order)

    def push_node(j):
        if not done[j]:
            ver[j] += 1
            heapq.heappush(pq, (priority(j), ver[j], j))

    # Build initial heap
    for j in range(r):
        if not done[j]:
            push_node(j)

    # Note: self-loops on j (src == dst == j)! Handle cleanly: a self-loop can only occur
    # in a non-single-cycle / periodic block or a run whose LF image hits itself.
    # For safety, track self-loop skipped nodes.
    self_loop_nodes = 0
    while pq:
        _, v, j = heapq.heappop(pq)
        if done[j] or v != ver[j]:
            continue
        in_list = ins[j]
        out_list = outs[j]
        di = len(in_list)
        do = len(out_list)
        # Check for self-loops (src == dst == j)
        has_self = any(p_src[pid] == j for pid in in_list)
        if has_self:
            self_loop_nodes += 1
            done[j] = True
            continue
        done[j] = True
        elim_steps += 1
        if di == 1 or do == 1:
            total_unary_steps += 1
        else:
            total_branch_steps += 1
        mx = di if di > do else do
        if mx > max_degree_seen:
            max_degree_seen = mx

        # Common refinement of in_list (by p_da) and out_list (by p_sa)
        # Wait: verify invariant: sum of widths matches ln[j]
        ii = 0
        oi = 0
        in_splits = {pid: [] for pid in in_list}
        out_splits = {pid: [] for pid in out_list}
        touched = set()
        new_count = 0
        while ii < di and oi < do:
            ipid = in_list[ii]
            opid = out_list[oi]
            ia = p_da[ipid]
            ib = ia + p_w[ipid]
            oa = p_sa[opid]
            ob = oa + p_w[opid]
            a = ia if ia > oa else oa
            b = ib if ib < ob else ob
            w = b - a
            if w > 0:
                src = p_src[ipid]
                dst = p_dst[opid]
                new_sa = p_sa[ipid] + (a - ia)
                new_da = p_da[opid] + (a - oa)
                npid = len(p_src)
                p_src.append(src)
                p_dst.append(dst)
                p_sa.append(new_sa)
                p_da.append(new_da)
                p_w.append(w)
                p_alive.append(True)
                in_splits[ipid].append(npid)
                out_splits[opid].append(npid)
                touched.add(src)
                touched.add(dst)
                new_count += 1
            if ib < ob:
                ii += 1
            elif ob < ib:
                oi += 1
            else:
                ii += 1
                oi += 1

        # Apply replacements on src.outs and dst.ins
        for ipid, npids in in_splits.items():
            src = p_src[ipid]
            replace_in_list(outs[src], ipid, npids)
            p_alive[ipid] = False
        for opid, npids in out_splits.items():
            dst = p_dst[opid]
            replace_in_list(ins[dst], opid, npids)
            p_alive[opid] = False
        ins[j] = []
        outs[j] = []

        total_refined += new_count
        total_new_pieces_created += (new_count - (di + do))
        live_edges = live_edges - di - do + new_count
        if live_edges > max_live_edges:
            max_live_edges = live_edges

        # Only re-push neighbors if degree changed AND order cares about degree
        if order in ("unary_min_exp", "min_exp"):
            for nb in touched:
                if not done[nb]:
                    push_node(nb)

    final_edges = live_edges
    return {
        "order": order,
        "elim_steps": elim_steps,
        "unary_steps": total_unary_steps,
        "branch_steps": total_branch_steps,
        "total_refined": total_refined,
        "max_live_edges": max_live_edges,
        "max_degree_seen": max_degree_seen,
        "final_edges": final_edges,
        "self_loop_nodes": self_loop_nodes,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", default="/tmp/uc-work/data")
    ap.add_argument("--sset", default="x1")
    ap.add_argument("--sep", type=int, default=ord(","))
    ap.add_argument("--ids", type=int, nargs="*", default=None)
    ap.add_argument("--elim-ids", type=int, nargs="*", default=[0, 5, 10, 37, 90])
    ap.add_argument("--orders", nargs="*", default=["unary_min_exp", "min_exp", "min_width", "max_width", "row_order"])
    ap.add_argument("--allow-held", action="store_true")
    ap.add_argument("--out", default=None)
    args = ap.parse_args()

    data_dir = pathlib.Path(args.data)
    man = load_manifest(data_dir, args.sset)
    if args.ids is None:
        sel = [m for m in man if (args.allow_held or m["ord"] < 117)]
    else:
        want = set(args.ids)
        sel = [m for m in man if m["ord"] in want]
        if not args.allow_held:
            for m in sel:
                assert m["ord"] < 117, f"Refusing HELD block {m['ord']} without --allow-held"

    t0 = time.time()
    records = []
    deg_hist = Counter()
    for m in sel:
        n, p, L = load_block(data_dir, args.sset, m)
        st, ln, by = maximal_runs(L)
        r = len(st)
        lf, order, C, counts = compute_lf(L)
        psi = np.empty(n, np.int64)
        psi[lf] = np.arange(n, dtype=np.int64)
        n_ref, out_deg, in_deg, edges, f_run_id, f_st, f_ln, lf_st = build_refinement_graph(st, ln, by, C, counts)
        kp = int(np.searchsorted(st, p, side="right") - 1)
        both1 = int(np.sum((in_deg == 1) & (out_deg == 1)))
        both1_nonsep = int(np.sum((in_deg == 1) & (out_deg == 1) & (by != args.sep) & (np.arange(r) != kp)))
        out1 = int(np.sum(out_deg == 1))
        in1 = int(np.sum(in_deg == 1))
        for i_d, o_d in zip(in_deg.tolist(), out_deg.tolist()):
            deg_hist[(min(i_d, 4), min(o_d, 4))] += 1

        spi = compute_spi_stats(L, p, args.sep, st, ln, by, lf, psi)
        rec = {
            "ord": m["ord"],
            "n": n,
            "r": r,
            "n_ref": n_ref,
            "out1": out1,
            "in1": in1,
            "both1": both1,
            "both1_nonsep": both1_nonsep,
            "core_nonsep": r - both1_nonsep,
            "max_in_deg": int(in_deg.max()),
            "max_out_deg": int(out_deg.max()),
            **spi,
        }
        if m["ord"] in args.elim_ids:
            elim_res = {}
            for ord_name in args.orders:
                elim_res[ord_name] = simulate_iet_elimination(r, st, ln, by, edges, kp, args.sep, ord_name)
            rec["elim"] = elim_res
            print(
                f"ord={m['ord']:3d} r={r:6d} n_ref/r={n_ref/r:.4f} V={spi['V']:6d} "
                f"p_self={spi['p_self']:5d} D={spi['D']:5d} patricia={spi['n_patricia']:5d} "
                f"both1_nonsep/r={both1_nonsep/r:.4f} "
                + " ".join(
                    f"{k}:{v['total_refined']/r:.3f}r(u={v['unary_steps']/r:.3f},maxd={v['max_degree_seen']})"
                    for k, v in elim_res.items()
                ),
                flush=True,
            )
        records.append(rec)

    tot_r = sum(x["r"] for x in records)
    tot_n = sum(x["n"] for x in records)
    summary = {
        "sset": args.sset,
        "sep": args.sep,
        "blocks": len(records),
        "elapsed_s": round(time.time() - t0, 2),
        "tot_n": tot_n,
        "tot_r": tot_r,
        "n_ref_over_r": sum(x["n_ref"] for x in records) / tot_r,
        "out1_over_r": sum(x["out1"] for x in records) / tot_r,
        "in1_over_r": sum(x["in1"] for x in records) / tot_r,
        "both1_over_r": sum(x["both1"] for x in records) / tot_r,
        "both1_nonsep_over_r": sum(x["both1_nonsep"] for x in records) / tot_r,
        "core_nonsep_over_r": sum(x["core_nonsep"] for x in records) / tot_r,
        "V_over_r": sum(x["V"] for x in records) / tot_r,
        "r_c_over_r": sum(x["r_c"] for x in records) / tot_r,
        "p_self_over_r": sum(x["p_self"] for x in records) / tot_r,
        "p_self_over_D": sum(x["p_self"] for x in records) / max(1, sum(x["D"] for x in records)),
        "p_word_only_over_r": sum(x["p_word_only"] for x in records) / tot_r,
        "D_over_r": sum(x["D"] for x in records) / tot_r,
        "lambda_over_r": sum(x["lambda"] for x in records) / tot_r,
        "n_trie_over_r": sum(x["n_trie"] for x in records) / tot_r,
        "n_patricia_over_r": sum(x["n_patricia"] for x in records) / tot_r,
        "q_pieces_dist": dict(Counter(x["q_pieces"] for x in records)),
        "all_single_cycle": all(x["single_cycle"] for x in records),
        "g1_star_refusals": sum(1 for x in records if x["g1_star_refuse"]),
        "deg_hist_capped4": {f"in{k[0]}_out{k[1]}": v for k, v in sorted(deg_hist.items())},
        "elim_summary": {},
        "records": records,
    }
    elim_blocks = [x for x in records if "elim" in x]
    if elim_blocks:
        er = sum(x["r"] for x in elim_blocks)
        for ord_name in args.orders:
            summary["elim_summary"][ord_name] = {
                "blocks": len(elim_blocks),
                "total_refined_over_r": sum(x["elim"][ord_name]["total_refined"] for x in elim_blocks) / er,
                "elim_steps_over_r": sum(x["elim"][ord_name]["elim_steps"] for x in elim_blocks) / er,
                "unary_steps_over_r": sum(x["elim"][ord_name]["unary_steps"] for x in elim_blocks) / er,
                "branch_steps_over_r": sum(x["elim"][ord_name]["branch_steps"] for x in elim_blocks) / er,
                "max_live_edges_over_r": max(x["elim"][ord_name]["max_live_edges"] / x["r"] for x in elim_blocks),
                "max_degree_seen": max(x["elim"][ord_name]["max_degree_seen"] for x in elim_blocks),
                "final_edges_over_r": sum(x["elim"][ord_name]["final_edges"] for x in elim_blocks) / er,
                "self_loop_nodes": sum(x["elim"][ord_name]["self_loop_nodes"] for x in elim_blocks),
            }

    print("\n=== SUMMARY ===")
    print(json.dumps({k: v for k, v in summary.items() if k != "records"}, indent=2))
    if args.out:
        pathlib.Path(args.out).write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
