"""SPI mathematical & algorithmic basis census (TRAIN only: x1 ord < 117).

Measures structural quantities NOT covered by W1/W2:
1. Exact Q' piece count (verifying Lean Theorem 3: 1 if L[p]=c, else <= 3).
2. Exact boundary-intersection refinement identity (verifying Lean Theorem 8).
3. Sufficient statistics without flat event dictionary:
   - r, max_r, fraction r <= 65536 (16-bit target_run feasibility)
   - V, p_self, D, Lambda (flat dict bytes), zlib(W) (LZ77/DEFLATE proxy)
   - Uncompacted vs compacted (Patricia) prefix & suffix trie node counts
   - Shannon entropy (bits/run) of target_run, delta target, and byte-local target
4. G_Psi run-graph topology:
   - out_deg==1, in_deg==1, unary (in==1 & out==1) shares
   - Contracted graph vertices, edges, chain lengths
5. Multi-step Psi^k (k=1,2,4,8,16) single-run survival & piece counts
6. 2-byte separator classes (on a 12-block TRAIN sample)
7. Generic non-JSON, binary, absent-sep, all-sep, periodic, and malformed adversarial tests
   (explicitly checking cycleLen vs psiCover guard separation).

Strictly read-only on UC_DATA; asserts ord < 117 (TRAIN only; never reads HELD).
"""
from __future__ import annotations

import argparse
import json
import math
import pathlib
import sys
import time
import zlib
from collections import Counter

import numpy as np


def load_block(data_dir: pathlib.Path, bid: int):
    L = np.fromfile(data_dir / f"b{bid:04d}.L", np.uint8)
    sa = np.fromfile(data_dir / f"b{bid:04d}.sa", np.uint32).astype(np.int64)
    T = np.fromfile(data_dir / f"b{bid:04d}.T", np.uint8)
    return L, sa, T


def load_manifest(data_dir: pathlib.Path):
    lines = (data_dir / "manifest.tsv").read_text().splitlines()
    head = lines[0].split("\t")
    out = {}
    for ln in lines[1:]:
        row = dict(zip(head, map(int, ln.split("\t"))))
        out[row["ord"]] = row
    return out


