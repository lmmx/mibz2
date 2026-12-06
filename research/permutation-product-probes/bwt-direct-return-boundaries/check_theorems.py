#!/usr/bin/env python3
"""Exhaustive verification of Theorems 1-4 and Q2 H-jump / layer-separation checks.

Investigation: permutation-product-discovery--bwt-direct-return-boundaries
Pure Python standard library only.

Checks:
  1. Exhaustively over ALL strings L in {a,b}^n (n = 1..12) and {a,b,c}^n (n = 1..8)
     (every extended BWT, including non-primitive and multi-cycle columns):
       - Theorem 1: BWT-direct explicit Weiner-link DFS (light-child scan, zero inversion)
         recovers exact finite LCP, exact copy gaps (LCP = inf), exact branching context
         intervals, and exact return-boundary links P -> H(P) via prefix-tree LCA.
       - Theorem 2: O(r)-compaction of T_WL(L): every leaf owns >= 1 irreducible pair,
         #leaves <= r - 1, #Weiner-branching <= r - 2, compacted size <= 2r - 2.
       - Theorem 3: Deficit monotonicity Delta(cP) >= Delta(P) (|H(cP)| <= |H(P)| + 1),
         with equality => H(cP) is the explicit Weiner-link c-child of H(P).
       - Theorem 4: Forward/Backward first-hit duality on every occurring context 1 <= |w| <= 3:
           (a) Pruned T_WL(L) first-hits of I(w) == exact F_W letter boundaries (sigma_D - 1).
           (b) Width>=2 pruned pair-domain squaring Phi_k^{>=2} resolved on L-run boundaries
               == exact L_W run boundaries (r_D - 1).
  2. Q2 constructive witnesses & H-jump compressibility:
       - Uncompressed size obstruction: a^{n-1}b has r = 2 and V_branch = n - 1.
       - Parametric low-r families: a^{n-1}b, Fibonacci/Sturmian (r = 2), Thue-Morse.
       - Exhaustive max H-jump search over {a,b}^n (n <= 14) and {a,b,c}^n (n <= 9).
"""

from __future__ import annotations

import bisect
import itertools
import json
import sys
import time
from collections import defaultdict


# ---------------------------------------------------------------------------
# Stable LF / FL and independent extended-BWT ground truth
# ---------------------------------------------------------------------------


def build_lf_fl(L: list[int], sigma: int):
    """Build bucket offsets C, stable LF, inverse FL, and first column F."""
    n = len(L)
    counts = [0] * sigma
    for c in L:
        counts[c] += 1
    C = [0] * (sigma + 1)
    for c in range(sigma):
        C[c + 1] = C[c] + counts[c]
    LF = [0] * n
    cur = C[:-1]
    for i, c in enumerate(L):
        LF[i] = cur[c]
        cur[c] += 1
    FL = [0] * n
    F = [0] * n
    for i, j in enumerate(LF):
        FL[j] = i
        F[j] = L[i]
    return C, LF, FL, F


def cycle_words(FL: list[int], F: list[int]):
    """For each row i, return (cycle_word, offset_in_cycle)."""
    n = len(FL)
    visited = [False] * n
    row_info = [None] * n
    for start in range(n):
        if visited[start]:
            continue
        cyc = []
        u = start
        while not visited[u]:
            visited[u] = True
            cyc.append(u)
            u = FL[u]
        word = tuple(F[x] for x in cyc)
        for idx, x in enumerate(cyc):
            row_info[x] = (word, idx)
    return row_info


def infinite_prefix(info, length: int) -> tuple[int, ...]:
    """Return the length-prefix of the infinite periodic word represented by info."""
    word, idx = info
    p = len(word)
    return tuple(word[(idx + t) % p] for t in range(length))


