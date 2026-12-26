#!/usr/bin/env python3
"""Exact structural census of separator-parse inverse BWT (SPI) on TRAIN blocks only.

Reads UC_DATA read-only (default /tmp/uc-work/data). Asserts ord < 117 (x1 TRAIN).
Never touches HELD blocks.
"""
from __future__ import annotations

import json
import os
import pathlib
import sys
from collections import Counter

import numpy as np

DATA = pathlib.Path(os.environ.get("UC_DATA", "/tmp/uc-work/data"))


def load_block(bid: int, sset: str = "x1"):
    if sset == "x1":
        assert bid < 117, f"Refusing HELD block {bid}"
    man_lines = (DATA / sset / "manifest.tsv").read_text().splitlines()
    head = man_lines[0].split("\t")
    meta = None
    for line in man_lines[1:]:
        row = dict(zip(head, map(int, line.split("\t"))))
        if row["ord"] == bid:
            meta = row
            break
    assert meta is not None, f"Block {bid} not found"
    n = meta["n"]
    p = meta["primary"]
    L = np.fromfile(DATA / sset / f"b{bid:04d}.L", dtype=np.uint8)
    T = np.fromfile(DATA / sset / f"b{bid:04d}.T", dtype=np.uint8)
    sa = np.fromfile(DATA / sset / f"b{bid:04d}.sa", dtype=np.uint32).astype(np.int64)
    assert len(L) == n and len(T) == n and len(sa) == n
    return n, p, meta["crc"], L, T, sa


