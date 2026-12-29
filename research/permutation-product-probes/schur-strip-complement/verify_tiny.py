#!/usr/bin/env python3
"""Exhaustive small-block verification of Open WordIET vs Schur-T WordIET.

Verifies the exact identity:
  Psi_S = Psi_SS ⊔ (Psi_TS ∘ Psi_TT* ∘ Psi_ST)
and checks that deleting S_lit = [n] \\ (T ∪ LF(T)) from Open's auxiliary WordIET
gives the exact same non-literal map A -> T_out -> B and exact return words!
"""

import random
from dataclasses import dataclass
from typing import List, Tuple, Dict, Optional


@dataclass
class Node:
    width: int
    word: Tuple[int, ...]  # tuple of byte values


def bwt_from_text(text: bytes) -> Tuple[List[int], int]:
    """Return (L, orig_ptr) for cyclic rotations of text."""
    n = len(text)
    rots = [(text[i:] + text[:i], i) for i in range(n)]
    rots.sort(key=lambda x: x[0])
    L = [rot[(n - 1)] for rot, _ in rots]
    orig = next(i for i, (_, start) in enumerate(rots) if start == 0)
    return L, orig


def build_lf_psi(L: List[int]) -> Tuple[List[int], List[int], List[int]]:
    """Return (F, LF, Psi) for column L."""
    n = len(L)
    counts: Dict[int, int] = {}
    for c in L:
        counts[c] = counts.get(c, 0) + 1
    alpha = sorted(counts.keys())
    base: Dict[int, int] = {}
    acc = 0
    for c in alpha:
        base[c] = acc
        acc += counts[c]
    F = []
    for c in alpha:
        F.extend([c] * counts[c])
    seen: Dict[int, int] = {}
    LF = [0] * n
    Psi = [0] * n
    for j, c in enumerate(L):
        k = seen.get(c, 0)
        seen[c] = k + 1
        i = base[c] + k
        LF[j] = i
        Psi[i] = j
    return F, LF, Psi


def strips_from_L_runs(L: List[int], limit: int, primary: int) -> List[Tuple[int, int, int, int]]:
    """Return list of (from, to, width, byte) strips matching Open's rule (width > limit, minus primary)."""
    n = len(L)
    _, LF, _ = build_lf_psi(L)
    strips = []
    i = 0
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        w = j - i
        if w > limit:
            if i <= primary < j:
                if primary > i:
                    strips.append((i, LF[i], primary - i, L[i]))
                if primary + 1 < j:
                    strips.append((primary + 1, LF[primary + 1], j - (primary + 1), L[i]))
            else:
                strips.append((i, LF[i], w, L[i]))
        i = j
    return strips


def run_word_iet(top: List[Tuple[int, Tuple[int, ...]]],
                 bot: List[Tuple[int, Tuple[int, ...]]],
                 remaining: int) -> Tuple[List[Tuple[int, Tuple[int, ...]]], List[Tuple[int, Tuple[int, ...]]], Dict[str, int]]:
    """Exact replica of src/open/endpoint.rs eliminate (SPIRALS=false)."""
    # Use lists as deques where rightmost element is index -1
    top_l = [[w, word] for w, word in top]
    bot_l = [[w, word] for w, word in bot]
    stats = {
        "init_nodes": 0,
        "steps": 0,
        "self_close": 0,
        "bot_wins": 0,
        "top_wins": 0,
        "equal": 0,
        "puts": 0,
        "put_bytes": 0,
        "removed_sum": 0,
        "empty_both": 0,
        "empty_one": 0,
    }
    # Give unique ids so x == y detects self_close exactly
    nxt = 1
    top_ids = []
    bot_ids = []
    # Match initial nodes by identity in Open: top = [image_gaps] ++ [domain_gaps, strips]
    # Caller passes tagged nodes instead; see run_tagged_iet below.
    raise NotImplementedError