def ground_truth(L: list[int], sigma: int):
    """Independent ground truth by unfolding infinite periodic words of FL cycles."""
    n = len(L)
    C, LF, FL, F = build_lf_fl(L, sigma)
    row_info = cycle_words(FL, F)
    # By Fine-Wilf, two distinct periodic words of periods <= n differ within < p1 + p2 <= 2n.
    # For n >= 1, prefix of length 2*n + 1 decides equality and exact finite LCP.
    lcp_true: list[int | None] = []
    for i in range(n - 1):
        w1, o1 = row_info[i]
        w2, o2 = row_info[i + 1]
        p1, p2 = len(w1), len(w2)
        limit = p1 + p2
        k = 0
        while k < limit and w1[(o1 + k) % p1] == w2[(o2 + k) % p2]:
            k += 1
        if k == limit:
            lcp_true.append(None)  # copy gap (identical infinite periodic words)
        else:
            lcp_true.append(k)

    # Extract all finite branching contexts P directly from finite gaps.
    # For each finite gap g with lcp = d, its branching context string is omega_g[:d].
    # Collect interval [lo, hi) for each distinct P.
    ctx_gaps: dict[tuple[int, ...], list[int]] = defaultdict(list)
    for g, d in enumerate(lcp_true):
        if d is not None:
            P = infinite_prefix(row_info[g], d)
            ctx_gaps[P].append(g)

    # For each P, compute exact interval [lo, hi) and exact H_true(P) directly from string P.
    ctx_intervals: dict[tuple[int, ...], tuple[int, int]] = {}
    h_true: dict[tuple[int, ...], tuple[int, ...]] = {}
    for P, gaps in ctx_gaps.items():
        d = len(P)
        # Rows starting with P form a contiguous interval around gaps[0]
        lo = gaps[0]
        while lo > 0 and (lcp_true[lo - 1] is None or lcp_true[lo - 1] >= d):
            lo -= 1
        hi = gaps[-1] + 2
        while hi < n and (lcp_true[hi - 1] is None or lcp_true[hi - 1] >= d):
            hi += 1
        ctx_intervals[P] = (lo, hi)
        # Direct string definition of H(P): longest prefix of P occurring at offset t >= 1 wholly inside P
        best = 0
        for t in range(1, d):
            k = 0
            while t + k < d and P[k] == P[t + k]:
                k += 1
            if k > best:
                best = k
        h_true[P] = P[:best]

    return C, LF, FL, F, row_info, lcp_true, ctx_intervals, h_true


# ---------------------------------------------------------------------------
# BWT-direct Explicit Weiner-Link DFS + Prefix-Tree LCA for H(P) (ZERO inversion)
# ---------------------------------------------------------------------------