def compute_runs(L: np.ndarray):
    n = len(L)
    head = np.ones(n, dtype=bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    return st, ln, L[st]


def compute_psi_lf(L: np.ndarray):
    n = len(L)
    psi = np.argsort(L, kind="stable").astype(np.int64)
    lf = np.empty(n, dtype=np.int64)
    lf[psi] = np.arange(n, dtype=np.int64)
    return psi, lf


def count_slope1_pieces(perm: np.ndarray) -> int:
    if len(perm) == 0:
        return 0
    return 1 + int(np.count_nonzero(perm[1:] != perm[:-1] + 1))


def count_runs_arr(arr: np.ndarray) -> int:
    if len(arr) == 0:
        return 0
    return 1 + int(np.count_nonzero(arr[1:] != arr[:-1]))


def analyze_separator_class(n, p, L, T, sa, psi, lf, sep_bytes: tuple[int, ...]):
    sep_mask_b = np.zeros(256, dtype=bool)
    for b in sep_bytes:
        sep_mask_b[b] = True

    st, ln, by = compute_runs(L)
    r = len(st)
    rid = np.repeat(np.arange(r, dtype=np.int64), ln)

    # X = {x : L[x] in C} U {p}
    X = sep_mask_b[L]
    X[p] = True
    xr = np.flatnonzero(X)
    V = len(xr)
    rank_X = np.full(n, -1, dtype=np.int64)
    rank_X[xr] = np.arange(V, dtype=np.int64)

    # Y = psi(X)
    yr_raw = psi[xr]
    Y = np.zeros(n, dtype=bool)
    Y[yr_raw] = True
    yr = np.flatnonzero(Y)
    assert len(yr) == V
    rank_Y = np.full(n, -1, dtype=np.int64)
    rank_Y[yr] = np.arange(V, dtype=np.int64)

    # Check whether psi restricted to X is order-preserving onto Y
    psi_on_X_ranks = rank_Y[psi[xr]]
    y_order_preserved_pieces = count_slope1_pieces(psi_on_X_ranks)
    # Also check Q' = pieces of L restricted to X (just L[xr] runs)
    p_Q_Lbytes = count_runs_arr(L[xr])

    # Tour order of X rows -> first-return map Psi_X on [0, V)
    t_X = sa[xr]
    ord_X = np.argsort(t_X, kind="stable")
    tour_rows = xr[ord_X]
    tour_t = t_X[ord_X]
    word_lens = np.diff(np.append(tour_t, n))
    # First-return target in X-rank space (cyclic wrap through p = tour_rows[0])
    tour_ranks = rank_X[tour_rows]
    psi_X = np.empty(V, dtype=np.int64)
    psi_X[tour_ranks] = np.roll(tour_ranks, -1)
    lf_X = np.empty(V, dtype=np.int64)
    lf_X[psi_X] = np.arange(V, dtype=np.int64)

    # Verify Psi_Y is conjugate to Psi_X
    psi_Y = rank_Y[psi[yr]]  # Wait: one step from Y is NOT first return; first return of Y:
    tour_Y_ranks = rank_Y[psi[tour_rows]]
    psi_Y_fr = np.empty(V, dtype=np.int64)
    psi_Y_fr[tour_Y_ranks] = np.roll(tour_Y_ranks, -1)

    p_psi_X = count_slope1_pieces(psi_X)
    p_lf_X = count_slope1_pieces(lf_X)
    p_psi_Y = count_slope1_pieces(psi_Y_fr)

    # Word strings & word-level BWT L_X
    # Word starting at X row x (tour index idx) has bytes T[tour_t[idx] : tour_t[idx] + word_lens[idx]]
    # Note: because T is circular and tour_t[0] == 0 (x_0 = p), last word ends at n.
    # For each X-rank q, find its word string (or hash/bytes)
    pos_of_rank = sa[xr]  # wait: sa[x] is time t in T
    wlen_of_rank = np.empty(V, dtype=np.int64)
    wlen_of_rank[tour_ranks] = word_lens

    # Assign canonical word IDs in lexicographic order (which equals X-rank order for prefix-free!)
    word_bytes_list = []
    # Deduplicate words by bytes using dict, but check if same word forms contiguous X-rank interval
    word_map = {}
    wid_of_rank = np.empty(V, dtype=np.int64)
    # Build bytes once from T
    T_bytes = T.tobytes()
    for q in range(V):
        s = int(pos_of_rank[q])
        wl = int(wlen_of_rank[q])
        w = T_bytes[s : s + wl]
        wid = word_map.get(w)
        if wid is None:
            wid = len(word_bytes_list)
            word_map[w] = wid
            word_bytes_list.append(w)
        wid_of_rank[q] = wid
    D = len(word_bytes_list)
    Lambda = sum(len(w) for w in word_bytes_list)
    word_contig_breaks = count_runs_arr(wid_of_rank)

    # Word-level BWT L_X[q] = word preceding X-rank q = wid_of_rank[lf_X[q]]
    L_X = wid_of_rank[lf_X]
    r_L_X = count_runs_arr(L_X)
    # Also check how many pieces Psi_X has if we split by (wid, slope+1)
    p_psi_X_typed = 1 + int(
        np.count_nonzero((psi_X[1:] != psi_X[:-1] + 1) | (wid_of_rank[1:] != wid_of_rank[:-1]))
    )
    # Check frequency-1 words (singletons)
    wcnt = np.bincount(wid_of_rank, minlength=D)
    singleton_D = int(np.count_nonzero(wcnt == 1))
    singleton_Lambda = sum(len(word_bytes_list[i]) for i in range(D) if wcnt[i] == 1)

    # Compute exact forward-cell decomposition over all n rows!
    # Every row y in [0, n) belongs to an excursion starting at some X row x at step k >= 0.
    # origin_rank[y] = rank_X(x); step[y] = k; psi_piece_id[y] = rid[psi[y]] (the L-run containing psi(y))
    # next_in_X[y] = X[psi[y]]
    t_all = sa  # time of row y in [0, n)
    # For each time t in [0, n), find its owning X tour index via searchsorted
    idx_of_t = np.searchsorted(tour_t, t_all, side="right") - 1
    assert np.all(idx_of_t >= 0)
    origin_rank = tour_ranks[idx_of_t]
    step = t_all - tour_t[idx_of_t]
    psi_dst = psi
    psi_piece = rid[psi_dst]  # L-run id containing psi(y)
    next_in_X = X[psi_dst]

    # Maximal psi-pieces alone (slope +1 on psi):
    p_psi = count_slope1_pieces(psi)
    # Check equality between p_psi and r (Wait: L-runs of psi)
    # Actually psi[y] is sorted by L[psi[y]] = F[y]! So consecutive y have same psi_piece iff rid[psi[y]] equal AND psi[y] == psi[y-1]+1
    # Since psi is stable sort of L, psi[y] == psi[y-1]+1 implies same L-byte and adjacent -> same L-run!
    p_psi_by_rid = count_runs_arr(psi_piece)
    # Also check how many L-runs are hit by step == 0 vs step > 0, and non-X L-runs
    is_sep_run = sep_mask_b[by]
    r_sep = int(is_sep_run.sum())
    r_nonsep = r - r_sep

    # Prefix equality test: two adjacent rows y-1 and y with equal step k share prefix iff
    # LCP(y-1, y) >= k + 1? Wait: T[t_all[y]..] starts with F[y] = T[t_all[y]].
    # In forward cell definition (W2 retained-set-frontier):
    # "equal step k (steps since origin X row); equal prefix (k bytes read since origin);
    #  consecutive origin X-ranks; same psi piece; same X-membership of psi(y)."
    # Notice: prefix of length k read since origin ends at row y (BEFORE F[y]), i.e.,
    # T[t-k : t] == T[t'-k : t']! Equivalently, in X-rank order?
    # Let's check using exact prefix hash via step-by-step forward BFS over row intervals!
    # Actually, simpler & exact: for each y, the prefix is defined inductively:
    # at step 0, pref_id = 0 for all X rows.
    # at step k -> k+1, pref_id[psi[y]] = hash(pref_id[y], F[y]) (exact integer rank!).
    # Because two rows y-1, y have same prefix iff they have same (pref_id_prev, F_prev) = same prefix ending at y!
    F = L[psi]  # F[y] = L[psi[y]]
    same_psi_piece = psi_piece[1:] == psi_piece[:-1]
    same_next_X = next_in_X[1:] == next_in_X[:-1]
    same_step = step[1:] == step[:-1]
    same_orig_contig = origin_rank[1:] == origin_rank[:-1] + 1

    # Exact forward cell breaks via induction on step (100% exact, no hash collision!)
    pref_id = np.full(n, -1, dtype=np.int64)
    # Current active frontier: arrays of (row, origin_rank, pref_id)
    cur_rows = xr.copy()
    cur_pref = np.zeros(V, dtype=np.int64)
    pref_id[cur_rows] = 0
    total_nodes = 1  # root empty prefix
    E_fwd_exact = 0
    E_lit = 0
    depth = 0
    depth_hist = []
    # Also count exact number of distinct (step, pref_id) = prefix-trie nodes (excluding root? check W1!)
    while len(cur_rows) > 0:
        # Sort? cur_rows are ALREADY in ascending row order!
        # Wait: when transitioning via psi, stable sort by F[y] keeps equal-(pref, F) order!
        # Wait: we compute the forward cells at this step BEFORE advancing!
        dst = psi[cur_rows]
        dst_rid = rid[dst]
        dst_is_X = X[dst]
        cur_F = F[cur_rows]
        # Advance cell break test among cur_rows (which are in ascending row order? Only if sorted!)
        # Note: in fact, two adjacent rows in [0, n) can only be in the same cell if they have same step,
        # so checking consecutive elements of cur_rows requires knowing if cur_rows[i] == cur_rows[i-1] + 1!
        adj = (cur_rows[1:] == cur_rows[:-1] + 1)
        same_p = (cur_pref[1:] == cur_pref[:-1])
        same_r = (dst_rid[1:] == dst_rid[:-1])
        same_nx = (dst_is_X[1:] == dst_is_X[:-1])
        # origin_rank[cur_rows]
        cur_orig = origin_rank[cur_rows]
        same_o = (cur_orig[1:] == cur_orig[:-1] + 1)
        brk = ~(adj & same_p & same_r & same_nx & same_o)
        n_cells = 1 + int(np.count_nonzero(brk))
        E_fwd_exact += n_cells
        if depth == 0:
            # E_lit: step-0 cells whose image lands in X
            # Count cells where dst_is_X is True
            cell_starts = np.concatenate(([0], np.flatnonzero(brk) + 1))
            E_lit = int(dst_is_X[cell_starts].sum())

        # Keep non-terminal rows and assign exact new prefix ids by (cur_pref, cur_F)
        cont = ~dst_is_X
        nxt_rows_unsorted = dst[cont]
        nxt_key1 = cur_pref[cont]
        nxt_key2 = cur_F[cont]
        if len(nxt_rows_unsorted) == 0:
            depth_hist.append((depth, len(cur_rows), n_cells, 0))
            break
        # Note: unique prefix ids = unique (prev_pref, byte_read = F[cur_row])
        # Pack into uint64 (prev_pref < n, byte < 256)
        keys = (nxt_key1 << 8) | nxt_key2
        # Sort by nxt_rows_unsorted to restore row order for next step
        o = np.argsort(nxt_rows_unsorted, kind="stable")
        nxt_rows = nxt_rows_unsorted[o]
        nxt_keys = keys[o]
        # Compress unique keys in this depth level
        _, inv = np.unique(nxt_keys, return_inverse=True)
        n_new_nodes = int(inv.max()) + 1 if len(inv) > 0 else 0
        total_nodes += n_new_nodes
        pref_id[nxt_rows] = total_nodes - n_new_nodes + inv
        depth_hist.append((depth, len(cur_rows), n_cells, n_new_nodes))
        cur_rows = nxt_rows
        cur_pref = inv
        depth += 1

    # Also compute exact refinement counts in row order!
    same_pref = pref_id[1:] == pref_id[:-1]
    c_psi = 1 + int(np.count_nonzero(~same_psi_piece))
    c_psi_nx = 1 + int(np.count_nonzero(~(same_psi_piece & same_next_X)))
    c_psi_step = 1 + int(np.count_nonzero(~(same_psi_piece & same_step)))
    c_psi_nx_step = 1 + int(np.count_nonzero(~(same_psi_piece & same_next_X & same_step)))
    c_psi_nx_step_pref = 1 + int(np.count_nonzero(~(same_psi_piece & same_next_X & same_step & same_pref)))
    c_all = 1 + int(np.count_nonzero(~(same_psi_piece & same_next_X & same_step & same_pref & same_orig_contig)))
    assert c_all == E_fwd_exact, f"Mismatch c_all={c_all} vs E_fwd_exact={E_fwd_exact}"

    # Check how many non-X L-runs are pure (only 1 cell lands in them!)
    # Count cells per psi_piece = dst_rid
    # Wait: every row y has (step, pref_id, origin_rank, next_in_X). Count row breaks where psi_piece doesn't change:
    same_any_cell = same_psi_piece & same_next_X & same_step & same_pref & same_orig_contig
    extra_breaks_in_piece = int(np.count_nonzero(same_psi_piece & ~same_any_cell))
    extra_by_nx = int(np.count_nonzero(same_psi_piece & ~same_next_X))
    extra_by_step_only = int(np.count_nonzero(same_psi_piece & same_next_X & ~same_step))
    extra_by_pref_only = int(np.count_nonzero(same_psi_piece & same_next_X & same_step & ~same_pref))
    extra_by_orig_only = int(np.count_nonzero(same_psi_piece & same_next_X & same_step & same_pref & ~same_orig_contig))

    # Count terminal prefix-trie nodes (distinct words) vs total nodes
    # Note: W1 counts prefix-trie nodes including non-empty prefixes that lead to terminal separator
    # Let's check psi^2 piece count and LF-run interval graph!
    # Also check how many L-runs have out-degree 1 in the F->L merge graph
    # Build the exact interval graph between L-runs and F-ordered L-runs
    # F-ordered L-runs: sort run indices by (byte, run_id)
    C_cnt = np.bincount(L, minlength=256)
    C_off = np.concatenate(([0], np.cumsum(C_cnt)))
    f_ord = np.argsort(by, kind="stable")
    # F-intervals of each L-run j (in F-order): [f_st[k], f_en[k]) maps via psi to L-run f_ord[k]
    f_ln = ln[f_ord]
    f_en = np.cumsum(f_ln)
    f_st = f_en - f_ln
    # L-intervals of each L-run i (in L-order): [st[i], st[i]+ln[i])
    l_st = st
    l_en = st + ln
    # Common refinement of L-intervals and F-intervals (two-pointer merge!)
    i_ptr = j_ptr = 0
    pos = 0
    n_merge_segs = 0
    l_out_deg = np.zeros(r, dtype=np.int64)
    l_in_deg = np.zeros(r, dtype=np.int64)
    while pos < n:
        nxt = min(int(l_en[i_ptr]), int(f_en[j_ptr]))
        n_merge_segs += 1
        l_out_deg[i_ptr] += 1  # L-run i overlaps F-piece f_ord[j_ptr] -> edge i -> f_ord[j_ptr]
        l_in_deg[f_ord[j_ptr]] += 1  # F-piece maps into L-run f_ord[j_ptr]
        pos = nxt
        if pos == l_en[i_ptr]:
            i_ptr += 1
        if pos == f_en[j_ptr]:
            j_ptr += 1

    # Pure L-run single-image (forward: psi of L-run's F-image? No: L-run i's rows lie inside 1 F-piece => l_out_deg[i] == 1!)
    non_x_runs = ~is_sep_run
    non_x_out1 = int(np.count_nonzero(non_x_runs & (l_out_deg == 1)))
    non_x_in1 = int(np.count_nonzero(non_x_runs & (l_in_deg == 1)))
    non_x_11 = int(np.count_nonzero(non_x_runs & (l_out_deg == 1) & (l_in_deg == 1)))

    # Compute exact psi^k piece counts for k = 1, 2, 4, 8
    pk = {}
    pk[1] = p_psi
    cur = psi
    for k in (2, 4, 8):
        cur = cur[cur]
        pk[k] = count_slope1_pieces(cur)

    # Also compute exact number of L-runs whose byte is non-sep AND l_in_deg > 1 vs l_out_deg > 1
    return {
        "n": n,
        "r": r,
        "r_sep": r_sep,
        "r_nonsep": r_nonsep,
        "p_psi": p_psi,
        "p_psi_by_rid": p_psi_by_rid,
        "n_merge_segs": n_merge_segs,
        "non_x_out1": non_x_out1,
        "non_x_in1": non_x_in1,
        "non_x_11": non_x_11,
        "V": V,
        "p_Q_Lbytes": p_Q_Lbytes,
        "y_order_preserved_pieces": y_order_preserved_pieces,
        "p_psi_X": p_psi_X,
        "p_lf_X": p_lf_X,
        "p_psi_Y": p_psi_Y,
        "r_L_X": r_L_X,
        "p_psi_X_typed": p_psi_X_typed,
        "D": D,
        "word_contig_breaks": word_contig_breaks,
        "Lambda": Lambda,
        "singleton_D": singleton_D,
        "singleton_Lambda": singleton_Lambda,
        "E_fwd": E_fwd_exact,
        "E_lit": E_lit,
        "E_ch": E_fwd_exact - E_lit,
        "nodes_incl_root": total_nodes,
        "max_depth": depth,
        "c_psi": c_psi,
        "c_psi_nx": c_psi_nx,
        "c_psi_step": c_psi_step,
        "c_psi_nx_step": c_psi_nx_step,
        "c_psi_nx_step_pref": c_psi_nx_step_pref,
        "extra_breaks_in_piece": extra_breaks_in_piece,
        "extra_by_nx": extra_by_nx,
        "extra_by_step_only": extra_by_step_only,
        "extra_by_pref_only": extra_by_pref_only,
        "extra_by_orig_only": extra_by_orig_only,
        "pk": pk,
    }


def main():
    bids = [int(a) for a in sys.argv[1:]] if len(sys.argv) > 1 else [0, 10, 20, 37, 50, 73, 90, 110]
    sep_classes = [
        (",", (ord(","),)),
        (":", (ord(":"),)),
        (",:", (ord(","), ord(":"))),
        ('"', (ord('"'),)),
    ]
    rows = []
    for bid in bids:
        n, p, crc, L, T, sa = load_block(bid)
        psi, lf = compute_psi_lf(L)
        for name, seps in sep_classes:
            res = analyze_separator_class(n, p, L, T, sa, psi, lf, seps)
            res["bid"] = bid
            res["sep"] = name
            rows.append(res)
            if name == ",":
                r = res["r"]
                print(
                    f"b{bid:03d} sep={name:2s} n={n} r={r} p_psi={res['p_psi']} mseg={res['n_merge_segs']} "
                    f"out1={res['non_x_out1']/r:.3f} in1={res['non_x_in1']/r:.3f} 11={res['non_x_11']/r:.3f} | "
                    f"V={res['V']} p_psi_X={res['p_psi_X']} r_L_X={res['r_L_X']} p_lf_X={res['p_lf_X']} "
                    f"p_psi_Y={res['p_psi_Y']} D={res['D']} wc={res['word_contig_breaks']} "
                    f"Lam={res['Lambda']} s1D={res['singleton_D']/res['D']:.3f} s1L={res['singleton_Lambda']/res['Lambda']:.3f} | "
                    f"E_fwd={res['E_fwd']/r:.3f}r E_lit={res['E_lit']/r:.3f}r nodes={res['nodes_incl_root']/r:.3f}r | "
                    f"breaks: nx={res['extra_by_nx']/r:.3f}r step={res['extra_by_step_only']/r:.3f}r "
                    f"pref={res['extra_by_pref_only']/r:.3f}r orig={res['extra_by_orig_only']/r:.3f}r | "
                    f"pk={ {k: round(v/r, 2) for k, v in res['pk'].items()} }"
                )
    out = pathlib.Path(__file__).resolve().parent.parent / "out" / "census_structure.json"
    out.write_text(json.dumps(rows, indent=2))
    print(f"Wrote {out} ({len(rows)} rows)")

    # Pooled summary per separator class
    print("\n=== POOLED SUMMARY ===")
    for name, _ in sep_classes:
        sub = [x for x in rows if x["sep"] == name]
        R = sum(x["r"] for x in sub)
        print(
            f"sep={name:2s}: "
            f"p_psi/r={sum(x['p_psi'] for x in sub)/R:.4f} "
            f"mseg/r={sum(x['n_merge_segs'] for x in sub)/R:.4f} "
            f"out1/r={sum(x['non_x_out1'] for x in sub)/R:.4f} "
            f"in1/r={sum(x['non_x_in1'] for x in sub)/R:.4f} "
            f"11/r={sum(x['non_x_11'] for x in sub)/R:.4f} "
            f"p_psi_X/r={sum(x['p_psi_X'] for x in sub)/R:.4f} "
            f"r_L_X/r={sum(x['r_L_X'] for x in sub)/R:.4f} "
            f"wc==D={all(x['word_contig_breaks'] == x['D'] for x in sub)} "
            f"p_psi_X==p_psi_Y={all(x['p_psi_X'] == x['p_psi_Y'] for x in sub)} "
            f"p_psi_X==r_L_X={sum(x['p_psi_X'] - x['r_L_X'] for x in sub)} "
            f"E_fwd/r={sum(x['E_fwd'] for x in sub)/R:.4f} "
            f"E_ch/r={sum(x['E_ch'] for x in sub)/R:.4f} "
            f"nodes/r={sum(x['nodes_incl_root'] for x in sub)/R:.4f} "
            f"[nx={sum(x['extra_by_nx'] for x in sub)/R:.4f} "
            f"step={sum(x['extra_by_step_only'] for x in sub)/R:.4f} "
            f"pref={sum(x['extra_by_pref_only'] for x in sub)/R:.4f} "
            f"orig={sum(x['extra_by_orig_only'] for x in sub)/R:.4f}] "
            f"Lam/r={sum(x['Lambda'] for x in sub)/R:.4f} "
            f"s1D={sum(x['singleton_D'] for x in sub)/sum(x['D'] for x in sub):.4f} "
            f"s1L={sum(x['singleton_Lambda'] for x in sub)/sum(x['Lambda'] for x in sub):.4f} "
            f"p_Q={sum(x['p_Q_Lbytes'] for x in sub)/len(sub):.2f} "
            f"pk/r={ {k: round(sum(x['pk'][k] for x in sub)/R, 3) for k in (1,2,4,8)} }"
        )


if __name__ == "__main__":
    main()