def run_tagged_iet(top_seq: List[Tuple[int, int, Tuple[int, ...]]],
                   bot_seq: List[Tuple[int, int, Tuple[int, ...]]],
                   remaining: int) -> Tuple[List[Tuple[int, int, Tuple[int, ...]]], List[Tuple[int, int, Tuple[int, ...]]], Dict[str, int]]:
    """Each entry is (id, width, word). Rightmost is index -1. Exact mirror of endpoint.rs."""
    top = list(top_seq)
    bot = list(bot_seq)
    words: Dict[int, Tuple[int, ...]] = {}
    widths: Dict[int, int] = {}
    for nid, w, wd in top:
        words[nid] = wd
        widths[nid] = w
    for nid, w, wd in bot:
        words[nid] = wd
        widths[nid] = w

    stats = {
        "steps": 0,
        "self_close": 0,
        "bot_wins": 0,
        "top_wins": 0,
        "equal": 0,
        "puts": 0,
        "put_bytes": 0,
        "removed_sum": 0,
        "empty_both": 0,
        "empty_one": 0,
    }

    # Track live order by id
    t_ids = [nid for nid, _, _ in top]
    b_ids = [nid for nid, _, _ in bot]

    left = remaining
    while left > 0:
        x = t_ids[-1]
        y = b_ids[-1]
        aw = widths[x]
        bw = widths[y]
        w = min(aw, bw)
        assert w > 0 and w <= left
        left -= w
        stats["removed_sum"] += w
        stats["steps"] += 1
        if x == y:
            stats["self_close"] += 1
            t_ids.pop()
            b_ids.pop()
            continue
        wx = words[x]
        wy = words[y]
        if len(wx) == 0 and len(wy) == 0:
            stats["empty_both"] += 1
        elif len(wx) == 0 or len(wy) == 0:
            stats["empty_one"] += 1
        else:
            stats["puts"] += 1
            stats["put_bytes"] += len(wx) + len(wy)
        wd = wx + wy
        if aw <= bw:
            # pop x from top tail, insert x right after y on top
            t_ids.pop()
            yi = t_ids.index(y)
            t_ids.insert(yi + 1, x)
            words[x] = wd
            if aw == bw:
                stats["equal"] += 1
                t_ids.pop(yi)
                b_ids.pop()
            else:
                stats["bot_wins"] += 1
                widths[y] = bw - w
        else:
            stats["top_wins"] += 1
            # pop y from bot tail, insert y right after x on bot
            b_ids.pop()
            xi = b_ids.index(x)
            b_ids.insert(xi + 1, y)
            words[y] = wd
            widths[x] = aw - w

    out_top = [(nid, widths[nid], words[nid]) for nid in t_ids]
    out_bot = [(nid, widths[nid], words[nid]) for nid in b_ids]
    return out_top, out_bot, stats


def interval_diff(A: List[Tuple[int, int]], B: List[Tuple[int, int]]) -> List[Tuple[int, int]]:
    r"""Sorted disjoint half-open intervals A \ B."""
    res = []
    j = 0
    for a0, a1 in A:
        cur = a0
        while j < len(B) and B[j][1] <= cur:
            j += 1
        k = j
        while k < len(B) and B[k][0] < a1:
            if B[k][0] > cur:
                res.append((cur, B[k][0]))
            cur = max(cur, B[k][1])
            k += 1
        if cur < a1:
            res.append((cur, a1))
    return res


def merge_intervals(iv: List[Tuple[int, int]]) -> List[Tuple[int, int]]:
    if not iv:
        return []
    iv = sorted(iv)
    out = [iv[0]]
    for a, b in iv[1:]:
        if a <= out[-1][1]:
            out[-1] = (out[-1][0], max(out[-1][1], b))
        else:
            out.append((a, b))
    return out