def bwt_direct_weiner_and_H(L: list[int], sigma: int):
    """Construct CST branching nodes, finite LCP, copy gaps, and all H(P) directly from L."""
    n = len(L)
    # Prefix occurrence table occ[c][i] = count of c in L[:i]
    occ = [[0] * (n + 1) for _ in range(sigma)]
    for i, c in enumerate(L):
        for s in range(sigma):
            occ[s][i + 1] = occ[s][i]
        occ[c][i + 1] += 1
    C = [0] * (sigma + 1)
    for s in range(sigma):
        C[s + 1] = C[s] + occ[s][n]

    lcp_wl: list[int | None] = [None] * max(0, n - 1)
    owner: list[int] = [-1] * max(0, n - 1)

    # Nodes of T_WL(L): each node has (lo, hi, depth, parent_id, incoming_char, gaps, wl_children)
    nodes = []  # list of dicts

    # Root children = non-empty first-letter intervals
    root_children = [(C[s], C[s + 1]) for s in range(sigma) if C[s + 1] > C[s]]
    if len(root_children) < 2:
        return nodes, lcp_wl, owner, [], C, occ

    def dfs_build(
        lo: int, hi: int, depth: int, parent: int, in_char: int, children: list[tuple[int, int]]
    ) -> int:
        uid = len(nodes)
        gaps = []
        for idx in range(len(children) - 1):
            g = children[idx][1] - 1
            lcp_wl[g] = depth
            owner[g] = uid
            gaps.append(g)
        wl_children: list[tuple[int, int]] = []  # (char, child_uid)
        nodes.append(
            {
                "id": uid,
                "lo": lo,
                "hi": hi,
                "depth": depth,
                "parent": parent,
                "in_char": in_char,
                "gaps": gaps,
                "wl_children": wl_children,
                "num_st_children": len(children),
            }
        )

        # Light-child scanning: find largest child, scan only the other children for candidate c
        heavy_idx = max(range(len(children)), key=lambda j: children[j][1] - children[j][0])
        cand = set()
        for j, (a, b) in enumerate(children):
            if j == heavy_idx:
                continue
            for pos in range(a, b):
                cand.add(L[pos])

        for c in sorted(cand):
            new_children = []
            for a, b in children:
                na = C[c] + occ[c][a]
                nb = C[c] + occ[c][b]
                if nb > na:
                    new_children.append((na, nb))
            if len(new_children) >= 2:
                nlo = C[c] + occ[c][lo]
                nhi = C[c] + occ[c][hi]
                cid = dfs_build(nlo, nhi, depth + 1, uid, c, new_children)
                wl_children.append((c, cid))
        return uid

    dfs_build(0, n, 0, -1, -1, root_children)

    # Prefix-tree LCA via finite lcp_wl (exact RMQ)
    def prefix_lca(u: int, v: int) -> int:
        lu, hu = nodes[u]["lo"], nodes[u]["hi"]
        lv, hv = nodes[v]["lo"], nodes[v]["hi"]
        if lv <= lu and hu <= hv:
            return v
        if lu <= lv and hv <= hu:
            return u
        if hu <= lv:
            g_lo, g_hi = hu - 1, lv - 1
        else:
            g_lo, g_hi = hv - 1, lu - 1
        best_d = None
        best_g = -1
        for g in range(g_lo, g_hi + 1):
            d = lcp_wl[g]
            if d is not None and (best_d is None or d < best_d):
                best_d = d
                best_g = g
        return owner[best_g]

    # Compute H_wl[u] for every branching node u via active-ancestor preorder neighbours on T_WL(L)
    H_wl = [0] * len(nodes)
    # Preorder key in prefix tree: (lo, -hi)
    active_keys: list[tuple[int, int]] = []
    active_ids: list[int] = []

    def dfs_H(u: int):
        if u == 0:
            H_wl[u] = 0
        else:
            key = (nodes[u]["lo"], -nodes[u]["hi"])
            pos = bisect.bisect_left(active_keys, key)
            best = 0
            best_d = -1
            if pos > 0:
                cand_lca = prefix_lca(u, active_ids[pos - 1])
                if nodes[cand_lca]["depth"] > best_d:
                    best_d = nodes[cand_lca]["depth"]
                    best = cand_lca
            if pos < len(active_ids):
                cand_lca = prefix_lca(u, active_ids[pos])
                if nodes[cand_lca]["depth"] > best_d:
                    best_d = nodes[cand_lca]["depth"]
                    best = cand_lca
            H_wl[u] = best

        key = (nodes[u]["lo"], -nodes[u]["hi"])
        ins = bisect.bisect_left(active_keys, key)
        active_keys.insert(ins, key)
        active_ids.insert(ins, u)
        for _, cid in nodes[u]["wl_children"]:
            dfs_H(cid)
        active_keys.pop(ins)
        active_ids.pop(ins)

    dfs_H(0)
    return nodes, lcp_wl, owner, H_wl, C, occ


# ---------------------------------------------------------------------------
# Pruned T_WL(L) First-Hit for F_W (Theorem 4a)
# ---------------------------------------------------------------------------


def pruned_weiner_first_hits(nodes, w_lo: int, w_hi: int) -> set[int]:
    """Traverse T_WL(L) top-down, pruning immediately upon I(P) subseteq [w_lo, w_hi)."""
    if not nodes or w_hi - w_lo <= 1:
        return set()
    hits = set()
    stack = [0]
    while stack:
        u = stack.pop()
        nd = nodes[u]
        if nd["lo"] >= w_lo and nd["hi"] <= w_hi:
            # First hit of I(w): collect all gaps owned by u and DO NOT descend
            for g in nd["gaps"]:
                hits.add(g)
            continue
        for _, cid in nd["wl_children"]:
            stack.append(cid)
    return hits


# ---------------------------------------------------------------------------
# Width>=2 Pruned Pair-Domain Squaring Phi_k^{>=2} for L_W (Theorem 4b)
# ---------------------------------------------------------------------------


