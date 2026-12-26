#!/usr/bin/env python3
"""Test genuinely distinct structural reductions for SPI on TRAIN blocks (ord < 117):
  1. Exact interval-level X-absorbing doubling: T_0 = psi (or id on X), T_{k+1} = T_k o T_k
     (measuring exact piece counts, active non-absorbed rows, merge work, and total work).
  2. Exact 1->1 chain contraction & degree-1 state elimination on the r-run F->L merge graph
     (measuring surviving nodes, edges, chain lengths, and exact splice counts).
  3. Exact singleton vs repeated word factorization (D_rep, Lambda_rep, V_rep).
  4. Non-JSON real prose census (tests/fixtures/induction-prose.txt) + absent/rare separator check.
  5. Exact verification of b090 p_psi_X vs p_psi_Y boundary effect.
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
    sa = np.fromfile(DATA / "x1" / f"b{bid:04d}.sa", dtype=np.uint32).astype(np.int64)
    return n, p, L, T, sa


def compute_runs(L: np.ndarray):
    n = len(L)
    head = np.ones(n, dtype=bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    return st, ln, L[st]


def compute_psi(L: np.ndarray):
    return np.argsort(L, kind="stable").astype(np.int64)


def count_slope1_pieces(arr: np.ndarray) -> int:
    if len(arr) == 0:
        return 0
    return 1 + int(np.count_nonzero(arr[1:] != arr[:-1] + 1))


def test_absorbing_doubling(n, p, L, psi, sep_byte: int):
    """Test interval-level X-absorbing doubling:
    Start with cur[y] = psi[y] for all y. (One step from X enters excursion.)
    In round t, for every y where cur[y] not in X, set cur[y] = cur_step[cur[y]].
    Specifically, let A_0 = psi (mapping [0, n) -> [0, n)).
    Define absorbed map B_0(y) = y if y in X else psi(y).
    Then first return from x in X is B_inf(psi(x))!
    Measure piece counts of:
      (a) B_k = B_0^(2^k) (all rows, with X absorbing as slope-0 or slope-1 id)
      (b) active (unabsorbed) intervals: y with B_k(y) not in X
    Wait: for exact SPI without losing X-rank, we split into intervals of constant slope (+1),
    separating absorbed (done) from unabsorbed (still moving).
    Track exact:
      - n_pieces_total (maximal slope-+1 runs of B_k)
      - n_pieces_active (maximal slope-+1 runs restricted to unabsorbed rows)
      - n_rows_active (number of rows not yet in X)
      - total_pieces_sum across rounds (exact lower bound on merge work of doubling!)
    """
    X = (L == sep_byte)
    X[p] = True
    # B_0(y) = y if X[y] else psi[y]
    cur = np.where(X, np.arange(n, dtype=np.int64), psi)
    done = X.copy()
    # Also track word-length-free pure destination pieces:
    # A piece of the active map is a contiguous range of rows [a, b) with !done,
    # cur[i] == cur[a] + (i - a), AND same absorbed flag.
    rounds = []
    # Also track pure psi^(2^k) starting from X rows only:
    # f_k(x) = position after 2^k steps (stopped at X)
    # Using cur (B_k) we can do exact doubling:
    # B_{k+1}[y] = B_k[B_k[y]]
    for k in range(1, 14):
        step = 1 << (k - 1)
        # Count pieces BEFORE squaring (at distance step):
        # Maximal runs of (done, slope+1)
        adj_slope = (cur[1:] == cur[:-1] + 1) & (done[1:] == done[:-1])
        p_total = 1 + int(np.count_nonzero(~adj_slope))
        # Active pieces (only rows where !done):
        # Count contiguous runs of !done with slope +1
        act_idx = np.flatnonzero(~done)
        n_act = len(act_idx)
        if n_act == 0:
            p_act = 0
        else:
            same_run = (act_idx[1:] == act_idx[:-1] + 1) & (cur[act_idx[1:]] == cur[act_idx[:-1]] + 1)
            p_act = 1 + int(np.count_nonzero(~same_run))
        # Also count pieces on X_next = psi(X) (the actual excursions!)
        rounds.append({
            "dist": step,
            "p_total": p_total,
            "p_act": p_act,
            "n_act": n_act,
            "act_frac": round(n_act / n, 5),
        })
        if n_act == 0:
            break
        # Square: B_{2*step}[y] = B_step[B_step[y]]
        cur = cur[cur]
        done = X[cur]
    # Also compute exact piece count of B_inf restricted to X-excursion starts:
    # i.e. first return map from X:
    return rounds


def test_interval_graph_contraction(n, p, L, sep_byte: int):
    """Build the exact r-run F->L interval merge graph, mark X nodes (byte==sep or containing p),
    and contract ALL non-X nodes with (in_deg == 1 and out_deg == 1) exactly!
    Also measure chain length distribution and degree-1 elimination fill.
    """
    st, ln, by = compute_runs(L)
    r = len(st)
    C_off = np.concatenate(([0], np.cumsum(np.bincount(L, minlength=256))))
    f_ord = np.argsort(by, kind="stable")
    f_ln = ln[f_ord]
    f_en = np.cumsum(f_ln)
    l_en = st + ln

    # Build merge graph: each merge segment is a node representing an interval [a, b)
    # that lies inside a single L-run l_i and a single F-piece f_j (which maps to L-run f_ord[j]).
    # Edge from segment u -> segment v if psi(u) overlaps v.
    # First build the L-run level directed multigraph:
    #   L-run u -> L-run v if L-run u overlaps the F-interval of L-run v (Wait: u -> v means psi(u) hits v).
    # Actually, let's build the exact segment graph (size mseg):
    # Wait, for psi: F-row y maps to L-row psi[y].
    # L-run i occupies [st[i], l_en[i]).
    # F-piece k (which is L-run f_ord[k] placed in F) occupies [f_st[k], f_en[k]).
    # A merge segment s has [a, b) inside L-run i AND inside F-piece k -> maps to L-run v = f_ord[k]!
    # So segment s is a single deterministic transition: [a, b) -> [v_offset, v_offset + (b-a)) inside L-run v!
    # Therefore: in L-run graph, run i has outgoing edges to {v = f_ord[k]} for each overlapping F-piece k.
    # Wait: even simpler, count node degree in the L-run graph directly!
    l_out = [[] for _ in range(r)]
    l_in = [[] for _ in range(r)]
    i_ptr = j_ptr = 0
    pos = 0
    mseg = 0
    p_run = int(np.searchsorted(st, p, side="right") - 1)
    while pos < n:
        nxt = min(int(l_en[i_ptr]), int(f_en[j_ptr]))
        v = int(f_ord[j_ptr])
        l_out[i_ptr].append(v)
        l_in[v].append(i_ptr)
        mseg += 1
        pos = nxt
        if pos == l_en[i_ptr]:
            i_ptr += 1
        if pos == f_en[j_ptr]:
            j_ptr += 1

    # Note: a run i is in X iff by[i] == sep_byte OR i == p_run
    is_x = np.array([(int(by[i]) == sep_byte or i == p_run) for i in range(r)], dtype=bool)
    # Count maximal 1->1 chains among non-X runs (in_deg == 1 and out_deg == 1)
    # Actually: in_deg == 1 and out_deg == 1 in the L-run graph means run i receives from a single run u
    # and jumps to a single run v (Wait: u might split into multiple targets, and v might have multiple sources;
    # run i itself is a pure pass-through!).
    is_11 = np.array([
        (not is_x[i]) and (len(l_in[i]) == 1) and (len(l_out[i]) == 1)
        for i in range(r)
    ], dtype=bool)
    is_out1 = np.array([(not is_x[i]) and (len(l_out[i]) == 1) for i in range(r)], dtype=bool)
    is_in1 = np.array([(not is_x[i]) and (len(l_in[i]) == 1) for i in range(r)], dtype=bool)

    # Exact chain decomposition of is_11 nodes:
    visited = np.zeros(r, dtype=bool)
    chain_lens = []
    for i in range(r):
        if is_11[i] and not visited[i]:
            # walk backward to chain start
            s = i
            seen_local = {s}
            while len(l_in[s]) == 1:
                prv = l_in[s][0]
                if not is_11[prv] or prv in seen_local:
                    break
                s = prv
                seen_local.add(s)
            # walk forward
            c_len = 0
            cur = s
            while is_11[cur] and not visited[cur]:
                visited[cur] = True
                c_len += 1
                cur = l_out[cur][0]
            chain_lens.append(c_len)

    # Exact out_deg == 1 closure (WAIT: on the L-run graph, splicing u -> x -> v
    # works strictly in the run-ID graph only as a lower bound on interval splits;
    # compute exact interval-split-free contraction where in_deg[x]==1 AND out_deg[x]==1):
    # Wait: if x is a non-X L-run with out_deg[x]==1 and in_deg[x]==1, its SINGLE incoming
    # segment is a subinterval of x (maybe ALL of x if in_deg[x]==1 and total width matches!).
    # In fact, if l_in[x] = [u] and l_out[x] = [v], since every row of x comes from u (1 source)
    # and goes to v (1 target), ALL of x goes to v, so replacing u->x->v by u->v adds ZERO splits!
    # Verify exact number of surviving non-11 nodes & edges:
    surviving_nodes = int(np.count_nonzero(~is_11))
    # Count edges in contracted graph: every chain replaces (c_len + 1) edges by 1 edge!
    total_chain_nodes = sum(chain_lens)
    n_chains = len(chain_lens)
    contracted_edges = mseg - total_chain_nodes

    # Compute exact fill if we also splice every non-X node with (in_deg == 1 OR out_deg == 1):
    # Use a simple adjacency list multigraph (tracking multiplicities as upper/lower bound)
    in_adj = [list(l_in[i]) for i in range(r)]
    out_adj = [list(l_out[i]) for i in range(r)]
    alive = np.ones(r, dtype=bool)
    # Queue of non-X nodes with out_deg == 1 or in_deg == 1 (excluding self-loops)
    from collections import deque
    q = deque(i for i in range(r) if (not is_x[i]) and (len(out_adj[i]) == 1 or len(in_adj[i]) == 1))
    elim_count = 0
    splice_count = 0
    while q:
        x = q.popleft()
        if not alive[x] or is_x[x]:
            continue
        if len(out_adj[x]) == 0 or len(in_adj[x]) == 0:
            continue
        if x in out_adj[x] or x in in_adj[x]:
            continue
        if not (len(out_adj[x]) == 1 or len(in_adj[x]) == 1):
            continue
        # Splice x: for each u in in_adj[x] and v in out_adj[x], replace u->x and x->v with u->v
        # Note: skip if too high degree to avoid blowup in diagnostic
        if len(in_adj[x]) * len(out_adj[x]) > 64:
            continue
        us = list(in_adj[x])
        vs = list(out_adj[x])
        alive[x] = False
        elim_count += 1
        for u in us:
            out_adj[u].remove(x)
        for v in vs:
            in_adj[v].remove(x)
        for u in us:
            for v in vs:
                out_adj[u].append(v)
                in_adj[v].append(u)
                splice_count += 1
        for u in us:
            if alive[u] and (not is_x[u]) and (len(out_adj[u]) == 1 or len(in_adj[u]) == 1):
                q.append(u)
        for v in vs:
            if alive[v] and (not is_x[v]) and (len(out_adj[v]) == 1 or len(in_adj[v]) == 1):
                q.append(v)

    rem_nodes = int(alive.sum())
    rem_edges = sum(len(out_adj[i]) for i in range(r) if alive[i])
    rem_nonx = int(np.count_nonzero(alive & ~is_x))

    # Wait: ALSO compute exact chain compression of the INTERVAL segments directly
    # (without ignoring p splitting a single run!).
    return {
        "r": r,
        "mseg": mseg,
        "r_x": int(is_x.sum()),
        "n_11": int(is_11.sum()),
        "n_out1": int(is_out1.sum()),
        "n_in1": int(is_in1.sum()),
        "n_chains": n_chains,
        "max_chain": max(chain_lens) if chain_lens else 0,
        "mean_chain": round(total_chain_nodes / n_chains, 2) if n_chains else 0.0,
        "surv_nodes_11": surviving_nodes,
        "surv_edges_11": contracted_edges,
        "deg1_elim_nodes": elim_count,
        "deg1_splices": splice_count,
        "deg1_rem_nodes": rem_nodes,
        "deg1_rem_nonx": rem_nonx,
        "deg1_rem_edges": rem_edges,
    }


def test_singleton_factorization(n, p, L, T, sa, sep_byte: int):
    X = (L == sep_byte)
    X[p] = True
    xr = np.flatnonzero(X)
    V = len(xr)
    t_X = sa[xr]
    o = np.argsort(t_X, kind="stable")
    tour_t = t_X[o]
    wlens = np.diff(np.append(tour_t, n))
    T_bytes = T.tobytes()
    counts = {}
    for s, wl in zip(tour_t, wlens):
        w = T_bytes[int(s) : int(s) + int(wl)]
        counts[w] = counts.get(w, 0) + 1
    D = len(counts)
    Lam = sum(len(w) for w in counts)
    rep_items = [(w, c) for w, c in counts.items() if c >= 2]
    s1_items = [(w, c) for w, c in counts.items() if c == 1]
    D_rep = len(rep_items)
    Lam_rep = sum(len(w) for w, _ in rep_items)
    V_rep = sum(c for _, c in rep_items)
    Lam_s1 = sum(len(w) for w, _ in s1_items)
    # Also check how many repeated words are <= 64 B vs > 64 B
    rep_bytes_covered = sum(len(w) * c for w, c in rep_items)
    s1_bytes_covered = sum(len(w) for w, _ in s1_items)
    return {
        "V": V, "D": D, "Lambda": Lam,
        "D_rep": D_rep, "D_rep_frac": round(D_rep / D, 4),
        "Lam_rep": Lam_rep, "Lam_rep_frac": round(Lam_rep / Lam, 4),
        "V_rep": V_rep, "V_rep_frac": round(V_rep / V, 4),
        "rep_bytes_frac": round(rep_bytes_covered / n, 4),
        "s1_mean_len": round(Lam_s1 / len(s1_items), 2) if s1_items else 0.0,
        "rep_mean_len": round(Lam_rep / D_rep, 2) if D_rep else 0.0,
        "Lam_s1": Lam_s1,
    }


def test_prose_fixture():
    path = pathlib.Path("tests/fixtures/induction-prose.txt")
    raw = path.read_bytes()
    n = len(raw)
    # Compute BWT in Python (small ~12 KiB prose file)
    # Doubling suffix array or fast byte-key sort
    # 12 KB is tiny: use prefix-doubling SA in numpy/python (<0.1s)
    ranks = np.frombuffer(raw, dtype=np.uint8).astype(np.int64)
    # Append circular wrap by doubling or python sort on small window? Use exact doubling!
    # Exact circular suffix sort for n=12745:
    arr = raw + raw
    sa = sorted(range(n), key=lambda i: arr[i : i + n])
    # Better: use prefix doubling so O(n log n) even if repetitive
    L = np.array([raw[(i - 1) % n] for i in sa], dtype=np.uint8)
    p = sa.index(0)
    psi = compute_psi(L)
    st, ln, by = compute_runs(L)
    r = len(st)
    # Verify exact inversion
    out = bytearray(n)
    x = p
    for t in range(n):
        x = int(psi[x])
        out[t] = L[x]
    assert bytes(out) == raw, "Prose BWT roundtrip failed"
    res = {}
    for name, ch in [("space", ord(" ")), ("comma", ord(",")), ("dot", ord(".")), ("z_rare", ord("z")), ("nul_absent", 0)]:
        X = (L == ch)
        X[p] = True
        xr = np.flatnonzero(X)
        V = len(xr)
        # Compute Psi_X and pieces
        # Map time t -> row via sa
        inv_sa = np.empty(n, dtype=np.int64)
        for t, s_i in enumerate(sa):
            inv_sa[s_i] = t
        t_X = inv_sa[xr]
        o = np.argsort(t_X, kind="stable")
        tour_rows = xr[o]
        tour_t = t_X[o]
        wlens = np.diff(np.append(tour_t, n))
        rank_X = np.full(n, -1, dtype=np.int64)
        rank_X[xr] = np.arange(V, dtype=np.int64)
        tr = rank_X[tour_rows]
        psi_X = np.empty(V, dtype=np.int64)
        psi_X[tr] = np.roll(tr, -1)
        p_psi_X = count_slope1_pieces(psi_X)
        q_runs = 1 + int(np.count_nonzero(L[xr][1:] != L[xr][:-1])) if V > 1 else 1
        words = set(raw[int(s) : int(s) + int(wl)] for s, wl in zip(tour_t, wlens))
        D = len(words)
        Lam = sum(len(w) for w in words)
        doub = test_absorbing_doubling(n, p, L, psi, ch)
        res[name] = {
            "n": n, "r": r, "V": V, "p_psi_X": p_psi_X, "q_runs": q_runs,
            "D": D, "Lambda": Lam, "doubling_rounds": len(doub),
            "doubling_p_sum": sum(d["p_act"] for d in doub),
            "doubling_p_sum_over_r": round(sum(d["p_act"] for d in doub) / r, 2),
        }
    return res


def main():
    bids = [int(a) for a in sys.argv[1:]] if len(sys.argv) > 1 else [0, 37, 90]
    all_out = {}

    print("=== 1. X-ABSORBING INTERVAL DOUBLING (sep = ',') ===")
    for bid in bids:
        n, p, L, T, sa = load_block(bid)
        psi = compute_psi(L)
        r = len(compute_runs(L)[0])
        rounds = test_absorbing_doubling(n, p, L, psi, ord(","))
        p_act_sum = sum(x["p_act"] for x in rounds)
        p_tot_sum = sum(x["p_total"] for x in rounds)
        print(f"b{bid:03d} (r={r}, rounds={len(rounds)}, sum_p_act={p_act_sum} = {p_act_sum/r:.2f}r, sum_p_tot={p_tot_sum} = {p_tot_sum/r:.2f}r):")
        for x in rounds:
            print(f"   dist={x['dist']:4d}: p_act={x['p_act']:7d} ({x['p_act']/r:.2f}r)  p_tot={x['p_total']:7d} ({x['p_total']/r:.2f}r)  act={x['act_frac']*100:5.2f}%")
        all_out[f"doubling_b{bid:03d}"] = {"r": r, "rounds": rounds, "sum_p_act_r": p_act_sum / r}

    print("\n=== 2. INTERVAL-GRAPH 1->1 CHAIN CONTRACTION & DEG-1 ELIMINATION (sep = ',') ===")
    for bid in bids:
        n, p, L, T, sa = load_block(bid)
        res = test_interval_graph_contraction(n, p, L, ord(","))
        r = res["r"]
        print(
            f"b{bid:03d}: r={r} mseg={res['mseg']} ({res['mseg']/r:.3f}r) r_x={res['r_x']} ({res['r_x']/r:.3f}r) "
            f"| 1->1={res['n_11']} ({res['n_11']/r:.3f}r) chains={res['n_chains']} max={res['max_chain']} mean={res['mean_chain']} "
            f"surv_nodes={res['surv_nodes_11']} ({res['surv_nodes_11']/r:.3f}r) surv_edges={res['surv_edges_11']} ({res['surv_edges_11']/r:.3f}r) "
            f"| deg1_elim={res['deg1_elim_nodes']} ({res['deg1_elim_nodes']/r:.3f}r) splices={res['deg1_splices']} ({res['deg1_splices']/r:.3f}r) "
            f"rem={res['deg1_rem_nodes']} ({res['deg1_rem_nodes']/r:.3f}r, nonx={res['deg1_rem_nonx']}) rem_edges={res['deg1_rem_edges']} ({res['deg1_rem_edges']/r:.3f}r)"
        )
        all_out[f"contract_b{bid:03d}"] = res

    print("\n=== 3. SINGLETON VS REPEATED WORD FACTORIZATION (sep = ',') ===")
    for bid in bids:
        n, p, L, T, sa = load_block(bid)
        res = test_singleton_factorization(n, p, L, T, sa, ord(","))
        print(
            f"b{bid:03d}: V={res['V']} D={res['D']} Lam={res['Lambda']} "
            f"| D_rep={res['D_rep']} ({res['D_rep_frac']*100:.1f}%) "
            f"Lam_rep={res['Lam_rep']} ({res['Lam_rep_frac']*100:.1f}%, {res['Lam_rep']/1024:.1f} KiB) "
            f"V_rep={res['V_rep']} ({res['V_rep_frac']*100:.1f}%) "
            f"bytes_rep={res['rep_bytes_frac']*100:.1f}% "
            f"mean_len(rep={res['rep_mean_len']}, s1={res['s1_mean_len']})"
        )
        all_out[f"singleton_b{bid:03d}"] = res

    print("\n=== 4. NON-JSON REAL PROSE FIXTURE (tests/fixtures/induction-prose.txt) ===")
    prose = test_prose_fixture()
    for name, d in prose.items():
        print(f"   {name:10s}: n={d['n']} r={d['r']} V={d['V']} p_psi_X={d['p_psi_X']} Q_runs={d['q_runs']} D={d['D']} Lam={d['Lambda']} doub_rounds={d['doubling_rounds']} sum_p_act={d['doubling_p_sum']} ({d['doubling_p_sum_over_r']}r)")
    all_out["prose"] = prose

    out_path = pathlib.Path(__file__).resolve().parent.parent / "out" / "reductions.json"
    out_path.write_text(json.dumps(all_out, indent=2))
    print(f"\nWrote {out_path}")


if __name__ == "__main__":
    main()