def open_and_schur_solve(L: List[int], strips: List[Tuple[int, int, int, int]]):
    n = len(L)
    F, LF, Psi = build_lf_psi(L)
    # T intervals (domain order) and LF(T) intervals (image order)
    strips_dom = sorted(strips, key=lambda s: s[0])
    strips_img = sorted(strips, key=lambda s: s[1])
    T_dom = merge_intervals([(s[0], s[0] + s[2]) for s in strips_dom])
    T_img = merge_intervals([(s[1], s[1] + s[2]) for s in strips_img])

    # Open sets
    S_set = set(range(n))
    for a, b in T_dom:
        for r in range(a, b):
            S_set.remove(r)
    S_sorted = sorted(S_set)
    m = len(S_sorted)

    # Exact ground truth Psi_S and words
    gt = {}
    for x in S_sorted:
        cur = x
        wd = []
        while True:
            wd.append(F[cur])
            cur = Psi[cur]
            if cur in S_set:
                break
        gt[x] = (cur, tuple(wd))

    # --- Open WordIET ---
    nid = 1
    strip_id = {}
    dom_order = []
    dom_gaps = []
    x = 0
    for idx, s in enumerate(strips_dom):
        sf, st, sw, sb = s
        if x < sf:
            gid = nid; nid += 1
            dom_gaps.append((gid, sf - x, ()))
            dom_order.append((gid, sf - x, ()))
        sid = nid; nid += 1
        strip_id[(sf, st, sw, sb)] = sid
        dom_order.append((sid, sw, (sb,)))
        x = sf + sw
    if x < n:
        gid = nid; nid += 1
        dom_gaps.append((gid, n - x, ()))
        dom_order.append((gid, n - x, ()))

    img_order = []
    img_gaps = []
    x = 0
    for s in strips_img:
        sf, st, sw, sb = s
        if x < st:
            gid = nid; nid += 1
            img_gaps.append((gid, st - x, ()))
            img_order.append((gid, st - x, ()))
        sid = strip_id[(sf, st, sw, sb)]
        img_order.append((sid, sw, (sb,)))
        x = st + sw
    if x < n:
        gid = nid; nid += 1
        img_gaps.append((gid, n - x, ()))
        img_order.append((gid, n - x, ()))

    o_top, o_bot, o_stats = run_tagged_iet(img_gaps + dom_order, dom_gaps + img_order, n)
    o_stats["init_nodes"] = nid - 1
    o_stats["final_nodes"] = len(o_top)

    # Verify Open exactness:
    #   top positions represent LF(S) sorted in [0,n) order (i.e. y = Psi[lf_s])
    #   bot positions represent S sorted in [0,n) order (i.e. x in S)
    #   matching (top_row, bot_row) gives: Psi_S(x) = y, return_word = twd + (F[x],)
    #   (Wait: check byte order of word — for each strip edge s -> LF(s) it appends L(s) = F(LF(s))!)
    LF_S_sorted = sorted(LF[y] for y in S_sorted)
    b_start = {}
    p = 0
    for bid, bw, bwd in o_bot:
        b_start[bid] = p
        p += bw
    assert p == m
    t_pos = 0
    for tid, tw, twd in o_top:
        bs = b_start[tid]
        for d in range(tw):
            x = S_sorted[bs + d]
            y = Psi[LF_S_sorted[t_pos + d]]
            exp_y, exp_wd = gt[x]
            assert y == exp_y, f"Open target mismatch: x={x}, got y={y}, exp={exp_y}"
            assert twd + (L[y],) == exp_wd, (
                f"Open word mismatch: x={x}, y={y}, got {twd + (L[y],)}, exp {exp_wd}"
            )
        t_pos += tw
    assert t_pos == m

    # --- Schur-T WordIET (delete S_lit = [n] \ (T ∪ LF(T))) ---
    A_iv = interval_diff(T_img, T_dom)       # S ∩ LF(T), in F-order
    Tout_iv = interval_diff(T_dom, T_img)    # T ∩ LF(S), in L-order
    A_rows = [r for a, b in A_iv for r in range(a, b)]
    Tout_rows = [r for a, b in Tout_iv for r in range(a, b)]
    m_nl = len(A_rows)
    assert m_nl == len(Tout_rows), f"m_nl mismatch: {len(A_rows)} vs {len(Tout_rows)}"

    # Build V-domain order: A_iv (word=()) merged with strips_dom (word=(sb,))
    # Build V-image order:  Tout_iv (word=()) merged with strips_img (word=(sb,))
    snid = 1
    s_strip_id = {}
    s_dom_order = []
    s_A_term = []
    for a, b in A_iv:
        gid = snid; snid += 1
        s_A_term.append((gid, b - a, ()))
        s_dom_order.append((a, gid, b - a, ()))
    for s in strips_dom:
        sf, st, sw, sb = s
        sid = snid; snid += 1
        s_strip_id[(sf, st, sw, sb)] = sid
        s_dom_order.append((sf, sid, sw, (sb,)))
    s_dom_order.sort(key=lambda t: t[0])
    s_dom_seq = [(i, w, wd) for _, i, w, wd in s_dom_order]

    s_img_order = []
    s_Tout_term = []
    for a, b in Tout_iv:
        gid = snid; snid += 1
        s_Tout_term.append((gid, b - a, ()))
        s_img_order.append((a, gid, b - a, ()))
    for s in strips_img:
        sf, st, sw, sb = s
        sid = s_strip_id[(sf, st, sw, sb)]
        s_img_order.append((st, sid, sw, (sb,)))
    s_img_order.sort(key=lambda t: t[0])
    s_img_seq = [(i, w, wd) for _, i, w, wd in s_img_order]

    rem_schur = (n - m) + m_nl
    s_top, s_bot, s_stats = run_tagged_iet(s_Tout_term + s_dom_seq, s_A_term + s_img_seq, rem_schur)
    s_stats["init_nodes"] = snid - 1
    s_stats["final_nodes"] = len(s_top)
    s_stats["A_iv"] = len(A_iv)
    s_stats["Tout_iv"] = len(Tout_iv)
    s_stats["m_nl"] = m_nl

    # Verify Schur-T against exact ground truth!
    #   bot positions represent A_rows (= S ∩ LF(T)) in [0,n) order
    #   top positions represent Tout_rows (= T ∩ LF(S)) in [0,n) order, mapping via Psi to B = Psi(T_out)
    sb_start = {}
    p = 0
    for bid, bw, bwd in s_bot:
        sb_start[bid] = p
        p += bw
    assert p == m_nl
    t_pos = 0
    for tid, tw, twd in s_top:
        bs = sb_start[tid]
        for d in range(tw):
            x = A_rows[bs + d]
            y = Psi[Tout_rows[t_pos + d]]
            exp_y, exp_wd = gt[x]
            assert y == exp_y, f"Schur target mismatch: x={x}, got y={y}, exp={exp_y}"
            assert twd + (L[y],) == exp_wd, (
                f"Schur word mismatch: x={x}, y={y}, got {twd + (L[y],)}, exp {exp_wd}"
            )
        t_pos += tw
    assert t_pos == m_nl

    # Also verify S_lit rows are 100% forward-literal
    A_set = set(A_rows)
    for x in S_sorted:
        if x not in A_set:
            assert Psi[x] in S_set, f"S_lit row {x} not literal!"
            assert gt[x] == (Psi[x], (F[x],))

    return o_stats, s_stats