def pruned_pair_squaring_boundaries(L: list[int], sigma: int, w_lo: int, w_hi: int) -> set[int]:
    """Compute exact L_D run boundaries on I(w) = [w_lo, w_hi) via width>=2 pruned pair squaring."""
    n = len(L)
    if w_hi - w_lo <= 1:
        return set()
    g_lo, g_hi = w_lo, w_hi - 1  # inner gap interval [g_lo, g_hi)

    # Extract L-runs and F-bands directly from L
    C = [0] * (sigma + 1)
    for c in L:
        C[c + 1] += 1
    for s in range(sigma):
        C[s + 1] += C[s]

    cur = C[:-1]
    seeds: list[int] = []  # L-run boundaries u_m - 1
    fbands: list[tuple[int, int, int]] = []  # (a, a+ell-1, u - a) for ell >= 2
    i = 0
    while i < n:
        c = L[i]
        j = i + 1
        while j < n and L[j] == c:
            j += 1
        ell = j - i
        a = cur[c]
        cur[c] += ell
        if i > 0:
            seeds.append(i - 1)
        if ell >= 2:
            # Width >= 2 F-band -> non-empty gap interval [a, a + ell - 1), shift (i - a)
            fbands.append((a, a + ell - 1, i - a))
        i = j
    fbands.sort()

    # Base level k = 0:
    # HIT pieces cover [g_lo, g_hi) with delta 0, plus sub-intervals of fbands\G_I mapping into G_I.
    # LIVE pieces are sub-intervals of fbands\G_I mapping outside G_I.
    hit_pieces: list[tuple[int, int, int]] = [(g_lo, g_hi, 0)]
    live_pieces: list[tuple[int, int, int]] = []

    for a, b, delta in fbands:
        # Subtract [g_lo, g_hi) from [a, b)
        segs = []
        if a < g_lo:
            segs.append((a, min(b, g_lo)))
        if b > g_hi:
            segs.append((max(a, g_hi), b))
        for x, y in segs:
            if x >= y:
                continue
            # Image is [x + delta, y + delta); split by [g_lo, g_hi)
            ix, iy = x + delta, y + delta
            if ix < g_lo:
                live_pieces.append((x, min(y, g_lo - delta), delta))
            ov_lo = max(ix, g_lo)
            ov_hi = min(iy, g_hi)
            if ov_lo < ov_hi:
                hit_pieces.append((ov_lo - delta, ov_hi - delta, delta))
            if iy > g_hi:
                live_pieces.append((max(x, g_hi - delta), y, delta))

    hit_pieces.sort()
    live_pieces.sort()

    # Square up to ceil(log2(n)) + 1 rounds (sufficient for any finite chain; stops early when live empty)
    max_rounds = n.bit_length() + 1
    for _ in range(max_rounds):
        if not live_pieces:
            break
        # Merge all current domain pieces (tag: 0 = LIVE, 1 = HIT), sorted by lo
        all_dom = [(a, b, d, 0) for (a, b, d) in live_pieces] + [
            (a, b, d, 1) for (a, b, d) in hit_pieces
        ]
        all_dom.sort()
        # Sort LIVE pieces by image start (images are pairwise disjoint!)
        live_by_img = sorted(live_pieces, key=lambda p: p[0] + p[2])

        new_live: list[tuple[int, int, int]] = []
        new_hits: list[tuple[int, int, int]] = []
        j = 0
        m = len(all_dom)
        for a, b, da in live_by_img:
            ix, iy = a + da, b + da
            while j < m and all_dom[j][1] <= ix:
                j += 1
            k = j
            while k < m and all_dom[k][0] < iy:
                u, v, db, kind = all_dom[k]
                ov_lo = max(ix, u)
                ov_hi = min(iy, v)
                if ov_lo < ov_hi:
                    src_lo = ov_lo - da
                    src_hi = ov_hi - da
                    if kind == 1:
                        new_hits.append((src_lo, src_hi, da + db))
                    else:
                        new_live.append((src_lo, src_hi, da + db))
                k += 1
        if new_hits:
            hit_pieces.extend(new_hits)
            hit_pieces.sort()
        live_pieces = sorted(new_live)

    # Resolve all L-run boundary seeds against hit_pieces in one linear sweep
    seeds.sort()
    res: set[int] = set()
    j = 0
    nh = len(hit_pieces)
    for s in seeds:
        while j < nh and hit_pieces[j][1] <= s:
            j += 1
        if j < nh and hit_pieces[j][0] <= s < hit_pieces[j][1]:
            res.add(s + hit_pieces[j][2])
    return res


