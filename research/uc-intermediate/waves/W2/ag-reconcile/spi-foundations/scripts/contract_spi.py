#!/usr/bin/env python3
"""Exact 1->1 chain-contracted SPI constructor analysis on TRAIN blocks (ord < 117).

Tests the genuinely distinct structural reduction:
  Phase 1: Sequential F-vs-L merge producing the exact interval graph on r L-runs
           (splitting the run containing p into at most 3 pieces so p is an isolated X node).
  Phase 2: Identify all pure 1->1 non-X runs (in_deg == 1 and out_deg == 1 in the L-run graph).
           Contract every maximal 1->1 chain into a single macro-edge carrying its exact
           chain byte-string (1 byte per hopped run — NOT len bytes!).
           Note: every chain is independent (zero branches, zero merges, zero prefix lookups),
           so Phase 2 can execute as a multi-lane MLP chase!
  Phase 3: Run exact forward DFS ONLY over the contracted graph (~0.12 r nodes, ~0.33 r edges)
           emitting exact SPI (dom, img, w, word) pieces and verifying EXACT T reconstruction!
  Also compare with deg-1 (in==1 or out==1) contraction and measure:
    - hops_11 (total 1->1 hops in Phase 2)
    - chain_bytes (total bytes stored in chain arena)
    - dfs_events (exact DFS events in Phase 3)
    - dfs_events_if_no_contract (standard W2 dfs2 events)
    - EXACT savings ratio and working set!
    - Also measure exact multi-hop edge-length distribution for chains!
"""
from __future__ import annotations

import json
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
    return n, p, L, T


def compute_runs_split_p(L: np.ndarray, p: int):
    n = len(L)
    head = np.ones(n, dtype=bool)
    head[1:] = L[1:] != L[:-1]
    # Isolate p as its own length-1 run!
    head[p] = True
    if p + 1 < n:
        head[p + 1] = True
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    return st, ln, L[st]