def main():
    tests = [
        b"banana$",
        b"mississippi$",
        b"abracadabra$",
        b"abababab",
        b"aabbccddaabbccdd",
        b"0123456789abcdef",
        b"the quick brown fox jumps over the lazy dog$",
        b'{"id":"Q1","labels":{"en":{"value":"universe"}}}',
    ]
    checked = 0
    for txt in tests:
        L, orig = bwt_from_text(txt)
        for limit in (1, 2, 3, 4):
            for p in range(len(L)):
                strips = strips_from_L_runs(L, limit, p)
                if not strips:
                    continue
                open_and_schur_solve(L, strips)
                checked += 1

    # Random BWTs over alphabets 2, 3, 4, 5
    rng = random.Random(20261223)
    for trial in range(400):
        n = rng.randint(6, 40)
        alpha = rng.choice([2, 3, 4, 5])
        txt = bytes(rng.randrange(alpha) for _ in range(n))
        L, orig = bwt_from_text(txt)
        limit = rng.choice([1, 2, 3])
        p = rng.randrange(n)
        strips = strips_from_L_runs(L, limit, p)
        if not strips:
            continue
        open_and_schur_solve(L, strips)
        checked += 1

    # Also test arbitrary subsets of L-runs (not just width > limit)
    for trial in range(200):
        n = rng.randint(8, 30)
        alpha = rng.choice([2, 3, 4])
        txt = bytes(rng.randrange(alpha) for _ in range(n))
        L, orig = bwt_from_text(txt)
        _, LF, _ = build_lf_psi(L)
        runs = []
        i = 0
        while i < n:
            j = i + 1
            while j < n and L[j] == L[i]:
                j += 1
            runs.append((i, LF[i], j - i, L[i]))
            i = j
        chosen = [r for r in runs if rng.random() < 0.5]
        if not chosen or len(chosen) == len(runs):
            continue
        open_and_schur_solve(L, chosen)
        checked += 1

    print(f"PASS: {checked}/{checked} exact Open == Schur-T == ground-truth checks (0 failures)")

    # Print one worked comparison
    txt = b'{"id":"Q1","labels":{"en":{"value":"universe"}}}'
    L, orig = bwt_from_text(txt)
    strips = strips_from_L_runs(L, 1, orig)
    o, s = open_and_schur_solve(L, strips)
    print("Worked example (limit=1):", txt)
    print("  Open:   ", o)
    print("  Schur-T:", s)


if __name__ == "__main__":
    main()