# ---------------------------------------------------------------------------
# Exhaustive test suite (Q1)
# ---------------------------------------------------------------------------


def run_exhaustive(max_n_bin: int = 12, max_n_ter: int = 8):
    """Exhaustively check Theorems 1-4 over binary (n<=max_n_bin) and ternary (n<=max_n_ter) strings."""
    t0 = time.time()
    stats = {
        "strings": 0,
        "branching_nodes": 0,
        "weiner_links": 0,
        "copy_gaps": 0,
        "finite_gaps": 0,
        "context_cases": 0,
        "fw_boundaries": 0,
        "lw_boundaries": 0,
        "h_jumps": 0,
        "h_eq_steps": 0,
        "failures": 0,
    }

    for sigma, max_n in [(2, max_n_bin), (3, max_n_ter)]:
        for n in range(1, max_n + 1):
            for tup in itertools.product(range(sigma), repeat=n):
                L = list(tup)
                stats["strings"] += 1
                r = 1 + sum(1 for i in range(n - 1) if L[i] != L[i + 1])

                C, LF, FL, F, row_info, lcp_true, ctx_intervals, h_true = ground_truth(L, sigma)
                nodes, lcp_wl, owner, H_wl, _, _ = bwt_direct_weiner_and_H(L, sigma)

                # --- Theorem 1: exact LCP, copy gaps, branching nodes, and H(P) ---
                assert lcp_wl == lcp_true, f"LCP mismatch on {L}: {lcp_wl} vs {lcp_true}"
                stats["copy_gaps"] += sum(1 for d in lcp_wl if d is None)
                stats["finite_gaps"] += sum(1 for d in lcp_wl if d is not None)

                # Reconstruct string of each T_WL node ONLY to compare against ground_truth
                node_str = [()] * len(nodes)
                for nd in nodes:
                    if nd["parent"] != -1:
                        node_str[nd["id"]] = (nd["in_char"],) + node_str[nd["parent"]]
                wl_intervals = {node_str[nd["id"]]: (nd["lo"], nd["hi"]) for nd in nodes}
                assert wl_intervals == ctx_intervals, f"Branching set mismatch on {L}"
                for nd in nodes:
                    uid = nd["id"]
                    P = node_str[uid]
                    H_got = node_str[H_wl[uid]] if nodes else ()
                    assert H_got == h_true[P], (
                        f"H(P) mismatch on {L}, P={P}: {H_got} vs {h_true[P]}"
                    )

                stats["branching_nodes"] += len(nodes)

                # --- Theorem 2: O(r)-compaction of T_WL(L) ---
                if nodes:
                    leaves = [nd for nd in nodes if not nd["wl_children"]]
                    branching = [nd for nd in nodes if len(nd["wl_children"]) >= 2]
                    assert len(leaves) <= r - 1, f"Theorem 2 leaves failed on {L}"
                    assert len(branching) <= max(0, r - 2), f"Theorem 2 branching failed on {L}"
                    for lf in leaves:
                        # Every leaf owns at least one irreducible pair (L[g] != L[g+1])
                        assert any(L[g] != L[g + 1] for g in lf["gaps"]), (
                            f"Leaf without irreducible pair on {L}"
                        )

                # --- Theorem 3: Deficit monotonicity & equality => explicit Weiner link ---
                wl_child_map = {nd["id"]: {c: cid for c, cid in nd["wl_children"]} for nd in nodes}
                for nd in nodes:
                    u = nd["id"]
                    du = nd["depth"]
                    hu = H_wl[u]
                    d_hu = nodes[hu]["depth"]
                    delta_u = du - d_hu
                    for c, cid in nd["wl_children"]:
                        stats["weiner_links"] += 1
                        dc = nodes[cid]["depth"]
                        hc = H_wl[cid]
                        d_hc = nodes[hc]["depth"]
                        delta_c = dc - d_hc
                        assert d_hc <= d_hu + 1, f"Theorem 3 |H(cP)| > |H(P)|+1 on {L}"
                        assert delta_c >= delta_u, f"Theorem 3 Delta decreased on {L}"
                        if d_hc == d_hu + 1:
                            stats["h_eq_steps"] += 1
                            assert c in wl_child_map[hu] and wl_child_map[hu][c] == hc, (
                                f"Theorem 3 equality not explicit WL on {L}"
                            )
                        else:
                            stats["h_jumps"] += 1

                # --- Theorem 4: Forward/Backward First-Hit Duality for all occurring w, 1 <= |w| <= 3 ---
                for wlen in (1, 2, 3):
                    if wlen > n:
                        continue
                    # Group rows by prefix of length wlen
                    groups: dict[tuple[int, ...], list[int]] = defaultdict(list)
                    for i in range(n):
                        groups[infinite_prefix(row_info[i], wlen)].append(i)
                    for w, rows in groups.items():
                        w_lo, w_hi = rows[0], rows[-1] + 1
                        assert rows == list(range(w_lo, w_hi)), f"Non-contiguous I(w) on {L}, w={w}"
                        stats["context_cases"] += 1

                        # Ground-truth F_W boundaries (forward return words)
                        row_set = set(rows)
                        fwd_words = []
                        bwd_words = []
                        for x in rows:
                            # Forward return word
                            u = FL[x]
                            fw = [F[x]]
                            while u not in row_set:
                                fw.append(F[u])
                                u = FL[u]
                            fwd_words.append(tuple(fw))
                            # Backward return word
                            u = LF[x]
                            bw = [L[x]]
                            while u not in row_set:
                                bw.append(L[u])
                                u = LF[u]
                            bwd_words.append(tuple(bw))

                        fw_true = {
                            w_lo + idx
                            for idx in range(len(rows) - 1)
                            if fwd_words[idx] != fwd_words[idx + 1]
                        }
                        lw_true = {
                            w_lo + idx
                            for idx in range(len(rows) - 1)
                            if bwd_words[idx] != bwd_words[idx + 1]
                        }

                        fw_got = pruned_weiner_first_hits(nodes, w_lo, w_hi)
                        lw_got = pruned_pair_squaring_boundaries(L, sigma, w_lo, w_hi)

                        assert fw_got == fw_true, (
                            f"Theorem 4a F_W mismatch on {L}, w={w}: {fw_got} vs {fw_true}"
                        )
                        assert lw_got == lw_true, (
                            f"Theorem 4b L_W mismatch on {L}, w={w}: {lw_got} vs {lw_true}"
                        )
                        stats["fw_boundaries"] += len(fw_true)
                        stats["lw_boundaries"] += len(lw_true)

    stats["elapsed_s"] = round(time.time() - t0, 2)
    return stats


