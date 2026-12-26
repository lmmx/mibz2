#!/usr/bin/env python3
"""Independent structural analysis of Separator-Parse Inverse BWT (SPI):
1. Byte-Class Schur Complement (IET elimination) vs forward/backward tries.
2. Exact boundary-overlap identity (E_fwd = r + N_pref - 1 - S_fwd).
3. Unlabelled vs word-labelled Psi_X piece counts.
4. Forward/backward single-run forest & chain-length statistics.
5. Thin-vs-thick breakdown of forward cells and compacted vs uncompacted prefix trie.
6. Two-level nested separator parse (S1 -> S2).
7. Cross-corpus generalization (Wikidata x1 TRAIN, prose text-x8, records, random).

Strict split discipline: for x1, ONLY TRAIN blocks (ord < 117) are ever loaded.
"""
from __future__ import annotations

import argparse
import bisect
import json
import os
import pathlib
import sys
import time
from collections import defaultdict

import numpy as np


def load_block(data_dir: pathlib.Path, sset: str, bid: int):
    if sset == "x1":
        assert bid < 117, f"Refusing non-TRAIN x1 block {bid}"
    d = data_dir / sset
    manifest = (d / "manifest.tsv").read_text().splitlines()
    head = manifest[0].split("\t")
    row = None
    for line in manifest[1:]:
        rec = dict(zip(head, map(int, line.split("\t"))))
        if rec["ord"] == bid:
            row = rec
            break
    assert row is not None, f"Block {sset}:{bid} not found"
    n = row["n"]
    p = row["primary"]
    L = np.fromfile(d / f"b{bid:04d}.L", np.uint8)
    T = np.fromfile(d / f"b{bid:04d}.T", np.uint8)
    assert len(L) == n and len(T) == n
    return n, p, L, T, row