def compute_runs(L: np.ndarray):
    n = len(L)
    head = np.ones(n, dtype=bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    return st, ln, L[st]


def compute_psi_lf(L: np.ndarray):
    psi = np.argsort(L, kind="stable").astype(np.int64)
    lf = np.empty(len(L), dtype=np.int64)
    lf[psi] = np.arange(len(L), dtype=np.int64)
    return psi, lf


def q_prime_pieces(L: np.ndarray, p: int, c: int):
    """Exact Q' from X_L-rank to X_F-rank for single byte c."""
    n = len(L)
    mask = L == c
    mask[p] = True
    xl = np.flatnonzero(mask)
    psi, lf = compute_psi_lf(L)
    imgs = lf[xl]
    order = np.argsort(imgs, kind="mergesort")
    xf_rank = np.empty(len(xl), dtype=np.int64)
    xf_rank[order] = np.arange(len(xl), dtype=np.int64)
    if len(xf_rank) <= 1:
        pieces = len(xf_rank)
    else:
        pieces = 1 + int(np.sum(xf_rank[1:] != xf_rank[:-1] + 1))
    # Verify exact closed form
    a = int(np.searchsorted(xl, p))
    V = len(xl)
    r = np.arange(V, dtype=np.int64)
    lp = int(L[p])
    if lp == c:
        expected = r
    elif lp < c:
        expected = np.where(r < a, r + 1, np.where(r == a, 0, r))
    else:
        expected = np.where(r < a, r, np.where(r == a, V - 1, r - 1))
    assert np.array_equal(xf_rank, expected), f"Q' mismatch: lp={lp}, c={c}, a={a}, V={V}"
    return pieces, V


def shannon_bits(arr: np.ndarray) -> float:
    if len(arr) == 0:
        return 0.0
    _, counts = np.unique(arr, return_counts=True)
    probs = counts / counts.sum()
    return float(-np.sum(probs * np.log2(probs)))


def run_graph_stats(L: np.ndarray, st: np.ndarray, ln: np.ndarray, by: np.ndarray, psi: np.ndarray, lf: np.ndarray):
    n = len(L)
    r = len(st)
    rid = np.repeat(np.arange(r, dtype=np.int64), ln)

    # F-side intervals of each L-run j: [lf[st[j]], lf[st[j]] + ln[j])
    # Wait: on L-run j, LF translates [st[j], st[j]+ln[j]) contiguously onto [lf_st[j], lf_st[j]+ln[j])
    lf_st = lf[st]
    lf_en = lf_st + ln - 1
    # L-run-to-L-run edges under LF: run j's LF image covers L-runs [rid[lf_st[j]] .. rid[lf_en[j]]]
    in_first = rid[lf_st]
    in_last = rid[lf_en]
    lf_single = (in_first == in_last)

    # Psi-side: psi-piece j has domain [lf_st[j], lf_st[j]+ln[j]) in F, mapping to L-run j.
    # For run j in L (rows [st[j], st[j]+ln[j])), its Psi image is psi[st[j]..st[j]+ln[j]-1].
    # Since F is constant within F-buckets, psi is only guaranteed contiguous within one F-bucket!
    # So split L-runs at F-bucket boundaries for G_Psi edges, OR compute exact out_deg in G_Psi
    # where vertex = L-run j and edges go to L-runs intersecting psi([st[j], st[j]+ln[j])).
    # Actually W1 I4 defines a "psi piece" as the F-interval [lf_st[j], lf_st[j]+ln[j]) mapping into L-run j!
    # Wait: its image under psi is L-run j (always 1 L-run!). What W1 I4 meant by "psi piece single"
    # is: does the ENTIRE F-interval [lf_st[j], lf_st[j]+ln[j]) lie inside a single L-run?
    # Yes! That is EXACTLY `rid[lf_st[j]] == rid[lf_en[j]]`!
    # Let's check BOTH directions carefully:
    #   Graph G_fwd: vertices = L-runs (0..r-1). Vertex k (F-interval = psi-piece k) sends rows into
    #   L-run k. For forward DFS from F-interval [lf_st[j], lf_en[j]], its rows lie in L-runs
    #   [rid[lf_st[j]] .. rid[lf_en[j]]]! So vertex j -> children = {rid[lf_st[j]] .. rid[lf_en[j]]}!
    #   Therefore:
    #     out_deg(j) = rid[lf_en[j]] - rid[lf_st[j]] + 1  (== 1 iff lf_single[j]!)
    #     total edges in G_fwd = sum(out_deg)
    #     in_deg(k) = number of j whose [rid[lf_st[j]], rid[lf_en[j]]] contains k!
    out_deg = in_last - in_first + 1
    diff = np.zeros(r + 1, dtype=np.int64)
    np.add.at(diff, in_first, 1)
    np.add.at(diff, in_last + 1, -1)
    in_deg = np.cumsum(diff[:r])

    single_out = (out_deg == 1)
    single_in = (in_deg == 1)
    unary = single_out & single_in

    # Contract maximal unary (in==1 & out==1) paths in G_fwd.
    # For any node u (non-unary), walk along EACH outgoing edge into unary nodes.
    nxt = np.where(single_out, in_first, -1)
    non_unary = ~unary
    contracted_V = int(np.sum(non_unary))
    visited = np.zeros(r, dtype=np.uint8)
    chain_lens = []
    # Also count exact edges in the contracted graph
    contracted_E = 0
    for u in np.flatnonzero(non_unary):
        a = int(in_first[u])
        b = int(in_last[u])
        for v in range(a, b + 1):
            contracted_E += 1
            if unary[v] and not visited[v]:
                cl = 0
                cur = v
                while unary[cur] and not visited[cur]:
                    visited[cur] = 1
                    cl += 1
                    cur = int(nxt[cur])
                chain_lens.append(cl)
    # Any unvisited unary node belongs to a genuine pure unary cycle (in==1 & out==1 throughout)
    pure_cycles = 0
    pure_cycle_nodes = 0
    for u in np.flatnonzero(unary):
        if not visited[u]:
            pure_cycles += 1
            cur = int(u)
            cl = 0
            while not visited[cur]:
                visited[cur] = 1
                cl += 1
                cur = int(nxt[cur])
            pure_cycle_nodes += cl
            chain_lens.append(cl)

    # Multi-step LF^k single-run survival (k = 1, 2, 4, 8, 16, 32, 64)
    alive_step = {}
    cur_lo = lf_st.copy()
    cur_hi = lf_en.copy()
    alive = np.ones(r, dtype=bool)
    for step in range(1, 65):
        ok = alive & (rid[cur_lo] == rid[cur_hi])
        alive = ok
        if step in (1, 2, 4, 8, 16, 32, 64):
            alive_step[step] = float(np.mean(alive))
        cur_lo = np.where(alive, lf[cur_lo], 0)
        cur_hi = np.where(alive, lf[cur_hi], 0)

    # Entropy of target_run = in_first
    delta = (in_first - np.arange(r, dtype=np.int64)) % r
    target_byte = by[in_first]
    byte_local = np.empty(r, dtype=np.int64)
    for b in range(256):
        idx = np.flatnonzero(by == b)
        if len(idx) > 0:
            ranks = np.empty(r, dtype=np.int64)
            ranks[idx] = np.arange(len(idx), dtype=np.int64)
            mask = (target_byte == b)
            if np.any(mask):
                byte_local[mask] = ranks[in_first[mask]]

    len_bits = shannon_bits(ln)
    byte_bits = shannon_bits(by)
    target_bits = shannon_bits(in_first)
    delta_bits = shannon_bits(delta)
    blocal_bits = shannon_bits(byte_local)
    byte_counts = np.bincount(by, minlength=256)
    max_rb = int(byte_counts.max())

    # Exact open retained count uses ln <= 16 plus p
    return {
        "r": int(r),
        "r_le_65536": int(r <= 65536),
        "max_rb": max_rb,
        "edges_gfwd": int(np.sum(out_deg)),
        "edges_per_r": float(np.sum(out_deg) / r),
        "single_out_share": float(np.mean(single_out)),
        "single_in_share": float(np.mean(single_in)),
        "unary_share": float(np.mean(unary)),
        "contracted_V": contracted_V,
        "contracted_E": contracted_E,
        "contracted_V_per_r": float(contracted_V / r),
        "contracted_E_per_r": float(contracted_E / r),
        "pure_unary_cycles": pure_cycles,
        "pure_unary_cycle_nodes": pure_cycle_nodes,
        "mean_chain_len": float(np.mean(chain_lens)) if chain_lens else 0.0,
        "max_chain_len": int(np.max(chain_lens)) if chain_lens else 0,
        "psi_k_surv": alive_step,
        "bits_run_len": len_bits,
        "bits_run_byte": byte_bits,
        "bits_target": target_bits,
        "bits_delta": delta_bits,
        "bits_byte_local": blocal_bits,
    }


def trie_node_counts(words: list[bytes]) -> tuple[int, int, int, int]:
    """Exact uncompacted and compacted (Patricia) prefix & suffix trie node counts (excluding root)."""
    # Prefix trie via sorted adjacent LCP!
    sw = sorted(words)
    n_pre = len(sw[0]) if sw else 0
    # Internal branching nodes in compacted Patricia trie: distinct LCP values on active stack
    # Count exact branching nodes by tracking stack of branch depths
    stack = [0]
    pat_branch = 0
    for i in range(1, len(sw)):
        a, b = sw[i - 1], sw[i]
        m = min(len(a), len(b))
        lcp = 0
        while lcp < m and a[lcp] == b[lcp]:
            lcp += 1
        n_pre += len(b) - lcp
        # Pop strictly deeper nodes
        while stack[-1] > lcp:
            stack.pop()
        if stack[-1] < lcp:
            stack.append(lcp)
            pat_branch += 1
    n_pat_pre = len(sw) + pat_branch  # leaves + internal branching nodes

    # Suffix trie via reversed words
    rw = sorted(w[::-1] for w in words)
    n_suf = len(rw[0]) if rw else 0
    stack = [0]
    pat_branch_s = 0
    for i in range(1, len(rw)):
        a, b = rw[i - 1], rw[i]
        m = min(len(a), len(b))
        lcp = 0
        while lcp < m and a[lcp] == b[lcp]:
            lcp += 1
        n_suf += len(b) - lcp
        while stack[-1] > lcp:
            stack.pop()
        if stack[-1] < lcp:
            stack.append(lcp)
            pat_branch_s += 1
    n_pat_suf = len(rw) + pat_branch_s
    return n_pre, n_pat_pre, n_suf, n_pat_suf


def spi_word_and_refinement_stats(L: np.ndarray, p: int, T: np.ndarray, sa: np.ndarray, st: np.ndarray, ln: np.ndarray, sep_byte: int):
    """Exact word dictionary, trie counts, Q', refinement identity, and piece counts."""
    n = len(L)
    r = len(st)
    # Retained set X_L = {y | L[y] == sep_byte} U {p}
    # In text order T: L[y] == T[sa[y]-1 mod n], so y in X_L iff T[pos-1 mod n] == sep_byte or pos == 0.
    sep_pos = np.flatnonzero(T == sep_byte)
    # Positions starting right after sep_byte (plus 0)
    starts_mask = np.zeros(n, dtype=bool)
    starts_mask[0] = True
    if len(sep_pos) > 0:
        starts_mask[(sep_pos + 1) % n] = True
    starts = np.flatnonzero(starts_mask)
    V = len(starts)
    ends = np.append(starts[1:], n)
    Tb = T.tobytes()
    words_seq = [Tb[int(s):int(e)] for s, e in zip(starts, ends)]
    # Check cyclic wrap: if sep_byte not at T[-1], words_seq[0] is the wrap piece starting at p!
    uniq_words = list(dict.fromkeys(words_seq))
    D = len(uniq_words)
    lam = sum(len(w) for w in uniq_words)
    flat_dict = b"".join(sorted(uniq_words))
    zlib_dict = len(zlib.compress(flat_dict, level=6))

    n_pre, n_pat_pre, n_suf, n_pat_suf = trie_node_counts(uniq_words)

    # Exact fragment boundaries in row order (using sa oracle for exact census of N_frag & B_L ∩ B_frag!)
    # For each row y in [0, n), its fragment u(y) is T[sa[y] .. first sep_byte inclusive] (cyclic).
    # In row order, two adjacent rows share u(y) iff their distance to the next sep_byte (or n) is equal
    # AND their LCP >= that distance! (Since T is cyclic, compute exact dist to next sep_byte.)
    if len(sep_pos) == 0:
        n_frag = n
        shared_b = r - 1
        frag_cells = r
    else:
        # Next sep distance for each text position t (cyclic)
        next_sep_dist = np.empty(n, dtype=np.int64)
        # Double sep_pos for cyclic lookup
        sp2 = np.concatenate([sep_pos, sep_pos + n])
        # Vectorized via searchsorted
        pos = np.arange(n, dtype=np.int64)
        idx = np.searchsorted(sp2, pos, side="left")
        next_sep_dist = sp2[idx] - pos + 1  # inclusive of sep_byte
        # Exact fragment starts: compute sorted row order of fragment-terminated strings via LCP is exact
        # only when we have cyclic LCP. Let's compute cyclic lcp_row[y] from sa & T directly at boundaries
        # OR simply map each row to fragment boundary: row y starts a new fragment iff y == 0 or
        # next_sep_dist[sa[y]] != next_sep_dist[sa[y-1]] or first d bytes differ.
        d_row = next_sep_dist[sa]
        frag_heads = np.zeros(n, dtype=bool)
        frag_heads[0] = True
        diff_d = d_row[1:] != d_row[:-1]
        frag_heads[1:] |= diff_d
        # Where d is equal, compare substrings (fast Python check only where diff_d is False)
        same_idx = np.flatnonzero(~diff_d) + 1
        for y in same_idx:
            d = int(d_row[y])
            s1 = int(sa[y - 1])
            s2 = int(sa[y])
            # Check cyclic equality of length d
            if s1 + d <= n and s2 + d <= n:
                if Tb[s1:s1 + d] != Tb[s2:s2 + d]:
                    frag_heads[y] = True
            else:
                a = Tb[s1:] + Tb[:max(0, s1 + d - n)]
                b = Tb[s2:] + Tb[:max(0, s2 + d - n)]
                if a[:d] != b[:d]:
                    frag_heads[y] = True
        bp = set(int(x) for x in st[1:])  # interior L-run boundaries
        bq_arr = np.flatnonzero(frag_heads[1:]) + 1
        n_frag = len(bq_arr) + 1
        shared_b = sum(1 for x in bq_arr if int(x) in bp)
        frag_cells = r + n_frag - 1 - shared_b
        assert frag_cells >= max(r, n_frag)

    # Exact Psi_{X_L} pieces (in X_L-rank order)
    # Build inverse sa -> text pos -> word index
    word_of_pos = np.full(n, -1, dtype=np.int64)
    word_id_map = {w: i for i, w in enumerate(uniq_words)}
    w_ids = np.array([word_id_map[w] for w in words_seq], dtype=np.int64)
    word_of_pos[starts] = np.arange(V, dtype=np.int64)
    # Rows of X_L in row order
    xl_mask = (L == sep_byte)
    xl_mask[p] = True
    xl_rows = np.flatnonzero(xl_mask)
    xl_pos = sa[xl_rows]
    xl_widx = word_of_pos[xl_pos]
    assert np.all(xl_widx >= 0)
    # Map word index -> X_L rank
    widx_to_rank = np.empty(V, dtype=np.int64)
    widx_to_rank[xl_widx] = np.arange(V, dtype=np.int64)
    nxt_widx = (xl_widx + 1) % V
    img_rank = widx_to_rank[nxt_widx]
    wid_row = w_ids[xl_widx]
    if V <= 1:
        p_self = V
    else:
        brk = (img_rank[1:] != img_rank[:-1] + 1) | (wid_row[1:] != wid_row[:-1])
        p_self = 1 + int(np.sum(brk))

    # Also compute exact piece count WITHOUT merging same wordId (img-only pieces)
    if V <= 1:
        p_img_only = V
    else:
        p_img_only = 1 + int(np.sum(img_rank[1:] != img_rank[:-1] + 1))

    # Exact Q' piece count
    qp_pieces, qp_V = q_prime_pieces(L, p, sep_byte)
    assert qp_V == V

    # Word length stats
    wlens = np.array([len(w) for w in uniq_words], dtype=np.int64)
    long_gt16_share = float(np.mean(wlens[wid_row] > 16))
    long_gt64_share = float(np.mean(wlens[wid_row] > 64))

    return {
        "V": int(V),
        "p_self": int(p_self),
        "p_img_only": int(p_img_only),
        "D": int(D),
        "Lambda": int(lam),
        "zlib_dict": int(zlib_dict),
        "zlib_ratio": float(zlib_dict / lam) if lam else 0.0,
        "N_pre": int(n_pre),
        "N_pat_pre": int(n_pat_pre),
        "N_suf": int(n_suf),
        "N_pat_suf": int(n_pat_suf),
        "N_frag": int(n_frag),
        "shared_boundaries": int(shared_b),
        "shared_frac_of_r": float(shared_b / max(1, r - 1)),
        "frag_cells": int(frag_cells),
        "frag_cells_per_r": float(frag_cells / r),
        "q_prime_pieces": int(qp_pieces),
        "L_p_is_sep": int(L[p] == sep_byte),
        "long_gt16_visit_share": long_gt16_share,
        "long_gt64_visit_share": long_gt64_share,
    }


def two_byte_sep_stats(T: np.ndarray, sa: np.ndarray, sep2: bytes):
    """Exact SPI stats for a 2-byte separator pattern (e.g. b'\",', b'\":', b'\"}')."""
    n = len(T)
    Tb = T.tobytes()
    # Positions starting right after sep2 (plus 0)
    pos = []
    i = 0
    while True:
        j = Tb.find(sep2, i)
        if j == -1:
            break
        pos.append((j + len(sep2)) % n)
        i = j + 1
    starts_set = set(pos)
    starts_set.add(0)
    starts = np.array(sorted(starts_set), dtype=np.int64)
    V = len(starts)
    ends = np.append(starts[1:], n)
    words_seq = [Tb[int(s):int(e)] for s, e in zip(starts, ends)]
    uniq = list(dict.fromkeys(words_seq))
    D = len(uniq)
    lam = sum(len(w) for w in uniq)
    wid_map = {w: i for i, w in enumerate(uniq)}
    w_ids = np.array([wid_map[w] for w in words_seq], dtype=np.int64)
    # Row order of starts
    isa = np.empty(n, dtype=np.int64)
    isa[sa] = np.arange(n, dtype=np.int64)
    rows = isa[starts]
    ord_r = np.argsort(rows)
    widx_to_rank = np.empty(V, dtype=np.int64)
    widx_to_rank[ord_r] = np.arange(V, dtype=np.int64)
    nxt_widx = (ord_r + 1) % V
    img = widx_to_rank[nxt_widx]
    wid_r = w_ids[ord_r]
    p_self = 1 if V <= 1 else 1 + int(np.sum((img[1:] != img[:-1] + 1) | (wid_r[1:] != wid_r[:-1])))
    return {
        "sep2": sep2.decode("ascii"),
        "V": int(V),
        "p_self": int(p_self),
        "D": int(D),
        "Lambda": int(lam),
    }


def build_bwt_small(T: bytes):
    n = len(T)
    rots = sorted(range(n), key=lambda i: T[i:] + T[:i])
    L = np.array([T[(i - 1) % n] for i in rots], dtype=np.uint8)
    sa = np.array(rots, dtype=np.int64)
    p = rots.index(0)
    return L, sa, p, np.frombuffer(T, dtype=np.uint8)


def synthetic_suite():
    """Verify generic exact semantics on non-JSON, binary, absent-sep, periodic & malformed blocks."""
    results = []
    # 1. English-like prose (sep = ' ')
    prose = (b"the quick brown fox jumps over the lazy dog and the quick brown fox runs fast " * 20)[:-1] + b"."
    L, sa, p, T = build_bwt_small(prose)
    st, ln, by = compute_runs(L)
    s = spi_word_and_refinement_stats(L, p, T, sa, st, ln, ord(" "))
    results.append({"case": "english_prose_space", "n": len(T), "r": len(st), "V": s["V"],
                    "p_self": s["p_self"], "D": s["D"], "Lambda": s["Lambda"],
                    "q_prime_pieces": s["q_prime_pieces"], "frag_cells_per_r": round(s["frag_cells_per_r"], 3)})

    # 2. Binary protobuf-like (sep = 0x0A, containing 0x00 and 0xFF)
    rng = np.random.default_rng(42)
    chunks = [b"\x00\x01\xff" + bytes(rng.integers(0, 256, 12).tolist()) + b"\x0a" for _ in range(100)]
    proto = b"".join(chunks)[:-1] + b"\xfe"
    L, sa, p, T = build_bwt_small(proto)
    st, ln, by = compute_runs(L)
    s = spi_word_and_refinement_stats(L, p, T, sa, st, ln, 0x0A)
    results.append({"case": "binary_proto_0x0a", "n": len(T), "r": len(st), "V": s["V"],
                    "p_self": s["p_self"], "D": s["D"], "Lambda": s["Lambda"],
                    "q_prime_pieces": s["q_prime_pieces"], "frag_cells_per_r": round(s["frag_cells_per_r"], 3)})

    # 3. Absent separator (byte 0x7B never appears)
    s_abs = spi_word_and_refinement_stats(L, p, T, sa, st, ln, 0x7B)
    results.append({"case": "absent_sep_fallback", "n": len(T), "r": len(st), "V": s_abs["V"],
                    "p_self": s_abs["p_self"], "D": s_abs["D"], "Lambda": s_abs["Lambda"],
                    "q_prime_pieces": s_abs["q_prime_pieces"], "frag_cells_per_r": round(s_abs["frag_cells_per_r"], 3)})

    # 4. Uniform random binary (1024 B, sep = 0x2C)
    rnd = bytes(rng.integers(0, 256, 1024).tolist())
    L, sa, p, T = build_bwt_small(rnd)
    st, ln, by = compute_runs(L)
    s_rnd = spi_word_and_refinement_stats(L, p, T, sa, st, ln, 0x2C)
    results.append({"case": "uniform_random_1k", "n": len(T), "r": len(st), "V": s_rnd["V"],
                    "p_self": s_rnd["p_self"], "D": s_rnd["D"], "Lambda": s_rnd["Lambda"],
                    "q_prime_pieces": s_rnd["q_prime_pieces"], "frag_cells_per_r": round(s_rnd["frag_cells_per_r"], 3)})

    # 5. Adversarial comma-dense block (alternating a,b,a,c,...)
    adv = b"".join(bytes([97 + (i % 4), 44]) for i in range(400))[:-1] + b"z"
    L, sa, p, T = build_bwt_small(adv)
    st, ln, by = compute_runs(L)
    s_adv = spi_word_and_refinement_stats(L, p, T, sa, st, ln, 44)
    results.append({"case": "comma_dense_adv", "n": len(T), "r": len(st), "V": s_adv["V"],
                    "p_self": s_adv["p_self"], "D": s_adv["D"], "Lambda": s_adv["Lambda"],
                    "q_prime_pieces": s_adv["q_prime_pieces"], "frag_cells_per_r": round(s_adv["frag_cells_per_r"], 3)})

    # 6. Malformed multi-cycle check (hidden non-sep cycle & hidden sep cycle & all-sep)
    def check_cycles(L_arr, p_idx, c_byte):
        psi, lf = compute_psi_lf(L_arr)
        is_x = (L_arr == c_byte)
        is_x[p_idx] = True
        V = int(np.sum(is_x))
        cur = int(lf[p_idx])
        # Build X_F = lf(X_L)
        xf = set(int(lf[i]) for i in np.flatnonzero(is_x))
        visited_x = 0
        cover = 0
        start = cur
        for _ in range(len(L_arr) + 1):
            cur = int(psi[cur])
            cover += 1
            if cur in xf:
                visited_x += 1
            if cur == start:
                break
        return {"V": V, "cycle_len": visited_x, "psi_cover": cover, "n": len(L_arr),
                "rejected": (visited_x != V) or (cover != len(L_arr))}

    results.append({"case": "malformed_hidden_nonsep", **check_cycles(np.array([44, 97, 98, 97], np.uint8), 0, 44)})
    results.append({"case": "malformed_hidden_sep", **check_cycles(np.array([44, 44, 97], np.uint8), 0, 44)})
    results.append({"case": "all_sep_periodic", **check_cycles(np.array([44, 44, 44], np.uint8), 0, 44)})
    return results


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", type=pathlib.Path, default=pathlib.Path("/tmp/uc-work/data/x1"))
    ap.add_argument("--ids", type=int, nargs="*", default=None)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    args = ap.parse_args()

    t0 = time.time()
    man = load_manifest(args.data)
    bids = args.ids if args.ids else [i for i in sorted(man) if i < 117]
    for bid in bids:
        assert bid < 117, f"HELD block {bid} forbidden during design!"

    per_block = []
    sep2_rows = []
    qprime_hist = Counter()
    for idx, bid in enumerate(bids):
        m = man[bid]
        L, sa, T = load_block(args.data, bid)
        assert len(L) == m["n"]
        p = m["primary"]
        st, ln, by = compute_runs(L)
        psi, lf = compute_psi_lf(L)
        rg = run_graph_stats(L, st, ln, by, psi, lf)
        sp = spi_word_and_refinement_stats(L, p, T, sa, st, ln, ord(","))
        qprime_hist[sp["q_prime_pieces"]] += 1
        # Also verify Q' bound for ':' and '"'
        qp_col, _ = q_prime_pieces(L, p, ord(":"))
        qp_quo, _ = q_prime_pieces(L, p, ord('"'))
        assert qp_col <= 3 and qp_quo <= 3
        row = {"ord": bid, "n": m["n"], "m_open": int(np.sum(np.repeat(ln <= 16, ln)) | 0) + (0 if ln[np.searchsorted(st, p, side='right')-1] <= 16 else 1),
               "qp_colon": qp_col, "qp_quote": qp_quo, **rg, **sp}
        per_block.append(row)

        if idx < 12:
            for s2 in (b'",', b'":', b'"}', b'":{"'):
                sep2_rows.append({"ord": bid, "r": rg["r"], "m_open": row["m_open"], **two_byte_sep_stats(T, sa, s2)})

    # Aggregate pooled statistics
    tot_r = sum(x["r"] for x in per_block)
    tot_n = sum(x["n"] for x in per_block)
    tot_m = sum(x["m_open"] for x in per_block)
    tot_V = sum(x["V"] for x in per_block)
    tot_p = sum(x["p_self"] for x in per_block)
    tot_p_img = sum(x["p_img_only"] for x in per_block)
    tot_D = sum(x["D"] for x in per_block)
    tot_lam = sum(x["Lambda"] for x in per_block)
    tot_z = sum(x["zlib_dict"] for x in per_block)
    tot_pre = sum(x["N_pre"] for x in per_block)
    tot_pat_pre = sum(x["N_pat_pre"] for x in per_block)
    tot_suf = sum(x["N_suf"] for x in per_block)
    tot_pat_suf = sum(x["N_pat_suf"] for x in per_block)
    tot_frag = sum(x["N_frag"] for x in per_block)
    tot_sh = sum(x["shared_boundaries"] for x in per_block)
    tot_fc = sum(x["frag_cells"] for x in per_block)
    tot_cv = sum(x["contracted_V"] for x in per_block)
    tot_ce = sum(x["contracted_E"] for x in per_block)
    tot_edges = sum(x["edges_gfwd"] for x in per_block)

    def wmean(key):
        return sum(x[key] * x["r"] for x in per_block) / tot_r

    psi_k_pooled = {str(k): sum(x["psi_k_surv"][k] * x["r"] for x in per_block) / tot_r for k in (1, 2, 4, 8, 16, 32, 64)}

    sep2_agg = {}
    for s2 in ('",', '":', '"}', '":{"'):
        sub = [x for x in sep2_rows if x["sep2"] == s2]
        if sub:
            sm = sum(x["m_open"] for x in sub)
            sr = sum(x["r"] for x in sub)
            sep2_agg[s2] = {
                "blocks": len(sub),
                "V_per_m": sum(x["V"] for x in sub) / sm,
                "p_self_per_m": sum(x["p_self"] for x in sub) / sm,
                "D_per_blk": sum(x["D"] for x in sub) / len(sub),
                "Lambda_per_blk": sum(x["Lambda"] for x in sub) / len(sub),
                "Lambda_per_r": sum(x["Lambda"] for x in sub) / sr,
            }

    summary = {
        "blocks": len(per_block),
        "elapsed_s": round(time.time() - t0, 2),
        "tot_n": tot_n,
        "tot_m_open": tot_m,
        "tot_r": tot_r,
        "mean_r": tot_r / len(per_block),
        "max_r": max(x["r"] for x in per_block),
        "min_r": min(x["r"] for x in per_block),
        "frac_r_le_65536": sum(x["r_le_65536"] for x in per_block) / len(per_block),
        "max_rb_overall": max(x["max_rb"] for x in per_block),
        "V_per_m": tot_V / tot_m,
        "V_per_r": tot_V / tot_r,
        "p_self_per_m": tot_p / tot_m,
        "p_self_per_r": tot_p / tot_r,
        "p_img_only_per_r": tot_p_img / tot_r,
        "D_per_blk": tot_D / len(per_block),
        "Lambda_per_blk": tot_lam / len(per_block),
        "Lambda_per_r": tot_lam / tot_r,
        "zlib_dict_per_blk": tot_z / len(per_block),
        "zlib_ratio_pooled": tot_z / tot_lam,
        "N_pre_per_r": tot_pre / tot_r,
        "N_pat_pre_per_r": tot_pat_pre / tot_r,
        "N_pat_pre_per_D": tot_pat_pre / tot_D,
        "N_suf_per_r": tot_suf / tot_r,
        "N_pat_suf_per_r": tot_pat_suf / tot_r,
        "N_frag_per_r": tot_frag / tot_r,
        "shared_b_per_r": tot_sh / tot_r,
        "frag_cells_per_r": tot_fc / tot_r,
        "edges_gfwd_per_r": tot_edges / tot_r,
        "single_out_share": wmean("single_out_share"),
        "single_in_share": wmean("single_in_share"),
        "unary_share": wmean("unary_share"),
        "contracted_V_per_r": tot_cv / tot_r,
        "contracted_E_per_r": tot_ce / tot_r,
        "pure_unary_cycles_total": sum(x["pure_unary_cycles"] for x in per_block),
        "pure_unary_cycle_nodes_total": sum(x["pure_unary_cycle_nodes"] for x in per_block),
        "mean_chain_len": float(np.mean([x["mean_chain_len"] for x in per_block])),
        "max_chain_len": max(x["max_chain_len"] for x in per_block),
        "psi_k_survival": psi_k_pooled,
        "bits_run_len": wmean("bits_run_len"),
        "bits_run_byte": wmean("bits_run_byte"),
        "bits_target": wmean("bits_target"),
        "bits_delta": wmean("bits_delta"),
        "bits_byte_local": wmean("bits_byte_local"),
        "q_prime_comma_hist": dict(qprime_hist),
        "q_prime_max_seen": max(max(x["q_prime_pieces"], x["qp_colon"], x["qp_quote"]) for x in per_block),
        "long_gt16_visit_share": sum(x["long_gt16_visit_share"] * x["V"] for x in per_block) / tot_V,
        "long_gt64_visit_share": sum(x["long_gt64_visit_share"] * x["V"] for x in per_block) / tot_V,
        "sep2_sample12": sep2_agg,
        "synthetic_suite": synthetic_suite(),
    }

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps({"summary": summary, "blocks": per_block}, indent=2) + "\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