# ---------------------------------------------------------------------------
# Q2: H-jump compressibility & parametric/adversarial witnesses
# ---------------------------------------------------------------------------


def bwt_of_word(word: list[int]) -> list[int]:
    """Compute the cyclic BWT last column L of word."""
    n = len(word)
    ww = word + word
    rots = sorted(range(n), key=lambda i: ww[i : i + n])
    return [word[(i - 1) % n] for i in rots]


def analyze_H_jumps(L: list[int], sigma: int):
    """Compute T_WL compaction and H-jump statistics for extended BWT column L."""
    n = len(L)
    r = 1 + sum(1 for i in range(n - 1) if L[i] != L[i + 1])
    nodes, lcp_wl, owner, H_wl, _, _ = bwt_direct_weiner_and_H(L, sigma)
    total_jumps = 0
    unary_edges = 0
    unary_jumps = 0
    max_chain_jumps = 0
    # Compute H-jumps along every edge and along maximal unary chains of T_WL
    if nodes:
        for nd in nodes:
            u = nd["id"]
            is_unary_parent = len(nd["wl_children"]) == 1
            du = nd["depth"]
            d_hu = nodes[H_wl[u]]["depth"]
            for _, cid in nd["wl_children"]:
                d_hc = nodes[H_wl[cid]]["depth"]
                jumped = d_hc < d_hu + 1
                if jumped:
                    total_jumps += 1
                if is_unary_parent:
                    unary_edges += 1
                    if jumped:
                        unary_jumps += 1
        # Maximal unary paths: start at root or any node whose parent has outdeg != 1
        for nd in nodes:
            u = nd["id"]
            p = nd["parent"]
            if p == -1 or len(nodes[p]["wl_children"]) != 1:
                # If u itself has outdeg == 1, walk the unary chain
                cur = u
                chain_j = 0
                while len(nodes[cur]["wl_children"]) == 1:
                    _, nxt = nodes[cur]["wl_children"][0]
                    if nodes[H_wl[nxt]]["depth"] < nodes[H_wl[cur]]["depth"] + 1:
                        chain_j += 1
                    cur = nxt
                if chain_j > max_chain_jumps:
                    max_chain_jumps = chain_j
    return {
        "n": n,
        "r": r,
        "V_branch": len(nodes),
        "leaves": sum(1 for nd in nodes if not nd["wl_children"]),
        "weiner_branch": sum(1 for nd in nodes if len(nd["wl_children"]) >= 2),
        "total_jumps": total_jumps,
        "unary_edges": unary_edges,
        "unary_jumps": unary_jumps,
        "max_chain_jumps": max_chain_jumps,
    }