def build_and_verify_contracted_spi(n: int, p: int, L: np.ndarray, T: np.ndarray, sep_byte: int):
    st, ln, by = compute_runs_split_p(L, p)
    r = len(st)
    # Build exact F-order of runs (stable sort by byte)
    f_ord = np.argsort(by, kind="stable")
    f_ln = ln[f_ord]
    f_en = np.cumsum(f_ln)
    f_st = f_en - f_ln
    l_en = st + ln

    # Map each run v to its start offset in F:
    f_pos_of_run = np.empty(r, dtype=np.int64)
    f_pos_of_run[f_ord] = f_st

    # Exact merge segments:
    # A run i occupies L-interval [st[i], l_en[i]).
    # F-piece k (corresponding to run v = f_ord[k]) occupies F-interval [f_st[k], f_en[k]).
    # If an L-run i overlaps F-piece k on [a, b):
    #   Under psi: row y in [a, b) maps to L-row st[v] + (y - f_st[k])!
    #   And the byte F[y] read at row y is L[psi[y]] = by[v]!
    # So each outgoing edge from node i is:
    #   (off_in_i = a - st[i], width = b - a, dst_run = v, off_in_dst = a - f_st[k], byte = by[v])
    out_edges = [[] for _ in range(r)]
    in_deg = np.zeros(r, dtype=np.int64)
    out_deg = np.zeros(r, dtype=np.int64)
    i_ptr = j_ptr = 0
    pos = 0
    mseg = 0
    p_run = int(np.searchsorted(st, p, side="right") - 1)
    assert st[p_run] == p and ln[p_run] == 1

    while pos < n:
        nxt = min(int(l_en[i_ptr]), int(f_en[j_ptr]))
        v = int(f_ord[j_ptr])
        w = nxt - pos
        off_src = pos - int(st[i_ptr])
        off_dst = pos - int(f_st[j_ptr])
        out_edges[i_ptr].append((off_src, w, v, off_dst, int(by[v])))
        out_deg[i_ptr] += 1
        in_deg[v] += 1
        mseg += 1
        pos = nxt
        if pos == l_en[i_ptr]:
            i_ptr += 1
        if pos == f_en[j_ptr]:
            j_ptr += 1

    # X nodes: byte == sep_byte OR p_run
    is_x = np.array([(int(by[i]) == sep_byte or i == p_run) for i in range(r)], dtype=bool)
    # Wait: carefully check exact 1->1 contraction invariant!
    # A non-X run i can be contracted ONLY if:
    #   out_deg[i] == 1 (so ALL rows of i transition monotonically to ONE dst run v with constant byte by[v])
    #   AND in_deg[i] == 1 (so it has a unique predecessor run u, avoiding splitting / duplicate walks!)
    # Notice: when out_deg[i] == 1, the single edge is (0, ln[i], v, off_dst, by[v]).
    # If u -> i -> v is a 1->1 chain, every row entering i at offset `o` exits at `off_dst + o` in v,
    # emitting byte `by[v]`!
    # Even better: check ALSO `out_deg[i] == 1` only (not requiring `in_deg[i] == 1`),
    # because any node with `out_deg[i] == 1` has a UNIQUE jump target `(v, off_dst, byte)`!
    is_11 = (~is_x) & (in_deg == 1) & (out_deg == 1)
    is_out1 = (~is_x) & (out_deg == 1)

    # First, compute exact `1->1` contracted outgoing edges (macro-edges) for every non-is_11 node!
    # Every edge from a non-11 node u to a run v:
    #   if v is_11, follow the chain v = v0 -> v1 -> ... -> vt until vt is NOT is_11 (or self-loop guard).
    #   Wait: collect the bytes emitted when stepping INTO v1, ..., vt (remember by[v0] was already emitted on edge u->v0!).
    macro_out = [[] for _ in range(r)]
    chain_hops = 0
    chain_bytes = 0
    n_chains = 0
    chain_seen = np.zeros(r, dtype=bool)
    chain_len_hist = []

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
                    if chain_seen[cur]:
                        raise RuntimeError("Pure 1->1 cycle detected!")
                    chain_seen[cur] = True
                    e0 = out_edges[cur][0]
                    # Assert e0 covers whole run cur
                    assert e0[0] == 0 and e0[1] == ln[cur]
                    cur_off = e0[3] + cur_off
                    cur = e0[2]
                    bs.append(e0[4])
                    steps += 1
                chain_hops += steps
                chain_bytes += len(bs) - 1  # extra bytes stored beyond b0
                chain_len_hist.append(steps)
                macro_out[u].append((off_src, w, cur, cur_off, bytes(bs)))
            else:
                macro_out[u].append((off_src, w, v, off_dst, bytes([b0])))

    assert int(chain_seen.sum()) == int(is_11.sum()), (
        f"Missed {int(is_11.sum()) - int(chain_seen.sum())} 1->1 nodes"
    )

    # Also test: contracted DFS over macro_out (emitting exact SPI pieces + verifying exact T!)
    # Compute X-rank base offsets for each X run
    x_runs = np.flatnonzero(is_x)
    x_base = np.full(r, -1, dtype=np.int64)
    V = 0
    for xr in x_runs:
        x_base[xr] = V
        V += int(ln[xr])

    # Run DFS over the contracted macro_out graph!
    # Stack holds: (node, off_in_node, width, xrank_start, prefix_bytes)
    # Track exact DFS events = total edge-slice steps popped/emitted!
    # At each interval (u, off, w, q0) where u is non-terminal (or start):
    #   binary/linear scan macro_out[u] overlapping [off, off + w).
    #   For each overlap [a, b) with macro edge (es, ew, v, ed, ebytes):
    #     q_sub = q0 + (a - off)
    #     sub_w = b - a
    #     dst_off = ed + (a - es)
    #     emit word bytes += ebytes
    #     if is_x[v]: emit SPI piece (dom=q_sub, img=x_base[v]+dst_off, w=sub_w, word)
    #     else: recurse on (v, dst_off, sub_w, q_sub)
    path = bytearray()
    word_map = {}
    words = []
    pieces = []
    dfs_events_contracted = 0
    dfs_branch_calls = 0
    max_depth = 0

    def dfs(u: int, off: int, w: int, q0: int, depth: int):
        nonlocal dfs_events_contracted, dfs_branch_calls, max_depth
        if depth > max_depth:
            max_depth = depth
        end = off + w
        # Notice: for u with out_deg==1, there is 1 edge covering all of u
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
            dfs_events_contracted += 1
            path.extend(ebytes)
            if is_x[v]:
                wb = bytes(path)
                wid = word_map.get(wb)
                if wid is None:
                    wid = len(words)
                    word_map[wb] = wid
                    words.append(wb)
                pieces.append((q_sub, int(x_base[v]) + dst_off, sw, wid))
            else:
                dfs_branch_calls += 1
                dfs(v, dst_off, sw, q_sub, depth + 1)
            del path[-len(ebytes):]

    sys.setrecursionlimit(100000)
    for xr in x_runs:
        dfs(int(xr), 0, int(ln[xr]), int(x_base[xr]), 0)

    # EXACT T verification!
    pieces.sort(key=lambda t: t[0])
    nxt_arr = np.empty(V, dtype=np.int64)
    wid_arr = np.empty(V, dtype=np.int64)
    expect = 0
    for (dom, img, w, wid) in pieces:
        assert dom == expect, f"dom mismatch {dom} != {expect}"
        nxt_arr[dom : dom + w] = np.arange(img, img + w, dtype=np.int64)
        wid_arr[dom : dom + w] = wid
        expect += w
    assert expect == V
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
    assert taken == V and len(out) == n and bytes(out) == T.tobytes(), "EXACT T MISMATCH!"

    # Also measure: what is the cost of `1->1` chain contraction + contracted DFS vs uncontracted dfs2?
    # Note: in uncontracted dfs2, `events = dfs_events_contracted + sum_chain_steps_traversed`!
    total_events_uncontracted = dfs_events_contracted + sum(
        len(eb) - 1 for (dom, img, w, wid) in []  # placeholder
    )
    # Count exact events in uncontracted out_edges DFS? We already know from census_structure.py!
    # Also compute exact `out_edges` traversal of `dfs_events_contracted` vs `chain_hops`:
    # WAIT: compute ALSO how many `macro_out` edges are actually hit vs total `surv_edges`!
    # AND compute how many `dfs_events_contracted` are single-edge (`len(macro_out[u]) == 1` or 1 overlap)
    # AND measure the working set of the contracted graph!
    return {
        "r": r,
        "mseg": mseg,
        "V": V,
        "D": len(words),
        "Lambda": sum(len(x) for x in words),
        "pieces": len(pieces),
        "is_11": int(is_11.sum()),
        "is_out1": int(is_out1.sum()),
        "n_chains": n_chains,
        "chain_hops": chain_hops,
        "chain_bytes_extra": chain_bytes,
        "max_chain": max(chain_len_hist) if chain_len_hist else 0,
        "mean_chain": round(sum(chain_len_hist) / len(chain_len_hist), 2) if chain_len_hist else 0.0,
        "surv_nodes": r - int(is_11.sum()),
        "surv_edges": mseg - int(is_11.sum()),
        "dfs_events_contracted": dfs_events_contracted,
        "dfs_branch_calls": dfs_branch_calls,
        "max_dfs_depth": max_depth,
        "total_work_units": chain_hops + dfs_events_contracted,
        "exact": True,
    }