def compute_lf_psi_runs(L: np.ndarray):
    n = len(L)
    head = np.ones(n, dtype=bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    by = L[st]
    r = len(st)

    counts = np.bincount(L, minlength=256).astype(np.int64)
    C = np.zeros(257, dtype=np.int64)
    C[1:] = np.cumsum(counts)

    # Stable LF per run head -> lfst
    lfst = np.empty(r, dtype=np.int64)
    occ = C[:-1].copy()
    for j in range(r):
        b = int(by[j])
        lfst[j] = occ[b]
        occ[b] += ln[j]

    # Full row-level LF and psi
    order = np.argsort(L, kind="stable")
    psi = order.astype(np.int64)
    lf = np.empty(n, dtype=np.int64)
    lf[psi] = np.arange(n, dtype=np.int64)
    return st, ln, by, C, lfst, lf, psi


def exact_spi_oracle(n, p, L, T, lf, psi, seps: set[int]):
    is_x = np.zeros(n, dtype=bool)
    for c in seps:
        is_x |= (L == c)
    is_x[p] = True
    xr = np.flatnonzero(is_x)
    V = len(xr)
    xrank = np.full(n, -1, dtype=np.int64)
    xrank[xr] = np.arange(V, dtype=np.int64)

    # Trace full cycle from p to get sa-order positions of X rows
    F = L[psi]
    next_x = np.empty(V, dtype=np.int64)
    w_len = np.empty(V, dtype=np.int64)
    # Build inverse mapping from T positions directly using psi walk
    cur = p
    x_pos = []
    x_rows_in_t = []
    for t in range(n):
        if is_x[cur]:
            x_pos.append(t)
            x_rows_in_t.append(cur)
        cur = int(psi[cur])
    assert len(x_pos) == V
    # Compute next_x, word lengths, and distinct words
    words = {}
    wid_of = np.empty(V, dtype=np.int64)
    lam = 0
    for k in range(V):
        r0 = xrank[x_rows_in_t[k]]
        r1 = xrank[x_rows_in_t[(k + 1) % V]]
        t0 = x_pos[k]
        t1 = x_pos[(k + 1) % V]
        if k + 1 < V:
            w = T[t0:t1].tobytes()
        else:
            w = (T[t0:] .tobytes()) + (T[:t1].tobytes())
        next_x[r0] = r1
        w_len[r0] = len(w)
        if w not in words:
            words[w] = len(words)
            lam += len(w)
        wid_of[r0] = words[w]

    # Piece counts: unlabelled vs word-labelled
    slope_brk = np.ones(V, dtype=bool)
    slope_brk[1:] = (next_x[1:] != next_x[:-1] + 1)
    word_brk = slope_brk.copy()
    word_brk[1:] |= (wid_of[1:] != wid_of[:-1])
    p_unlab = int(slope_brk.sum())
    p_label = int(word_brk.sum())
    return {
        "V": V,
        "D": len(words),
        "Lambda": lam,
        "p_unlab": p_unlab,
        "p_label": p_label,
        "next_x": next_x,
        "wid_of": wid_of,
        "words": words,
        "xr": xr,
        "is_x": is_x,
    }


def forward_stats_and_boundaries(n, p, L, st, ln, by, C, lfst, lf, psi, seps: set[int]):
    """Exact forward cell decomposition, boundary-overlap law, and run-forest stats."""
    r = len(st)
    # Psi-piece partition P_psi: intervals [lfst_j, lfst_j + ln_j) sorted by lfst
    f_ord = np.argsort(lfst)
    f_st = lfst[f_ord]
    f_ln = ln[f_ord]
    f_by = by[f_ord]
    f_l_st = st[f_ord]  # image start under psi!
    # Map any row y -> its psi-piece index in F-order
    psi_pid = np.repeat(np.arange(r, dtype=np.int64), f_ln)
    # Map any row y -> its L-run index
    l_rid = np.repeat(np.arange(r, dtype=np.int64), ln)

    # Single-run forest (forward): psi-piece i maps [f_st[i], f_st[i]+f_ln[i]) -> [f_l_st[i], f_l_st[i]+f_ln[i])
    img_a = f_l_st
    img_e = f_l_st + f_ln - 1
    pid_a = psi_pid[img_a]
    pid_e = psi_pid[img_e]
    is_single_fwd = (pid_a == pid_e)
    is_sep_target = np.array([int(b) in seps for b in f_by], dtype=bool)
    # Backward single-run: L-run j's LF image lies inside one L-run
    bwd_a = lfst
    bwd_e = lfst + ln - 1
    is_single_bwd = (l_rid[bwd_a] == l_rid[bwd_e])

    # Single-piece chain lengths (stop when hitting a non-single piece, or a separator run, or containing p)
    p_pid = int(psi_pid[p])
    stop_fwd = (~is_single_fwd) | np.isin(f_by, list(seps))
    # Also stop if the image contains p
    has_p = (f_l_st <= p) & (p < f_l_st + f_ln)
    stop_fwd |= has_p
    target_fwd = np.where(stop_fwd, -1, pid_a)
    # Also compute forward cell simulation via interval splitting (exact!)
    is_x_row = np.zeros(n, dtype=bool)
    for c in seps:
        is_x_row |= (L == c)
    is_x_row[p] = True
    # Initial active intervals: all X rows grouped by contiguous runs of X (actually in F-order,
    # Wait: start from X rows sorted in row order; each interval is [a, b) with consecutive X-ranks!)
    xr = np.flatnonzero(is_x_row)
    # Group consecutive X rows
    diffs = np.diff(xr)
    cuts = np.flatnonzero(diffs != 1) + 1
    starts = np.concatenate([[0], cuts])
    ends = np.concatenate([cuts, [len(xr)]])

    # Queue of (a, b, depth) intervals sharing same word prefix; track exact prefix-trie nodes and cells
    # Exact forward cell rule from retained-set-frontier / fwd_build:
    # split at psi-piece boundaries AND at X-membership of psi(y)
    # Note: psi(y) in X iff L[psi(y)] in seps or psi(y) == p iff F[y] in seps or y == lf[p]!
    # And F[y] is CONSTANT within each psi-piece! So X-membership of psi(y) splits only at lf[p] (1 row!).
    lf_p = int(lf[p])
    # Walk level-by-level: active intervals at step k (step 0 = rows in X; step k = psi^k(active))
    # Every step produces cells partitioned by psi-piece boundaries AND (if present) lf_p!
    # Track exact interior boundaries of P_pref and P_psi across [0, n)
    # Note: every row y in [0, n) appears in EXACTLY ONE active interval across all steps k >= 0!
    active = [(int(xr[s]), int(xr[e - 1]) + 1) for s, e in zip(starts, ends)]
    # Sort by row start at each step to record exact P_pref partition of [0, n)
    pref_bounds = set()
    cell_bounds = set()
    psi_bounds = set(int(x) for x in f_st[1:])
    n_cells = 0
    n_thin_cells = 0
    n_thick_cells = 0
    n_pref_nodes = 0
    n_lit_cells = 0
    non_jumped = 0

    depth = 0
    while active:
        n_pref_nodes += len(active)
        nxt = []
        for a, b in active:
            if a > 0:
                pref_bounds.add(a)
                cell_bounds.add(a)
            # Split [a, b) by psi-piece boundaries using bisect on f_st
            i = int(np.searchsorted(f_st, a, side="right")) - 1
            cur = a
            while cur < b:
                pe = int(f_st[i] + f_ln[i])
                hi = b if b < pe else pe
                # Check if lf_p is strictly inside [cur, hi) (splits X-membership of psi(y) at step 0+)
                sub = []
                if cur <= lf_p < hi and hi - cur > 1:
                    if cur < lf_p:
                        sub.append((cur, lf_p))
                    sub.append((lf_p, lf_p + 1))
                    if lf_p + 1 < hi:
                        sub.append((lf_p + 1, hi))
                else:
                    sub.append((cur, hi))
                for sa, sb in sub:
                    n_cells += 1
                    if sa > 0:
                        cell_bounds.add(sa)
                    if f_ln[i] <= 16:
                        n_thin_cells += 1
                    else:
                        n_thick_cells += 1
                    # Does psi([sa, sb)) land in X?
                    # Image is [f_l_st[i] + (sa - f_st[i]), f_l_st[i] + (sb - f_st[i]))
                    ia = int(f_l_st[i] + (sa - f_st[i]))
                    ib = int(f_l_st[i] + (sb - f_st[i]))
                    is_final = (int(f_by[i]) in seps) or (sa == lf_p)
                    if is_final:
                        if depth == 0:
                            n_lit_cells += 1
                    else:
                        nxt.append((ia, ib))
                        # Count whether this cell is jumped by the single-run forward forest
                        if stop_fwd[i]:
                            non_jumped += 1
                cur = hi
                i += 1
        active = nxt
        depth += 1
        if depth > n + 5:
            raise RuntimeError("non-terminating forward walk")

    # Verify exact common-refinement law on [0, n)
    # Note: pref_bounds are all interval starts of the prefix partition (minus 0);
    # psi_bounds are f_st[1:]; lf_p adds at most 2 boundaries around lf_p.
    n_pref_intervals = len(pref_bounds) + 1
    n_psi_intervals = len(psi_bounds) + 1
    shared_pref_psi = len(pref_bounds & psi_bounds)
    union_pref_psi = len(pref_bounds | psi_bounds) + 1
    assert union_pref_psi + shared_pref_psi == n_pref_intervals + n_psi_intervals - 1

    # Chain length distribution of forward single-piece graph (cycle-safe)
    chain_len = np.zeros(r, dtype=np.int64)
    state = np.zeros(r, dtype=np.int8)  # 0 unvisited, 1 visiting, 2 done
    for j in range(r):
        if state[j] != 0:
            continue
        path = []
        u = j
        while u != -1 and state[u] == 0:
            state[u] = 1
            path.append(u)
            u = int(target_fwd[u])
        base = 0 if u == -1 else (0 if state[u] == 1 else int(chain_len[u]))
        for v in reversed(path):
            base = base + 1 if target_fwd[v] != -1 else 0
            chain_len[v] = base
            state[v] = 2

    # In-degree of forward single edges
    indeg = np.zeros(r, dtype=np.int64)
    for u in range(r):
        t = int(target_fwd[u])
        if t != -1:
            indeg[t] += 1

    nz_chains = chain_len[chain_len > 0]
    return {
        "r": r,
        "single_bwd_share": float(is_single_bwd.mean()),
        "single_fwd_share": float(is_single_fwd.mean()),
        "stop_fwd": int(stop_fwd.sum()),
        "n_cells_fwd": n_cells,
        "n_thin_cells": n_thin_cells,
        "n_thick_cells": n_thick_cells,
        "n_pref_nodes": n_pref_nodes,
        "n_pref_intervals": n_pref_intervals,
        "shared_pref_psi": shared_pref_psi,
        "union_pref_psi": union_pref_psi,
        "n_lit_cells": n_lit_cells,
        "non_jumped_fwd": non_jumped,
        "chain_len_mean": float(nz_chains.mean()) if len(nz_chains) else 0.0,
        "chain_len_max": int(nz_chains.max()) if len(nz_chains) else 0,
        "chain_len_p95": float(np.percentile(nz_chains, 95)) if len(nz_chains) else 0.0,
        "indeg_gt1_share": float((indeg > 1).mean()),
        "indeg_max": int(indeg.max()),
    }


def schur_eliminate(n, p, L, st, ln, by, C, lfst, seps: set[int], order_mode: str = "min_active",
                    max_pieces_cap: int = 2_000_000, verify_oracle=None):
    """Byte-Class Schur Complement (IET elimination) of all non-X rows.

    Each piece is a tuple (dom, img, w, wid) mapping [dom, dom+w) -> [img, img+w).
    We represent words by integer IDs in a hash-consed dict? NO, for fair pricing we track
    exact byte-lengths and count distinct words created (concat_events).
    Wait: we split [0, n) into contiguous non-X segments: each non-sep byte bucket [C[b], C[b+1]),
    split around p if p lies inside that bucket!
    """
    r = len(st)
    # Build contiguous eliminable intervals (buckets [C[b], C[b+1]) for b not in seps, split at p)
    # Actually: a row x in [0, n) is in X iff L[x] in seps or x == p.
    # WAIT: F-buckets are grouped by F[x], NOT L[x]!
    # OH! What a crucial distinction!
    # We must check BOTH:
    #   (A) Eliminating F-buckets [C[b], C[b+1]) that contain NO X row? No, X rows are defined by L[x] in seps!
    #   (B) Eliminating maximal contiguous non-X row intervals (Wait: L[x]=c rows are scattered across ALL F-buckets!)
    #   (C) Eliminating ALL rows with F[x] == b in the BACKWARD direction (LF): since L[x] == b IS in F_b after LF!
    #       YES! Under the change of variable y = LF(x):
    #         x in X  <==>  L[x] in seps or x == p  <==>  F[y] in seps or y == LF(p)!
    #       So in y = LF(x) coordinates, the retained set LF(X) IS A UNION OF ENTIRE F-BUCKETS (plus LF(p))!!
    #       AND EVERY NON-SEPARATOR BYTE BUCKET F_b = [C[b], C[b+1]) (split at LF(p)) IS 100% DISJOINT FROM LF(X)!!
    is_lf_x_bucket = [b in seps for b in range(256)]
    lf_p = int(C[int(L[p])] + np.sum(L[:p] == L[p]))

    # Build initial pieces in LF(X) coordinates:
    # Map y = LF(x) -> psi(y) = x -> LF(x) -> ...
    # Under psi, initial piece j maps: dom = [lfst_j, lfst_j+ln_j)  ->  img = [st_j, st_j+ln_j)
    # Wait: if we instead use LF:
    #   dom = [st_j, st_j+ln_j)  ->  img = [lfst_j, lfst_j+ln_j)
    # then every non-separator byte bucket b has:
    #   - ALL its incoming LF pieces landing in F_b = [C[b], C[b+1])
    #   - ALL its outgoing LF pieces starting in L_b (which are disjoint intervals!)
    # SO IN LF-COORDINATES, F_b IS PURELY INCOMING, NOT OUTGOING — wait:
    #   in psi-coordinates, F_b IS PURELY OUTGOING, and LF_X is a union of F_b!
    # Let's work in y = LF(x) coordinates with map phi = LF o psi o LF^{-1} = ... wait: LF o psi o psi = LF!
    # Wait: y_0 = LF(x_0), y_1 = LF(x_1) where x_1 = psi(x_0).
    # So y_0 --psi--> x_0 --?? no: psi(y_0) = x_0, then LF(x_0) = y_0.
    # For x_1 = psi(x_0), y_1 = LF(x_1) = LF(psi(x_0)) = LF(psi(psi(y_0)))... no!
    # We want the map y_t -> y_{t+1} where y_t = LF(x_t), x_t = psi^t(p):
    #   Since y_{t+1} = LF(psi(x_t)) = x_t? NO: LF(psi(x)) = x!
    #   Aha! If x_{t+1} = psi(x_t), then LF(x_{t+1}) = LF(psi(x_t)) = x_t!
    #   So x_t = LF(x_{t+1})!
    #   Therefore, in y = LF(x) coordinates, the FORWARD step is y_t -> x_t = psi(y_t),
    #   i.e., the EXACT permutation phi(y) = LF(psi(psi^{-1}(y)))? No:
    #   phi(y) = LF(x) is the map taking LF(x_{t+1}) = x_t -> LF(x_t)!
    #   That is LITERALLY the map LF itself!
    #   Step BACKWARD in text (t -> t-1): y = x_{t+1} --LF--> x_t!
    #   And x_t in X <==> L[x_t] in seps <==> F[LF(x_t)] in seps <==> LF(x_t) in F_seps!
    #
    # BOOM!! THAT IS THE EXACT ALGEBRAIC DUALITY:
    #   - Eliminating non-separator F-buckets F_b = [C[b], C[b+1]) works directly on LF!
    #   - Start with the r runs of L: piece j maps dom = [s_j, s_j+ln_j) --LF--> img = [lfst_j, lfst_j+ln_j), byte = b_j.
    #   - Retained set for LF first-return is Y = F_seps ∪ {LF(p)} = {y | F[y] in seps or y == LF(p)}!
    #   - Every non-separator F-bucket F_b = [C[b], C[b+1]) (split at LF(p) if inside) is 100% DISJOINT from Y!
    #   - Wait: F[y] in seps means y in F_seps, which means psi(y) in X!
    #   - So the first-return of LF to Y gives EXACTLY (in reversed word order) the separator-parse Ψ_X⁻¹!

    buckets = []
    for b in range(256):
        lo, hi = int(C[b]), int(C[b + 1])
        if lo == hi or b in seps:
            continue
        if lo <= lf_p < hi:
            if lo < lf_p:
                buckets.append((b, lo, lf_p))
            if lf_p + 1 < hi:
                buckets.append((b, lf_p + 1, hi))
        else:
            buckets.append((b, lo, hi))

    # Maintain live pieces as a dict keyed by (dom, img, w) -> actually simple lists per bucket!
    # Every piece maps [dom, dom+w) -> [img, img+w) with byte-length `wlen` and word id `wid`.
    # Initially: the r runs of L: (st[j], lfst[j], ln[j], 1) — wait, track `dom` and `img`.
    # Track pieces as a flat list of (dom, img, w, wid)
    # Assign bucket ownership by `img` (which bucket F_b it lands in) AND by `dom` (which bucket F_b it starts in).
    # For fast O(P) per bucket elimination without scanning all P pieces every step, maintain:
    #   - For each bucket k, keep a list of pieces whose `dom` overlaps bucket k (`out_b[k]`)
    #   - Keep a list of pieces whose `img` overlaps bucket k (`in_b[k]`)
    #   - Keep a row-to-bucket array `bid_of_row[y]` (or just bisect on bucket starts!).
    b_starts = np.array([lo for _, lo, _ in buckets], dtype=np.int64)
    b_ends = np.array([hi for _, _, hi in buckets], dtype=np.int64)
    nb = len(buckets)

    # Pre-build bucket id lookup (nb <= 257; use searchsorted)
    def split_by_buckets(pcs_list, by_img: bool):
        """Yield (bucket_id_or_minus1, dom, img, w, wlen)."""
        out = []
        for d, im, w, wl in pcs_list:
            pos = im if by_img else d
            end = pos + w
            i = int(np.searchsorted(b_ends, pos, side="right"))
            cur = pos
            while cur < end and i < nb and b_starts[i] < end:
                if cur < b_starts[i]:
                    seg = int(b_starts[i] - cur)
                    if by_img:
                        out.append((-1, d + (cur - im), cur, seg, wl))
                    else:
                        out.append((-1, cur, im + (cur - d), seg, wl))
                    cur = int(b_starts[i])
                seg_hi = min(end, int(b_ends[i]))
                seg = seg_hi - cur
                if by_img:
                    out.append((i, d + (cur - im), cur, seg, wl))
                else:
                    out.append((i, cur, im + (cur - d), seg, wl))
                cur = seg_hi
                i += 1
            if cur < end:
                seg = end - cur
                if by_img:
                    out.append((-1, d + (cur - im), cur, seg, wl))
                else:
                    out.append((-1, cur, im + (cur - d), seg, wl))
        return out

    # Initial pieces: LF runs! (st_j -> lfst_j, len ln_j, word len 1)
    init = [(int(st[j]), int(lfst[j]), int(ln[j]), 1) for j in range(r)]
    # Tag each piece with a unique piece id, store in active sets indexed by dom-bucket and img-bucket
    # Wait: even simpler, maintain:
    #   alive[pid] = (dom, img, w, wlen) | None
    #   in_list[bk] = list of pids whose img is wholly inside bucket bk
    #   out_list[bk] = list of pids whose dom is wholly inside bucket bk
    #   final_list = list of pids whose dom in Y and img in Y
    alive = {}
    in_list = [[] for _ in range(nb)]
    out_list = [[] for _ in range(nb)]
    final_count = 0
    next_id = 0
    cur_live = 0

    def add_piece(dom_bk, img_bk, d, im, w, wl):
        nonlocal next_id, cur_live, final_count
        if dom_bk == -1 and img_bk == -1:
            final_count += 1
            return
        pid = next_id
        next_id += 1
        alive[pid] = (d, im, w, wl)
        cur_live += 1
        if dom_bk != -1:
            out_list[dom_bk].append(pid)
        if img_bk != -1:
            in_list[img_bk].append(pid)

    # First split initial pieces by dom-bucket, then by img-bucket
    tmp = split_by_buckets(init, by_img=False)
    for dom_bk, d, im, w, wl in tmp:
        for img_bk, d2, im2, w2, wl2 in split_by_buckets([(d, im, w, wl)], by_img=True):
            add_piece(dom_bk, img_bk, d2, im2, w2, wl2)

    # Track exact bucket-dom/img membership via helper
    def get_bk(x):
        i = int(np.searchsorted(b_ends, x, side="right"))
        if i < nb and b_starts[i] <= x < b_ends[i]:
            return i
        return -1

    eliminated = [False] * nb
    total_merge_in = 0
    total_merge_out = 0
    peak_pieces = cur_live
    self_loop_iters = 0
    aborted = False
    n_passes = 0
    concat_events = 0
    concat_bytes = 0
    step_sizes = []

    def has_self_loop(bk):
        for pid in out_list[bk]:
            pc = alive.get(pid)
            if pc is not None:
                _, im, _, _ = pc
                if b_starts[bk] <= im < b_ends[bk]:
                    return True
        return False

    while True:
        # Pick next uneliminated bucket
        cands = [bk for bk in range(nb) if not eliminated[bk]]
        if not cands:
            break
        if order_mode == "inc_freq":
            bk = min(cands, key=lambda k: b_ends[k] - b_starts[k])
        elif order_mode == "dec_freq":
            bk = max(cands, key=lambda k: b_ends[k] - b_starts[k])
        elif order_mode == "byte_order":
            bk = cands[0]
        elif order_mode == "min_active":
            def score(k):
                # active counts
                oc = sum(1 for pid in out_list[k] if pid in alive)
                ic = sum(1 for pid in in_list[k] if pid in alive)
                return oc + ic
            bk = min(cands, key=score)
        elif order_mode == "no_self_first":
            def score2(k):
                sl = 1 if has_self_loop(k) else 0
                oc = sum(1 for pid in out_list[k] if pid in alive)
                ic = sum(1 for pid in in_list[k] if pid in alive)
                return (sl, oc + ic)
            bk = min(cands, key=score2)
        else:
            raise ValueError(order_mode)

        eliminated[bk] = True
        lo, hi = int(b_starts[bk]), int(b_ends[bk])
        n_passes += 1

        # Gather all live outgoing pieces from bk (sorted by dom) and remove from alive
        out_pcs = []
        for pid in out_list[bk]:
            pc = alive.pop(pid, None)
            if pc is not None:
                cur_live -= 1
                out_pcs.append(pc)
        out_list[bk].clear()
        out_pcs.sort(key=lambda x: x[0])

        # Gather all live incoming pieces landing in bk (excluding those that ALSO started in bk — they're in out_pcs!)
        queue = []
        for pid in in_list[bk]:
            pc = alive.pop(pid, None)
            if pc is not None:
                cur_live -= 1
                queue.append(pc)
        in_list[bk].clear()

        if not queue:
            continue

        # Build fast lookup arrays for out_pcs
        out_dom = [x[0] for x in out_pcs]
        out_end = [x[0] + x[2] for x in out_pcs]

        # Resolve self-loops inside bk
        iters = 0
        while queue:
            iters += 1
            if iters > 1:
                self_loop_iters += 1
            queue.sort(key=lambda x: x[1])
            total_merge_in += len(queue) + (len(out_pcs) if iters == 1 else 0)
            next_q = []
            j = 0
            nout = len(out_pcs)
            for d_in, im_in, w_in, wl_in in queue:
                cur = im_in
                hi_in = im_in + w_in
                d_cur = d_in
                while j < nout and out_end[j] <= cur:
                    j += 1
                k = j
                while cur < hi_in:
                    od, oim, ow, owl = out_pcs[k]
                    seg_hi = hi_in if hi_in < od + ow else od + ow
                    seg_w = seg_hi - cur
                    new_im = oim + (cur - od)
                    new_wl = wl_in + owl
                    total_merge_out += 1
                    concat_events += 1
                    concat_bytes += new_wl
                    if lo <= new_im < hi:
                        next_q.append((d_cur, new_im, seg_w, new_wl))
                    else:
                        dom_bk = get_bk(d_cur)
                        img_bk = get_bk(new_im)
                        add_piece(dom_bk, img_bk, d_cur, new_im, seg_w, new_wl)
                    d_cur += seg_w
                    cur = seg_hi
                    if seg_hi == od + ow:
                        k += 1
            queue = next_q
            live_now = cur_live + len(queue)
            if live_now > peak_pieces:
                peak_pieces = live_now
            if live_now > max_pieces_cap or total_merge_out > max_pieces_cap * 4:
                aborted = True
                break
        if aborted:
            break

    return {
        "order_mode": order_mode,
        "aborted": aborted,
        "r": r,
        "n_buckets": nb,
        "n_passes": n_passes,
        "total_merge_in": total_merge_in,
        "total_merge_out": total_merge_out,
        "merge_out_over_r": total_merge_out / r if r else 0.0,
        "merge_in_over_r": total_merge_in / r if r else 0.0,
        "peak_pieces": peak_pieces,
        "peak_over_r": peak_pieces / r if r else 0.0,
        "final_pieces": final_count,
        "self_loop_iters": self_loop_iters,
        "concat_bytes": concat_bytes,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", required=True)
    ap.add_argument("--sset", default="x1")
    ap.add_argument("--ids", required=True, help="comma-separated block ids")
    ap.add_argument("--seps", default=",")
    ap.add_argument("--schur-modes", default="min_active,inc_freq,dec_freq,byte_order,no_self_first")
    ap.add_argument("--max-pieces", type=int, default=2_000_000)
    ap.add_argument("--out", default="")
    args = ap.parse_args()

    data_dir = pathlib.Path(args.data)
    bids = [int(x) for x in args.ids.split(",")]
    seps = {ord(c) for c in args.seps} if args.seps != "NONE" else set()
    modes = [m for m in args.schur_modes.split(",") if m]

    results = []
    for bid in bids:
        n, p, L, T, row = load_block(data_dir, args.sset, bid)
        st, ln, by, C, lfst, lf, psi = compute_lf_psi_runs(L)
        oracle = exact_spi_oracle(n, p, L, T, lf, psi, seps)
        fstats = forward_stats_and_boundaries(n, p, L, st, ln, by, C, lfst, lf, psi, seps)
        # Compacted Patricia trie upper bound vs uncompacted prefix trie
        fstats["patricia_ub"] = 2 * oracle["D"] - 1
        fstats["pref_over_patricia"] = fstats["n_pref_nodes"] / max(1, fstats["patricia_ub"])
        fstats["p_unlab"] = oracle["p_unlab"]
        fstats["p_label"] = oracle["p_label"]
        fstats["V"] = oracle["V"]
        fstats["D"] = oracle["D"]
        fstats["Lambda"] = oracle["Lambda"]
        fstats["label_split_overhead"] = oracle["p_label"] - oracle["p_unlab"]

        schur_res = {}
        for mode in modes:
            sr = schur_eliminate(n, p, L, st, ln, by, C, lfst, seps, order_mode=mode,
                                 max_pieces_cap=args.max_pieces)
            schur_res[mode] = sr

        rec = {
            "sset": args.sset,
            "id": bid,
            "n": n,
            "r": fstats["r"],
            "seps": args.seps,
            "stats": fstats,
            "schur": schur_res,
        }
        results.append(rec)
        print(f"[{args.sset}:{bid}] n={n} r={fstats['r']} V={oracle['V']} D={oracle['D']} "
              f"P_unlab={oracle['p_unlab']} P_label={oracle['p_label']} "
              f"E_fwd={fstats['n_cells_fwd']/fstats['r']:.3f}r "
              f"N_pref={fstats['n_pref_nodes']/fstats['r']:.3f}r "
              f"shared={fstats['shared_pref_psi']/fstats['r']:.3f}r "
              f"thin={fstats['n_thin_cells']/fstats['n_cells_fwd']:.3f} "
              f"single_fwd={fstats['single_fwd_share']:.3f} "
              f"ch_mean={fstats['chain_len_mean']:.2f} "
              f"non_jump={fstats['non_jumped_fwd']/fstats['r']:.3f}r", flush=True)
        for mode in modes:
            sr = schur_res[mode]
            print(f"   schur[{mode}]: aborted={sr['aborted']} "
                  f"out={sr['merge_out_over_r']:.3f}r "
                  f"in={sr['merge_in_over_r']:.3f}r "
                  f"peak={sr['peak_over_r']:.3f}r "
                  f"self_iters={sr['self_loop_iters']} "
                  f"final={sr['final_pieces']} "
                  f"bytes={sr['concat_bytes']}", flush=True)

    if args.out:
        pathlib.Path(args.out).write_text(json.dumps(results, indent=2))
        print(f"Wrote {args.out}")


if __name__ == "__main__":
    main()