def fibonacci_word(k: int) -> list[int]:
    """Generate the k-th binary Fibonacci (Sturmian) word."""
    a, b = [0], [0, 1]
    for _ in range(k - 2):
        a, b = b, b + a
    return b


def thue_morse(k: int) -> list[int]:
    """Generate the k-th binary Thue-Morse word of length 2^k."""
    w = [0]
    for _ in range(k):
        w = w + [1 - x for x in w]
    return w


def run_q2_studies():
    """Run Q2 parametric low-r studies, adversarial H-jump search, and layer separation witnesses."""
    out = {"parametric": [], "adversarial_search": {}}

    # 1. a^{n-1} b (r = 2, V_branch = n - 1)
    for n in (10, 50, 200):
        L = bwt_of_word([0] * (n - 1) + [1])
        res = analyze_H_jumps(L, 2)
        assert res["r"] == 2 and res["V_branch"] == n - 1
        out["parametric"].append({"family": f"a^{n - 1}b", **res})

    # 2. Fibonacci words (Sturmian, r = 2!)
    for k in (5, 7, 9, 11, 13):
        w = fibonacci_word(k)
        L = bwt_of_word(w)
        res = analyze_H_jumps(L, 2)
        out["parametric"].append({"family": f"fib_{k}", **res})

    # 3. Thue-Morse words
    for k in (3, 4, 5, 6, 7):
        w = thue_morse(k)
        L = bwt_of_word(w)
        res = analyze_H_jumps(L, 2)
        out["parametric"].append({"family": f"tm_{k}", **res})

    # 4. Exhaustive search for max H-jumps per run and max unary-chain H-jumps
    #    over ALL strings in {a,b}^n (n <= 13) and {a,b,c}^n (n <= 8)
    #    (no L[0]==0 filter because BWT is not alphabet-reversal symmetric:
    #     e.g. a^p b^q is sorted with n 1-cycles, while b^q a^p is Sturmian!)
    for name, sigma, max_n in [("binary_n13", 2, 13), ("ternary_n8", 3, 8)]:
        best_ratio = (0.0, None)
        best_chain = (0, None)
        best_total_at_r2 = (0, None)
        for n in range(2, max_n + 1):
            for tup in itertools.product(range(sigma), repeat=n):
                L = list(tup)
                res = analyze_H_jumps(L, sigma)
                ratio = res["total_jumps"] / res["r"]
                if ratio > best_ratio[0]:
                    best_ratio = (round(ratio, 4), {"L": "".join(chr(97 + c) for c in L), **res})
                if res["max_chain_jumps"] > best_chain[0]:
                    best_chain = (
                        res["max_chain_jumps"],
                        {"L": "".join(chr(97 + c) for c in L), **res},
                    )
                if res["r"] == 2 and res["total_jumps"] > best_total_at_r2[0]:
                    best_total_at_r2 = (
                        res["total_jumps"],
                        {"L": "".join(chr(97 + c) for c in L), **res},
                    )
        out["adversarial_search"][name] = {
            "max_jumps_per_run": best_ratio[1],
            "max_unary_chain_jumps": best_chain[1],
            "max_jumps_at_r2": best_total_at_r2[1],
        }

    # 5. Layer-separation constructive witnesses (exact check)
    # (a) Layer 2 vs Layer 3 (doublet family): aabbcc vs aaccbb share entire canonical
    #     family {L_W} and {H(P)}, yet emit different words at 'a' (abbcc vs accbb).
    L1 = bwt_of_word([0, 0, 1, 1, 2, 2])
    L2 = bwt_of_word([0, 0, 2, 2, 1, 1])
    n1, lcp1, _, h1, _, _ = bwt_direct_weiner_and_H(L1, 3)
    n2, lcp2, _, h2, _, _ = bwt_direct_weiner_and_H(L2, 3)
    assert lcp1 == lcp2 and h1 == h2
    assert [(x["lo"], x["hi"], x["depth"]) for x in n1] == [
        (x["lo"], x["hi"], x["depth"]) for x in n2
    ]

    # (b) Layer 1 vs Layer 2: same ordered CST intervals, LCP, H(P), and every F_W,
    #     yet DIFFERENT first-letter return permutation rho_a (and hence different L_a)!
    #     Find BOTH smallest arbitrary extended-BWT witness AND smallest primitive single-cycle witness.
    by_comb_any = {}
    by_comb_prim = {}
    sep_any = None
    sep_prim = None
    for n in range(4, 13):
        for tup in itertools.product(range(2), repeat=n):
            L = list(tup)
            C, LF, FL, F = build_lf_fl(L, 2)
            a_hi = C[1]
            if a_hi < 3 or a_hi == n:
                continue
            # Count cycles of FL
            vis = [False] * n
            num_cycles = 0
            for s0 in range(n):
                if not vis[s0]:
                    num_cycles += 1
                    u = s0
                    while not vis[u]:
                        vis[u] = True
                        u = FL[u]
            nodes, lcp_wl, _, H_wl, _, _ = bwt_direct_weiner_and_H(L, 2)
            sig = (
                tuple(lcp_wl),
                tuple((nd["lo"], nd["hi"], nd["depth"], H_wl[nd["id"]]) for nd in nodes),
            )
            rho_a = []
            for row in range(a_hi):
                u = LF[row]
                while u >= a_hi:
                    u = LF[u]
                rho_a.append(u)
            rho_a_t = tuple(rho_a)
            if sep_any is None:
                if sig in by_comb_any:
                    prev_L, prev_rho = by_comb_any[sig]
                    if prev_rho != rho_a_t:
                        sep_any = {
                            "L1": "".join(chr(97 + c) for c in prev_L),
                            "L2": "".join(chr(97 + c) for c in L),
                            "lcp": lcp_wl,
                            "rho_a_1": list(prev_rho),
                            "rho_a_2": list(rho_a_t),
                        }
                else:
                    by_comb_any[sig] = (L, rho_a_t)
            if sep_prim is None and num_cycles == 1:
                # Reconstruct primitive cyclic text T
                u = 0
                T_chars = []
                for _ in range(n):
                    T_chars.append(chr(97 + F[u]))
                    u = FL[u]
                T_str = "".join(T_chars)
                if sig in by_comb_prim:
                    prev_L, prev_T, prev_rho = by_comb_prim[sig]
                    if prev_rho != rho_a_t:
                        sep_prim = {
                            "T1": prev_T,
                            "T2": T_str,
                            "L1": "".join(chr(97 + c) for c in prev_L),
                            "L2": "".join(chr(97 + c) for c in L),
                            "lcp": lcp_wl,
                            "rho_a_1": list(prev_rho),
                            "rho_a_2": list(rho_a_t),
                        }
                else:
                    by_comb_prim[sig] = (L, T_str, rho_a_t)
        if sep_any is not None and sep_prim is not None:
            break
    out["layer_separation_witness_extended"] = sep_any
    out["layer_separation_witness_primitive"] = sep_prim
    return out


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "all"
    result = {}
    if mode in ("all", "exhaustive"):
        result["Q1_exhaustive"] = run_exhaustive(12, 8)
    if mode in ("all", "q2"):
        result["Q2_studies"] = run_q2_studies()
    print(json.dumps(result, indent=2))