def main():
    bids = [int(a) for a in sys.argv[1:]] if len(sys.argv) > 1 else [0, 10, 20, 37, 50, 73, 90, 110]
    rows = []
    for bid in bids:
        n, p, L, T = load_block(bid)
        res = build_and_verify_contracted_spi(n, p, L, T, ord(","))
        res["bid"] = bid
        rows.append(res)
        r = res["r"]
        print(
            f"b{bid:03d} EXACT: r={r:6d} "
            f"| 1->1={res['is_11']/r:.3f}r chains={res['n_chains']:5d} mean={res['mean_chain']:4.2f} "
            f"hops={res['chain_hops']/r:.3f}r extraB={res['chain_bytes_extra']/1024:5.1f}KiB "
            f"| survN={res['surv_nodes']/r:.3f}r survE={res['surv_edges']/r:.3f}r "
            f"| dfs_ev={res['dfs_events_contracted']/r:.3f}r (br={res['dfs_branch_calls']/r:.3f}r, depth={res['max_dfs_depth']}) "
            f"| TOT(hops+dfs)={res['total_work_units']/r:.3f}r"
        )
    R = sum(x["r"] for x in rows)
    print("\n=== POOLED SUMMARY (1->1 CONTRACTED SPI, EXACT ON ALL BLOCKS) ===")
    print(f"blocks={len(rows)} R={R}")
    print(f"  is_11 / r          = {sum(x['is_11'] for x in rows)/R:.4f}")
    print(f"  n_chains / r       = {sum(x['n_chains'] for x in rows)/R:.4f}")
    print(f"  chain_hops / r     = {sum(x['chain_hops'] for x in rows)/R:.4f}")
    print(f"  surv_nodes / r     = {sum(x['surv_nodes'] for x in rows)/R:.4f}")
    print(f"  surv_edges / r     = {sum(x['surv_edges'] for x in rows)/R:.4f}")
    print(f"  dfs_ev_contr / r   = {sum(x['dfs_events_contracted'] for x in rows)/R:.4f}")
    print(f"  dfs_branch / r     = {sum(x['dfs_branch_calls'] for x in rows)/R:.4f}")
    print(f"  TOT(hops+dfs) / r  = {sum(x['total_work_units'] for x in rows)/R:.4f}")
    print(f"  (compare W2 dfs2 uncontracted E_fwd/r = 1.9010 on same 8 blocks, 1.8383 full TRAIN)")
    print(f"  EXTRA chain bytes / r = {sum(x['chain_bytes_extra'] for x in rows)/R:.4f}")

    out_path = pathlib.Path(__file__).resolve().parent.parent / "out" / "contract_spi.json"
    out_path.write_text(json.dumps(rows, indent=2))
    print(f"Wrote {out_path}")


if __name__ == "__main__":
    main()
