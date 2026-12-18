"""T46 + T49: Fused four-colour rounds and two-threshold deterministic guard.

Compares coalesced itinerary vs finer derivation-token/band-ID representations and replays 19:43Z.

Standard library only. Reproducible with deterministic seeds.
Usage:
  python3 -I research/synthesis/fused-four-colour-guarded-hybrid/check.py [--out DIR] [--check]
"""

from __future__ import annotations

import argparse
import bisect
import collections
import contextlib
import fractions
import io
import itertools
import json
import math
import os
import random
import sys
import time

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
JOURNAL_DIR = os.path.join(REPO_ROOT, "docs", "journal", "2026-12-08-routing-and-spelling")
if JOURNAL_DIR not in sys.path:
    sys.path.insert(0, JOURNAL_DIR)

with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import recompression_check as rc
    from minimal_stratum_chain_check import family as min_stratum_family
    from exchange_strata import perm_of as strata_perm_of
    from phase_rounds import phases
    from rauzy_pieces import lf_of
    from staircase_obstruction_check import obstruction as staircase_obstruction

BALANCED_CUTS = (
    frozenset((0, 1)),
    frozenset((0, 2)),
    frozenset((0, 3)),
    frozenset((1, 2)),
    frozenset((1, 3)),
    frozenset((2, 3)),
)


# ---------------------------------------------------------------------------
# Core helpers: exact single-cycle, bands, 3-degenerate peeling, components
# ---------------------------------------------------------------------------


def is_single_cycle(perm: list[int]) -> bool:
    """Return True iff perm is a single cycle on range(len(perm))."""
    n = len(perm)
    if n == 0:
        return False
    x = 0
    c = 1
    while perm[x] != 0:
        x = perm[x]
        c += 1
        if c > n:
            return False
    return c == n


def full_orbit_word(perm: list[int], lab0: list[int], start: int) -> tuple[int, ...]:
    """Return the full original band-label word along the orbit starting at start."""
    out = []
    x = start
    for _ in range(len(perm)):
        out.append(lab0[x])
        x = perm[x]
    return tuple(out)


def init_state(perm: list[int], lab0: list[int], repr_mode: str):
    """Initialize rows, f, obs (flattened itinerary), and key (band equality key)."""
    n = len(perm)
    rows = list(range(n))
    f = {x: perm[x] for x in rows}
    obs = {x: (lab0[x],) for x in rows}
    if repr_mode == "itin":
        key = obs
        intern_tbl = None
    elif repr_mode == "deriv":
        intern_tbl = {}
        key = {}
        for x in rows:
            t = ("L", lab0[x])
            tid = intern_tbl.setdefault(t, len(intern_tbl))
            key[x] = tid
    elif repr_mode == "band_id":
        # Strict 19:43Z §1 linear-kernel representation: fresh unique ID per (old_band_id, op),
        # zero hash-table coalescing across distinct old bands.
        intern_tbl = {"next_id": max(lab0) + 1}
        key = {x: lab0[x] for x in rows}
    else:
        raise ValueError(f"unknown repr_mode: {repr_mode}")
    return rows, f, obs, key, intern_tbl


def compute_bands(rows: list[int], f: dict[int, int], key: dict[int, object]):
    """Partition rows into maximal bands with consecutive images and equal keys."""
    pos = {x: i for i, x in enumerate(rows)}
    lab = {}
    b = 0
    for i, x in enumerate(rows):
        if i > 0 and (pos[f[x]] != pos[f[rows[i - 1]]] + 1 or key[x] != key[rows[i - 1]]):
            b += 1
        lab[x] = b
    return lab, b + 1, pos


def compute_structure(rows: list[int], f: dict[int, int], lab: dict[int, int], pos: dict[int, int]):
    """Compute atoms, common corners, and inverse permutation on the current state."""
    m = len(rows)
    finv = {y: x for x, y in f.items()}
    top = {i for i in range(1, m) if lab[rows[i]] != lab[rows[i - 1]]}
    bot = {i for i in range(1, m) if lab[finv[rows[i]]] != lab[finv[rows[i - 1]]]}
    corner = (top & bot) | {0, m}
    at_lists: dict[tuple[int, int], list[int]] = collections.defaultdict(list)
    for i, y in enumerate(rows):
        at_lists[(lab[finv[y]], lab[y])].append(i)
    atoms = {}
    for k, idxs in at_lists.items():
        lo, hi = idxs[0], idxs[-1] + 1
        assert hi - lo == len(idxs), f"non-contiguous atom {k}: {idxs}"
        atoms[k] = (lo, hi, (lo in corner) + (hi in corner))
    return atoms, corner, finv


def induce_single_pass(
    rows: list[int], f: dict[int, int], obs: dict[int, tuple], removed: set[int]
):
    """Compute exact single-pass first-return induction removing the given rows."""
    keep = [x for x in rows if x not in removed]
    g = {}
    o = {}
    for x in keep:
        y = f[x]
        acc = obs[x]
        while y in removed:
            acc = acc + obs[y]
            y = f[y]
        g[x] = y
        o[x] = acc
    return keep, g, o


def induce_step(
    rows: list[int],
    f: dict[int, int],
    obs: dict[int, tuple],
    key: dict[int, object],
    removed: set[int],
    repr_mode: str,
    intern_tbl: dict | None,
    step_kind: str,
    old_lab: dict[int, int] | None = None,
):
    """Induce one pass (either 'power' or 'pair'), updating both obs and derivation/band_id key."""
    if not removed:
        return rows, f, obs, key, 0
    keep = [x for x in rows if x not in removed]
    g = {}
    o = {}
    k2 = {} if repr_mode in ("deriv", "band_id") else o
    local_bid_map: dict[tuple, int] = {}
    prod_set = set()
    for x in keep:
        y = f[x]
        if y not in removed:
            g[x] = y
            o[x] = obs[x]
            if repr_mode == "deriv":
                k2[x] = key[x]
            elif repr_mode == "band_id":
                assert old_lab is not None and intern_tbl is not None
                sig = ("K", old_lab[x])
                if sig not in local_bid_map:
                    local_bid_map[sig] = intern_tbl["next_id"]
                    intern_tbl["next_id"] += 1
                k2[x] = local_bid_map[sig]
            continue
        acc = obs[x]
        if step_kind == "power":
            q = 1
            while y in removed:
                acc = acc + obs[y]
                y = f[y]
                q += 1
            g[x] = y
            o[x] = acc
            if repr_mode == "deriv":
                tok = ("R", key[x], q)
                k2[x] = intern_tbl.setdefault(tok, len(intern_tbl))
            elif repr_mode == "band_id":
                assert old_lab is not None and intern_tbl is not None
                sig = ("R", old_lab[x], q)
                if sig not in local_bid_map:
                    local_bid_map[sig] = intern_tbl["next_id"]
                    intern_tbl["next_id"] += 1
                k2[x] = local_bid_map[sig]
            prod_set.add((key[x], q))
        elif step_kind == "pair":
            # In a valid pair pass, removed rows must not chain.
            y_next = f[y]
            assert y_next not in removed, (
                f"chaining detected in pair pass at {x} -> {y} -> {y_next}"
            )
            g[x] = y_next
            o[x] = acc + obs[y]
            if repr_mode == "deriv":
                tok = ("P", key[x], key[y])
                k2[x] = intern_tbl.setdefault(tok, len(intern_tbl))
            elif repr_mode == "band_id":
                assert old_lab is not None and intern_tbl is not None
                sig = ("P", old_lab[x], old_lab[y])
                if sig not in local_bid_map:
                    local_bid_map[sig] = intern_tbl["next_id"]
                    intern_tbl["next_id"] += 1
                k2[x] = local_bid_map[sig]
            prod_set.add((key[x], key[y]))
        else:
            raise ValueError(step_kind)
    return keep, g, o, k2, len(prod_set)


def peel_4colour(d: int, atoms: dict[tuple[int, int], tuple[int, int, int]]):
    """Build undirected band graph on 0..d-1, peel by min degree, greedy 4-colour."""
    adj = [set() for _ in range(d)]
    for a, b in atoms:
        if a != b:
            adj[a].add(b)
            adj[b].add(a)
    # O(d) bucket peeling (since max min-degree is <= 3; fall back cleanly if > 3)
    deg = [len(adj[v]) for v in range(d)]
    alive = [True] * d
    work_adj = [set(adj[v]) for v in range(d)]
    buckets: dict[int, set[int]] = collections.defaultdict(set)
    for v in range(d):
        buckets[deg[v]].add(v)
    order = []
    max_min_deg = 0
    min_d = 0
    for _ in range(d):
        while not buckets[min_d]:
            min_d += 1
        v = buckets[min_d].pop()
        alive[v] = False
        if min_d > max_min_deg:
            max_min_deg = min_d
        order.append(v)
        for u in work_adj[v]:
            if alive[u]:
                du = deg[u]
                buckets[du].remove(u)
                du -= 1
                deg[u] = du
                work_adj[u].remove(v)
                buckets[du].add(u)
                if du < min_d:
                    min_d = du
    colour = [-1] * d
    for v in reversed(order):
        used = {colour[u] for u in adj[v] if colour[u] != -1}
        for c in range(4):
            if c not in used:
                colour[v] = c
                break
        if colour[v] == -1:
            # Should never happen for 3-degenerate graphs
            colour[v] = max(used) + 1
    proper = all(colour[a] != colour[b] for a in range(d) for b in adj[a]) and all(
        0 <= c < 4 for c in colour
    )
    return max_min_deg, colour, proper


def cut_components_and_powers(
    rows: list[int],
    atoms: dict[tuple[int, int], tuple[int, int, int]],
    colour: list[int],
    cut_colours: frozenset[int],
):
    """Return maximal contiguous eligible P->Q components and self-overlapping bands."""
    # Eligible P->Q atoms sorted by position lo
    elig = sorted(
        (lo, hi, k)
        for k, (lo, hi, _) in atoms.items()
        if k[0] != k[1] and colour[k[0]] in cut_colours and colour[k[1]] not in cut_colours
    )
    comps: list[tuple[int, int, list[tuple[int, int]]]] = []
    for lo, hi, k in elig:
        if comps and comps[-1][1] == lo:
            prev_lo, _, ks = comps[-1]
            ks.append(k)
            comps[-1] = (prev_lo, hi, ks)
        else:
            comps.append((lo, hi, [k]))
    pows = sorted((lo, hi, k[0]) for k, (lo, hi, _) in atoms.items() if k[0] == k[1])
    return comps, pows


def execute_fused_two_pass(
    rows: list[int],
    f: dict[int, int],
    obs: dict[int, tuple],
    key: dict[int, object],
    lab: dict[int, int],
    finv: dict[int, int],
    repr_mode: str,
    intern_tbl: dict | None,
    sel_pow_bands: set[int],
    sel_pair_rows: set[int],
    verify_two_pass: bool = True,
):
    """Execute Pass 1 (powers) then Pass 2 (pairs) with optional single-pass equivalence check."""
    U_pow = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in sel_pow_bands}
    assert U_pow.isdisjoint(sel_pair_rows), "U_pow and sel_pair_rows must be disjoint"

    # Pass 1: powers
    rows1, f1, obs1, key1, p_pow_tok = induce_step(
        rows, f, obs, key, U_pow, repr_mode, intern_tbl, "power", old_lab=lab
    )
    # Also count standard journal power productions (lab[x], exponent) for itin comparability
    if U_pow:
        pow_exps = set()
        for x in rows1:
            if f[x] in U_pow:
                q = 1
                y = f[x]
                while y in U_pow:
                    q += 1
                    y = f[y]
                pow_exps.add((lab[x], q))
        prods_pow = len(pow_exps)
    else:
        prods_pow = 0

    # Check Pass-1 -> Pass-2 non-chaining
    two_pass_ok = True
    if sel_pair_rows:
        rows1_set = set(rows1)
        if not sel_pair_rows.issubset(rows1_set):
            two_pass_ok = False
        else:
            for y in sel_pair_rows:
                if f1[y] in sel_pair_rows:
                    two_pass_ok = False
                    break

    # Compute post-Pass-1 bands for honest pair production count and band_id Pass 2
    lab1 = None
    if sel_pair_rows:
        lab1, _, _ = compute_bands(rows1, f1, key1)
        finv1 = {y: x for x, y in f1.items()}
        prods_pair = len({(lab1[finv1[y]], lab1[y]) for y in sel_pair_rows})
    else:
        prods_pair = 0

    # Pass 2: pairs
    rows2, f2, obs2, key2, _ = induce_step(
        rows1, f1, obs1, key1, sel_pair_rows, repr_mode, intern_tbl, "pair", old_lab=lab1
    )

    if verify_two_pass:
        ref_rows, ref_f, ref_obs = induce_single_pass(rows, f, obs, U_pow | sel_pair_rows)
        if rows2 != ref_rows or f2 != ref_f or obs2 != ref_obs:
            two_pass_ok = False

    return rows2, f2, obs2, key2, prods_pow + prods_pair, U_pow | sel_pair_rows, two_pass_ok


def compute_fringe_and_j_per_row(
    n: int, rows: list[int], lab: dict[int, int], finv: dict[int, int]
):
    """Compute survivor intervals K_X, fringe F, cross-atom live pairs, and per-row J."""
    m = len(rows)
    # K_X: number of contiguous intervals of surviving original rows
    K_X = 1 if m > 0 else 0
    for i in range(1, m):
        if rows[i] != rows[i - 1] + 1:
            K_X += 1
    F_intervals = (
        2 * K_X - (1 if m > 0 and rows[0] == 0 else 0) - (1 if m > 0 and rows[-1] == n - 1 else 0)
    )

    # Compute F directly and per-row J contributions in O(m) using sorted `rows`!
    # For each row rows[i]:
    #   left neighbour z = rows[i] - 1 (if rows[i] > 0):
    #     live iff i > 0 and rows[i-1] == rows[i] - 1
    #   right neighbour z = rows[i] + 1 (if rows[i] < n - 1):
    #     live iff i + 1 < m and rows[i+1] == rows[i] + 1
    atom_of = [(lab[finv[y]], lab[y]) for y in rows]
    j_row = [0] * m
    cross = 0
    F_direct = 0
    if m > 0:
        if rows[0] > 0:
            # gap (rows[0]-1, rows[0]) has left deleted, right live
            F_direct += 1
            j_row[0] += 1
        if rows[-1] < n - 1:
            F_direct += 1
            j_row[-1] += 1
    for i in range(m - 1):
        if rows[i + 1] == rows[i] + 1:
            if atom_of[i] != atom_of[i + 1]:
                cross += 1
                j_row[i] -= 1
                j_row[i + 1] -= 1
        else:
            # rows[i] + 1 is deleted, rows[i+1] - 1 is deleted (may be the same row if gap == 2)
            # gap (rows[i], rows[i]+1): live->deleted (+1 to F_direct, +1 to j_row[i])
            # gap (rows[i+1]-1, rows[i+1]): deleted->live (+1 to F_direct, +1 to j_row[i+1])
            F_direct += 2
            j_row[i] += 1
            j_row[i + 1] += 1

    assert F_direct == F_intervals, f"fringe mismatch: {F_direct} vs {F_intervals}"
    return K_X, F_intervals, cross, j_row


def shifted_unit_grid_sample(items: list, weights: list[float], rng: random.Random):
    """Sample items via a shifted unit grid with exact marginals and size <= ceil(sum(weights))."""
    u = rng.random()
    picked = []
    acc = u
    prev_floor = 0
    for item, w in zip(items, weights):
        acc += w
        cur_floor = int(math.floor(acc + 1e-15))
        if cur_floor > prev_floor:
            picked.append(item)
            prev_floor = cur_floor
    return picked


# ---------------------------------------------------------------------------
# 5-letter Omega(sqrt(n)) zero-growth obstruction (19:22Z §4)
# ---------------------------------------------------------------------------


def five_letter_obstruction(k: int):
    """Construct ChatGPT 19:22Z §4 five-letter single-cycle column for k = 2 (mod 4), k >= 6."""
    assert k >= 6 and k % 4 == 2, f"need k >= 6 and k == 2 (mod 4), got {k}"
    Z = 24 * k - 1
    ws = [Z - i - 1 for i in range(k)]
    # Two successive binary stable sorts on k positions:
    # Sort 1 (low bit b0): each pair (2u, 2u+1) has one 0 and one 1 (switch s0[u] in {0,1}).
    # After sort 1, 0s go to 0..k/2-1 (position u), 1s go to k/2..k-1 (position k/2+u).
    # Sort 2 (high bit b1): in intermediate order, each adjacent pair (2v, 2v+1) gets one 0 and one 1
    # (switch s1[v] in {0,1}). Together the colour is 2*b1 + b0 in {0,1,2,3}, and a single stable
    # sort by colour executes sort 1 followed by sort 2!
    # Wait: verify! If we assign colour = 2*b1 + b0:
    #   b1=0,b0=0 -> first quarter; b1=0,b0=1 -> second quarter; b1=1,b0=0 -> third; b1=1,b0=1 -> fourth!
    #   That matches sort-by-b0 THEN stable-sort-by-b1!
    # Let's find switch settings (s0, s1) giving a single LF cycle using the reduced 2k-state map.
    h = k // 2

    def build_col(s0: list[int], s1: list[int]):
        # First pass: b0 for each original index 0..k-1
        b0 = [0] * k
        inter = [0] * k  # inter[pos] = original index at intermediate pos
        for u in range(h):
            if s0[u] == 0:
                b0[2 * u] = 0
                b0[2 * u + 1] = 1
                inter[u] = 2 * u
                inter[h + u] = 2 * u + 1
            else:
                b0[2 * u] = 1
                b0[2 * u + 1] = 0
                inter[u] = 2 * u + 1
                inter[h + u] = 2 * u
        b1 = [0] * k
        for v in range(h):
            i0, i1 = inter[2 * v], inter[2 * v + 1]
            if s1[v] == 0:
                b1[i0] = 0
                b1[i1] = 1
            else:
                b1[i0] = 1
                b1[i1] = 0
        z = [2 * b1[i] + b0[i] for i in range(k)]
        # Verify stable rank omega from z matches the 2-stage switch permutation!
        # Now compute the reduced induced map on 0..2k-1 (from 1922-chatgpt.md §4):
        # Even state 2u -> k + u (forced); wait: let's compute omega directly.
        buckets = [[], [], [], []]
        for i, c in enumerate(z):
            buckets[c].append(i)
        order = buckets[0] + buckets[1] + buckets[2] + buckets[3]
        omega = [0] * k
        for rank, i in enumerate(order):
            omega[i] = rank
        # Reduced map on 0..2k-1:
        # From y in [0, 2k), adding 2k repeatedly reaches Z - 2k + ((y - (Z - 2k)) mod 2k).
        # Since Z = 24k - 1, Z - 2k = 22k - 1 = 11*(2k) - 1, so y -> y + 22k if y == 0 else ...
        # Exact target of y in [0, 2k) when landing in [Z - 2k, Z):
        # y + c*(2k) in [Z - 2k, Z) => residue mod 2k is y!
        # Let r = (y - (Z - 2k)) % (2*k) = (y + 1) % (2*k).
        # Then top_y = Z - 2k + r:
        #   if r = 2u (even): maps to omega[k - 1 - u]
        #   if r = 2u + 1 (odd): maps to k + u
        red = [0] * (2 * k)
        for y in range(2 * k):
            r = (y + 1) % (2 * k)
            if r % 2 == 0:
                red[y] = omega[k - 1 - (r // 2)]
            else:
                red[y] = k + (r // 2)
        return z, red

    # Use greedy switch flips (merging cycles in the 2k-state reduced map; each switch flip
    # swaps two outputs of omega, which merges two cycles whenever their images lie in different cycles!).
    # Because the switching network + forced edges is connected (1922-chatgpt.md §4), greedy cycle
    # merging via switch flips ALWAYS reaches 1 cycle in <= k flips!
    s0 = [0] * h
    s1 = [0] * h

    def cycle_ids(perm):
        cid = [-1] * len(perm)
        cnt = 0
        for i in range(len(perm)):
            if cid[i] == -1:
                x = i
                while cid[x] == -1:
                    cid[x] = cnt
                    x = perm[x]
                cnt += 1
        return cid, cnt

    for _ in range(4 * k):
        z, red = build_col(s0, s1)
        cid, cnt = cycle_ids(red)
        if cnt == 1:
            break
        merged = False
        # Try flipping any s1[v] or s0[u] that strictly reduces cycle count
        for v in range(h):
            s1[v] ^= 1
            _, red2 = build_col(s0, s1)
            _, cnt2 = cycle_ids(red2)
            if cnt2 < cnt:
                merged = True
                break
            s1[v] ^= 1
        if merged:
            continue
        for u in range(h):
            s0[u] ^= 1
            _, red2 = build_col(s0, s1)
            _, cnt2 = cycle_ids(red2)
            if cnt2 < cnt:
                merged = True
                break
            s0[u] ^= 1
        if not merged:
            # Try a random pair of flips if stuck (should not happen)
            rng_tmp = random.Random(k)
            for _ in range(100):
                u = rng_tmp.randrange(h)
                v = rng_tmp.randrange(h)
                s0[u] ^= 1
                s1[v] ^= 1
                _, red2 = build_col(s0, s1)
                _, cnt2 = cycle_ids(red2)
                if cnt2 < cnt:
                    merged = True
                    break
                s0[u] ^= 1
                s1[v] ^= 1
            assert merged, f"could not merge cycles for 5-letter k={k}"

    z, red = build_col(s0, s1)
    assert is_single_cycle(red), f"reduced map not single cycle for k={k}"
    col = []
    for i in range(k):
        col.extend([4] * (ws[i] - 1))
        col.append(z[i])
    col.extend([3] * (Z - k))
    perm, lab = oc.bwt_input(tuple(col))
    assert is_single_cycle(perm), f"full LF not single cycle for k={k}"
    return perm, lab


# ---------------------------------------------------------------------------
# Policies: hybrid, allP_hybrid, fused_rand, guarded_fused, guarded_hybrid
# ---------------------------------------------------------------------------


def hybrid_proposal(
    rows: list[int],
    f: dict[int, int],
    lab: dict[int, int],
    d: int,
    atoms: dict,
    corner: set[int],
    rng: random.Random,
    tries: int = 16,
    all_p: bool = False,
):
    """Compute the 19:01Z hybrid (or 19:36Z all-P hybrid) proposed batch."""
    finv = {y: x for x, y in f.items()}
    self_bands = {k[0] for k in atoms if k[0] == k[1]}
    if self_bands:
        return "block", self_bands, set()
    sel_ph = phases(rows, f, lab, atoms, corner)
    role = {}
    for a, b in sel_ph:
        role[a] = "P"
        role[b] = "Q"
    if all_p:
        P = {a for a in range(d) if role.get(a) != "Q"}
        sel = oc.choose(rows, f, lab, d, atoms, corner, P, "stretch")
        if not sel:
            sel = [q for q in atoms if q[0] != q[1]][:1]
    else:
        best = None
        for _ in range(tries):
            P = {
                a for a in range(d) if role.get(a) == "P" or (a not in role and rng.random() < 0.5)
            }
            sel_try = oc.choose(rows, f, lab, d, atoms, corner, P, "stretch")
            mass = sum(atoms[q][1] - atoms[q][0] for q in sel_try)
            if best is None or mass > best[0]:
                best = (mass, sel_try)
        sel = best[1] or [q for q in atoms if q[0] != q[1]][:1]
    pair_rows = {rows[i] for q in sel for i in range(atoms[q][0], atoms[q][1])}
    return "pair", set(), pair_rows


def guard_select_6cut(
    rows: list[int],
    atoms: dict,
    colour: list[int],
    j_row: list[int],
    n_live: int,
    d: int,
    s: int,
    F: int,
    eps_num: int,
    eps_den: int,
):
    """Select the highest-scoring top-B fused batch across all 6 balanced 4-colour cuts."""
    B = (eps_num * d + eps_den - 1) // eps_den  # exact ceil(eps * d)
    high_fringe = F > 6 * s

    # Precompute power item scores (shared across all 6 cuts)
    pows_info = []
    for k, (lo, hi, _) in sorted(atoms.items()):
        if k[0] == k[1]:
            M_i = hi - lo
            J_i = sum(j_row[lo:hi])
            sc_i = J_i if high_fringe else (8 * s * M_i + n_live * J_i)
            pows_info.append((sc_i, M_i, J_i, "pow", k[0], lo, hi))

    best = None  # tuple: (tot_sc, tot_M, tot_J, pow_set, pair_rows, k_items)
    worst_2k_ell = 0
    for cut_idx, cut in enumerate(BALANCED_CUTS):
        comps, pows = cut_components_and_powers(rows, atoms, colour, cut)
        val_2k_ell = 2 * len(comps) + len(pows)
        if val_2k_ell > worst_2k_ell:
            worst_2k_ell = val_2k_ell
        items = list(pows_info)
        for lo, hi, _ in comps:
            M_i = hi - lo
            J_i = sum(j_row[lo:hi])
            sc_i = J_i if high_fringe else (8 * s * M_i + n_live * J_i)
            items.append((sc_i, M_i, J_i, "comp", -1, lo, hi))
        pos_items = [it for it in items if it[0] > 0]
        pos_items.sort(key=lambda it: (it[0], it[1]), reverse=True)
        chosen = pos_items[:B]
        tot_sc = sum(it[0] for it in chosen)
        tot_M = sum(it[1] for it in chosen)
        tot_J = sum(it[2] for it in chosen)
        if best is None or (tot_sc, tot_M) > (best[0], best[1]):
            pow_set = {it[4] for it in chosen if it[3] == "pow"}
            pair_rows = {rows[i] for it in chosen if it[3] == "comp" for i in range(it[5], it[6])}
            best = (tot_sc, tot_M, tot_J, pow_set, pair_rows, len(chosen))

    assert best is not None
    return best[3], best[4], best[1], best[2], worst_2k_ell, best[5], high_fringe


def passes_guard_threshold(
    M: int, J: int, n_live: int, s: int, F: int, eps_num: int, eps_den: int
) -> bool:
    """Return True iff (M, J) clears the active two-threshold guard (F <= 6s vs F > 6s)."""
    if F <= 6 * s:
        return 3 * eps_den * (8 * s * M + n_live * J) >= 4 * s * n_live * eps_num
    else:
        return 3 * eps_den * J >= eps_num * (F - 4 * s)


def run_policy(
    perm: list[int],
    lab0: list[int],
    policy: str,
    repr_mode: str = "itin",
    eps: tuple[int, int] = (1, 1),
    seed: int = 9,
    tries: int = 16,
    verify_two_pass: bool = True,
    max_rounds: int = 50000,
):
    """Run one policy to termination on (perm, lab0), checking every invariant on every round."""
    eps_num, eps_den = eps
    eps_f = eps_num / eps_den
    rng = random.Random(seed)
    n = len(perm)
    assert is_single_cycle(perm)
    rows, f, obs, key, intern_tbl = init_state(perm, lab0, repr_mode)
    lab_init, d0, _ = compute_bands(rows, f, key)
    s = d0 - 1
    assert s >= 1, f"expected d0 >= 2 for single cycle n={n}, got d0={d0}"

    D_seq = []
    F_seq = []
    prods = 0
    rounds = 0
    fallbacks = 0
    fallback_budget = 0
    fallback_low_score = 0
    fallback_high_score = 0
    high_fringe_rounds = 0
    max_min_deg_seen = 0

    violations = collections.Counter()
    first_violation = {}

    def record_viol(name: str, detail: dict):
        violations[name] += 1
        if name not in first_violation:
            first_violation[name] = detail

    while len(rows) > 1 and rounds < max_rounds:
        lab, d, pos = compute_bands(rows, f, key)
        atoms, corner, finv = compute_structure(rows, f, lab, pos)
        n_live = len(rows)
        K_X, F, cross, j_row = compute_fringe_and_j_per_row(n, rows, lab, finv)

        D_seq.append(d)
        F_seq.append(F)

        # Structural invariants on every state
        if d > d0 + F / 2.0 + 1e-12:
            record_viol("d_le_d0_plus_F_half", {"round": rounds, "d": d, "d0": d0, "F": F})
        if cross > 2 * s:
            record_viol("cross_le_2s", {"round": rounds, "cross": cross, "s": s})

        max_deg, colour, proper = peel_4colour(d, atoms)
        if max_deg > max_min_deg_seen:
            max_min_deg_seen = max_deg
        if max_deg > 3 or not proper:
            record_viol(
                "degeneracy_or_4colour", {"round": rounds, "max_deg": max_deg, "proper": proper}
            )

        B = (eps_num * d + eps_den - 1) // eps_den
        is_guarded = policy in ("guarded_fused", "guarded_hybrid", "guarded_allP_hybrid")
        if is_guarded:
            if F > 8 * s:
                record_viol("F_le_8s", {"round": rounds, "F": F, "s": s})
            if d > 5 * d0:
                record_viol("d_le_5d0", {"round": rounds, "d": d, "d0": d0})
            if F > 6 * s:
                high_fringe_rounds += 1

        # Select batch according to policy
        row_to_idx = pos
        if policy in ("hybrid", "allP_hybrid"):
            _, pow_set, pair_rows = hybrid_proposal(
                rows, f, lab, d, atoms, corner, rng, tries=tries, all_p=(policy == "allP_hybrid")
            )
            rows2, f2, obs2, key2, p_round, U, tp_ok = execute_fused_two_pass(
                rows,
                f,
                obs,
                key,
                lab,
                finv,
                repr_mode,
                intern_tbl,
                pow_set,
                pair_rows,
                verify_two_pass,
            )
            if not tp_ok:
                record_viol("two_pass_exact", {"round": rounds})
            M = len(U)
            J = sum(j_row[row_to_idx[y]] for y in U)
        elif policy == "fused_rand":
            cut = BALANCED_CUTS[rng.randrange(6)]
            comps, pows = cut_components_and_powers(rows, atoms, colour, cut)
            if 2 * len(comps) + len(pows) > 2 * d:
                record_viol(
                    "endpoint_ineq", {"round": rounds, "K": len(comps), "ell": len(pows), "d": d}
                )
            items = [("comp", c) for c in comps] + [("pow", p) for p in pows]
            weights = [eps_f] * len(comps) + [eps_f / 3.0] * len(pows)
            picked = shifted_unit_grid_sample(items, weights, rng)
            if len(picked) > B:
                record_viol("sample_size_le_B", {"round": rounds, "picked": len(picked), "B": B})
            pow_set = {p[2] for kind, p in picked if kind == "pow"}
            pair_rows = {rows[i] for kind, c in picked if kind == "comp" for i in range(c[0], c[1])}
            rows2, f2, obs2, key2, p_round, U, tp_ok = execute_fused_two_pass(
                rows,
                f,
                obs,
                key,
                lab,
                finv,
                repr_mode,
                intern_tbl,
                pow_set,
                pair_rows,
                verify_two_pass,
            )
            if not tp_ok:
                record_viol("two_pass_exact", {"round": rounds})
            if len(rows2) > 1:
                _, d2, _ = compute_bands(rows2, f2, key2)
                if d2 - d > len(picked) or d2 - d > B:
                    record_viol(
                        "budget_bound",
                        {"round": rounds, "d": d, "d2": d2, "picked": len(picked), "B": B},
                    )
            M = len(U)
            J = sum(j_row[row_to_idx[y]] for y in U)
        elif policy == "guarded_fused":
            pow_set, pair_rows, M, J, worst_2k_ell, k_items, _ = guard_select_6cut(
                rows, atoms, colour, j_row, n_live, d, s, F, eps_num, eps_den
            )
            if worst_2k_ell > 2 * d:
                record_viol(
                    "endpoint_ineq", {"round": rounds, "worst_2k_ell": worst_2k_ell, "d": d}
                )
            if not passes_guard_threshold(M, J, n_live, s, F, eps_num, eps_den):
                record_viol(
                    "guard_threshold",
                    {"round": rounds, "M": M, "J": J, "N": n_live, "F": F, "s": s},
                )
            rows2, f2, obs2, key2, p_round, U, tp_ok = execute_fused_two_pass(
                rows,
                f,
                obs,
                key,
                lab,
                finv,
                repr_mode,
                intern_tbl,
                pow_set,
                pair_rows,
                verify_two_pass,
            )
            if not tp_ok:
                record_viol("two_pass_exact", {"round": rounds})
            if len(rows2) > 1:
                _, d2, _ = compute_bands(rows2, f2, key2)
                if d2 - d > k_items or d2 - d > B:
                    record_viol(
                        "budget_bound",
                        {"round": rounds, "d": d, "d2": d2, "k_items": k_items, "B": B},
                    )
        elif policy in ("guarded_hybrid", "guarded_allP_hybrid"):
            all_p = policy == "guarded_allP_hybrid"
            h_kind, h_pow, h_pair = hybrid_proposal(
                rows, f, lab, d, atoms, corner, rng, tries=tries, all_p=all_p
            )
            U_h = (
                {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in h_pow} if h_pow else set()
            ) | h_pair
            M_h = len(U_h)
            J_h = sum(j_row[row_to_idx[y]] for y in U_h)
            thresh_ok = passes_guard_threshold(M_h, J_h, n_live, s, F, eps_num, eps_den)
            # Check budget: hybrid pair round is band-neutral (delta d <= 0 <= B), except possible
            # 1-atom fallback (delta d <= 1 <= B). Block round can add up to len(h_pow) bands.
            # Evaluate candidate transition if thresh_ok to verify exact delta d <= B.
            accepted_hybrid = False
            if thresh_ok:
                # For block rounds, enforce len(h_pow) <= B or exact d2 - d <= B
                rows_h, f_h, obs_h, key_h, p_h, U_h_exec, tp_ok_h = execute_fused_two_pass(
                    rows,
                    f,
                    obs,
                    key,
                    lab,
                    finv,
                    repr_mode,
                    intern_tbl,
                    h_pow,
                    h_pair,
                    verify_two_pass,
                )
                d2_h = compute_bands(rows_h, f_h, key_h)[1] if len(rows_h) > 1 else 1
                if d2_h - d <= B:
                    accepted_hybrid = True
                    rows2, f2, obs2, key2, p_round, U, tp_ok = (
                        rows_h,
                        f_h,
                        obs_h,
                        key_h,
                        p_h,
                        U_h_exec,
                        tp_ok_h,
                    )
                    M, J = M_h, J_h
                    if not tp_ok:
                        record_viol("two_pass_exact", {"round": rounds})
                else:
                    fallback_budget += 1
            else:
                if F <= 6 * s:
                    fallback_low_score += 1
                else:
                    fallback_high_score += 1

            if not accepted_hybrid:
                fallbacks += 1
                pow_set, pair_rows, M, J, worst_2k_ell, k_items, _ = guard_select_6cut(
                    rows, atoms, colour, j_row, n_live, d, s, F, eps_num, eps_den
                )
                if worst_2k_ell > 2 * d:
                    record_viol(
                        "endpoint_ineq", {"round": rounds, "worst_2k_ell": worst_2k_ell, "d": d}
                    )
                if not passes_guard_threshold(M, J, n_live, s, F, eps_num, eps_den):
                    record_viol(
                        "guard_threshold",
                        {"round": rounds, "M": M, "J": J, "N": n_live, "F": F, "s": s},
                    )
                rows2, f2, obs2, key2, p_round, U, tp_ok = execute_fused_two_pass(
                    rows,
                    f,
                    obs,
                    key,
                    lab,
                    finv,
                    repr_mode,
                    intern_tbl,
                    pow_set,
                    pair_rows,
                    verify_two_pass,
                )
                if not tp_ok:
                    record_viol("two_pass_exact", {"round": rounds})
                if len(rows2) > 1:
                    _, d2, _ = compute_bands(rows2, f2, key2)
                    if d2 - d > k_items or d2 - d > B:
                        record_viol(
                            "budget_bound",
                            {"round": rounds, "d": d, "d2": d2, "k_items": k_items, "B": B},
                        )
        else:
            raise ValueError(f"unknown policy: {policy}")

        # Post-step fringe and potential invariants
        n_live2 = len(rows2)
        if n_live2 >= 1:
            K_X2 = 1
            for i in range(1, n_live2):
                if rows2[i] != rows2[i - 1] + 1:
                    K_X2 += 1
            F2 = 2 * K_X2 - (1 if rows2[0] == 0 else 0) - (1 if rows2[-1] == n - 1 else 0)
            if F2 > F - J:
                record_viol("F_step_J", {"round": rounds, "F": F, "F2": F2, "J": J})
            if F2 > F + 2 * s:
                record_viol("F_step_2s", {"round": rounds, "F": F, "F2": F2, "s": s})
            if is_guarded:
                if F2 > 8 * s:
                    record_viol("F2_le_8s", {"round": rounds, "F2": F2, "s": s})
                dphi = (math.log(n_live) - math.log(n_live2)) + (F - F2) / (8.0 * s)
                if dphi < eps_f / 12.0 - 1e-12:
                    record_viol(
                        "potential_drop", {"round": rounds, "dphi": dphi, "min_req": eps_f / 12.0}
                    )

        rows, f, obs, key = rows2, f2, obs2, key2
        prods += p_round
        rounds += 1

    # Final exactness check
    final_exact = False
    if len(rows) == 1:
        x0 = rows[0]
        final_exact = obs[x0] == full_orbit_word(perm, lab0, x0)
        if not final_exact:
            record_viol("final_word_exact", {"x0": x0, "len_obs": len(obs[x0]), "n": n})
    else:
        record_viol("did_not_terminate", {"rounds": rounds, "remaining": len(rows)})

    W = sum(D_seq)
    max_d = max(D_seq) if D_seq else 0
    max_F = max(F_seq) if F_seq else 0
    return {
        "n": n,
        "d0": d0,
        "s": s,
        "R": rounds,
        "W": W,
        "W_over_d0": W / d0,
        "W_norm": W / (d0 * (1.0 + math.log(n / d0))),
        "R_over_log2n": rounds / math.log2(n),
        "max_d": max_d,
        "max_d_over_d0": max_d / d0,
        "max_F": max_F,
        "max_F_over_s": max_F / s,
        "prods": prods,
        "fallbacks": fallbacks,
        "fallback_budget": fallback_budget,
        "fallback_low_score": fallback_low_score,
        "fallback_high_score": fallback_high_score,
        "high_fringe_rounds": high_fringe_rounds,
        "max_min_deg": max_min_deg_seen,
        "final_exact": final_exact,
        "violations": dict(violations),
        "first_violation": first_violation,
    }


# ---------------------------------------------------------------------------
# T49 Replications: bbca, rotation-by-1, exhaustive ternary <= 8 & binary <= 12
# ---------------------------------------------------------------------------


def check_t49_bbca_and_3cycle():
    """Exact verification of pure-round optimum 1/4 on bbca and fused optimum 1/3 on 3-cycle."""
    # bbca -> (1, 1, 2, 0)
    col_bbca = (1, 1, 2, 0)
    perm_bbca, lab_bbca = oc.bwt_input(col_bbca)
    assert is_single_cycle(perm_bbca)
    # Cyclic band word
    x = 0
    cyc_word = []
    for _ in range(4):
        cyc_word.append(lab_bbca[x])
        x = perm_bbca[x]
    # All pure pair rounds (each bipartition P of 0..d-1) + pure power round (removing all self-atoms)
    rows, f, obs, key, _ = init_state(perm_bbca, lab_bbca, "itin")
    lab, d, pos = compute_bands(rows, f, key)
    atoms, _, finv = compute_structure(rows, f, lab, pos)
    assert d == 3  # bands A=0 (bb), B=1 (c), C=2 (a)
    pure_masks = []
    # Power round: removes rows with lab[finv[y]] == lab[y]
    pow_mask = tuple(1 if lab[finv[y]] == lab[y] else 0 for y in rows)
    pure_masks.append(("power", pow_mask))
    for mask in range(1 << d):
        P = {a for a in range(d) if (mask >> a) & 1}
        m_vec = tuple(1 if (lab[finv[y]] in P and lab[y] not in P) else 0 for y in rows)
        pure_masks.append((f"pair_{sorted(P)}", m_vec))
    # Every pure mask has sum(m_vec) <= 1!
    max_rows_removed_pure = max(sum(v) for _, v in pure_masks)
    # Since every pure round removes <= 1 of 4 rows, average removal prob <= 1/4, so min_y p(y) <= 1/4!
    # And the 4 distinct unit vectors (1,0,0,0),(0,1,0,0),(0,0,1,0),(0,0,0,1) are ALL achieved!
    achieved_units = {v for _, v in pure_masks if sum(v) == 1}
    assert max_rows_removed_pure == 1 and len(achieved_units) == 4

    # 3-cycle (rotation by 1 on 3 rows, or BWT column 'bca' = (1, 2, 0))
    col_3 = (1, 2, 0)
    perm_3, lab_3 = oc.bwt_input(col_3)
    assert is_single_cycle(perm_3)
    rows3, f3, obs3, key3, _ = init_state(perm_3, lab_3, "itin")
    lab3, d3, pos3 = compute_bands(rows3, f3, key3)
    atoms3, _, finv3 = compute_structure(rows3, f3, lab3, pos3)
    assert d3 == 3 and not any(a == b for a, b in atoms3)
    # Every legal fused/pair round removes <= 1 of 3 rows (no self-atoms, directed 3-cycle)
    max_rows_3 = 0
    units_3 = set()
    for mask in range(1 << d3):
        P = {a for a in range(d3) if (mask >> a) & 1}
        v = tuple(1 if (lab3[finv3[y]] in P and lab3[y] not in P) else 0 for y in rows3)
        max_rows_3 = max(max_rows_3, sum(v))
        if sum(v) == 1:
            units_3.add(v)
    assert max_rows_3 == 1 and len(units_3) == 3

    return {
        "bbca_perm": perm_bbca,
        "bbca_cyclic_band_word": cyc_word,
        "bbca_bands": d,
        "bbca_max_rows_per_pure_round": max_rows_removed_pure,
        "bbca_achieved_unit_vectors": len(achieved_units),
        "bbca_pure_optimum": "1/4",
        "three_cycle_perm": perm_3,
        "three_cycle_bands": d3,
        "three_cycle_max_rows_per_fused_round": max_rows_3,
        "three_cycle_achieved_unit_vectors": len(units_3),
        "three_cycle_fused_optimum": "1/3",
    }


def check_t49_rotation_by_1():
    """Replay cap-only slow rotation-by-1 (R = n - 1, d_t = 2) against guarded policies."""
    results = []
    for n in (8, 16, 32, 64, 128):
        perm = [(x + 1) % n for x in range(n)]
        pp, lab0 = oc.perm_input(perm)
        assert is_single_cycle(pp)
        # Slow legal sequence under cap alone:
        # Initially band word is A^{n-1} B (band 0 on rows 0..n-2 -> 1..n-1, band 1 on row n-1 -> 0).
        # Wait: in row coordinates, row n-1 has image 0 (band B=1), row 0..n-2 have image 1..n-1 (band A=0).
        # The unique pair (A, B) is at row n-1 (incoming A from n-2, outgoing B at n-1)!
        # Removing {n-1} merges n-2's A with n-1's B into AB, leaving A^{n-2}(AB) — still d = 2!
        rows, f, obs, key, _ = init_state(pp, lab0, "itin")
        d_max = 0
        R_slow = 0
        while len(rows) > 1:
            lab, d, pos = compute_bands(rows, f, key)
            d_max = max(d_max, d)
            assert d == 2, f"expected d=2, got {d}"
            finv = {y: x for x, y in f.items()}
            # Find the unique row y with lab[finv[y]] == 0 and lab[y] == 1
            pair_y = [y for y in rows if lab[finv[y]] == 0 and lab[y] == 1]
            assert len(pair_y) == 1
            rows, f, obs = induce_single_pass(rows, f, obs, set(pair_y))
            key = obs
            R_slow += 1
        assert R_slow == n - 1 and d_max == 2
        assert obs[rows[0]] == full_orbit_word(pp, lab0, rows[0])

        gf = run_policy(pp, lab0, "guarded_fused", "itin", eps=(1, 1), seed=9)
        gh = run_policy(pp, lab0, "guarded_hybrid", "itin", eps=(1, 1), seed=9)
        assert not gf["violations"] and not gh["violations"]
        results.append(
            {
                "n": n,
                "slow_R": R_slow,
                "slow_max_d": d_max,
                "guarded_fused_R": gf["R"],
                "guarded_fused_W": gf["W"],
                "guarded_hybrid_R": gh["R"],
                "guarded_hybrid_W": gh["W"],
            }
        )
    return results


def exact_analytical_marginals(
    rows: list[int],
    atoms: dict,
    colour: list[int],
    eps_frac: fractions.Fraction,
):
    """Verify exact analytical per-row removal probability equals eps/3 across all 6 cuts."""
    m = len(rows)
    row_prob = [fractions.Fraction(0)] * m
    p_cut = fractions.Fraction(1, 6)
    p_pow = eps_frac / 3
    for cut in BALANCED_CUTS:
        comps, pows = cut_components_and_powers(rows, atoms, colour, cut)
        # Under shifted unit-grid sampling with weights w_i in [0, 1], each item i is selected
        # with exact probability w_i (for u ~ Uniform[0, 1), P(floor(S_{i-1}+u) < floor(S_i+u)) = w_i).
        for lo, hi, _ in comps:
            for idx in range(lo, hi):
                row_prob[idx] += p_cut * eps_frac
        for lo, hi, _ in pows:
            for idx in range(lo, hi):
                row_prob[idx] += p_cut * p_pow
    target = eps_frac / 3
    return all(pr == target for pr in row_prob)


def check_t49_exhaustive(alphabet: tuple[int, ...], max_n: int, repr_mode: str = "itin"):
    """Exhaustively check all single-cycle columns over `alphabet` for lengths 2..max_n."""
    cols_checked = 0
    cuts_checked = 0
    max_deg_seen = 0
    max_2k_ell_ratio = 0.0
    worst_2k_ell_slack = 10**9
    violations = collections.Counter()
    first_viol = {}

    eps_list = [(1, 1), (1, 2), (1, 4)]

    for n in range(2, max_n + 1):
        for col in itertools.product(alphabet, repeat=n):
            perm = lf_of(col)
            if not is_single_cycle(perm):
                continue
            cols_checked += 1
            _, lab0 = oc.bwt_input(col)
            rows, f, obs, key, intern_tbl = init_state(perm, lab0, repr_mode)
            lab, d, pos = compute_bands(rows, f, key)
            atoms, _, finv = compute_structure(rows, f, lab, pos)
            s = d - 1

            max_deg, colour, proper = peel_4colour(d, atoms)
            if max_deg > max_deg_seen:
                max_deg_seen = max_deg
            if max_deg > 3 or not proper:
                violations["degeneracy_or_4colour"] += 1
                first_viol.setdefault("degeneracy_or_4colour", {"col": col, "max_deg": max_deg})

            # Analytical marginal = eps/3 check at eps = 1 and eps = 1/2
            for en, ed in ((1, 1), (1, 2)):
                if not exact_analytical_marginals(rows, atoms, colour, fractions.Fraction(en, ed)):
                    violations["analytical_marginal"] += 1
                    first_viol.setdefault("analytical_marginal", {"col": col, "eps": (en, ed)})

            K_X, F, cross, j_row = compute_fringe_and_j_per_row(n, rows, lab, finv)
            assert F == 0 and cross <= 2 * s

            for cut_idx, cut in enumerate(BALANCED_CUTS):
                cuts_checked += 1
                comps, pows = cut_components_and_powers(rows, atoms, colour, cut)
                K = len(comps)
                ell = len(pows)
                lhs = 2 * K + ell
                rhs = 2 * d
                slack = rhs - lhs
                if slack < worst_2k_ell_slack:
                    worst_2k_ell_slack = slack
                if lhs / rhs > max_2k_ell_ratio:
                    max_2k_ell_ratio = lhs / rhs
                if lhs > rhs:
                    violations["endpoint_ineq"] += 1
                    first_viol.setdefault(
                        "endpoint_ineq", {"col": col, "cut": cut_idx, "K": K, "ell": ell, "d": d}
                    )

                # Test full fused round (all K components + all ell powers -> Wait: check if K + ell <= d!)
                # Note: 2K + ell <= 2d does NOT imply K + ell <= d when ell > 0 (e.g. K=0, ell=2d? No, ell <= d)!
                # Wait: K + ell CAN exceed d when K > 0 and ell > 0! Let's check whether K + ell > d happens,
                # and verify two-pass identity & d2 - d <= K + ell on the full set AND on budget-capped B=d!
                pow_set = {p[2] for p in pows}
                pair_rows = {rows[i] for lo, hi, _ in comps for i in range(lo, hi)}
                # Clone intern_tbl for clean check
                tbl_copy = dict(intern_tbl) if intern_tbl is not None else None
                rows2, f2, obs2, key2, _, _, tp_ok = execute_fused_two_pass(
                    rows,
                    f,
                    obs,
                    key,
                    lab,
                    finv,
                    repr_mode,
                    tbl_copy,
                    pow_set,
                    pair_rows,
                    verify_two_pass=True,
                )
                if not tp_ok:
                    violations["two_pass_exact"] += 1
                    first_viol.setdefault("two_pass_exact", {"col": col, "cut": cut_idx})
                if len(rows2) > 1:
                    _, d2, _ = compute_bands(rows2, f2, key2)
                    if d2 - d > K + ell:
                        violations["delta_d_le_K_plus_ell"] += 1
                        first_viol.setdefault(
                            "delta_d_le_K_plus_ell",
                            {"col": col, "cut": cut_idx, "d": d, "d2": d2, "K": K, "ell": ell},
                        )

            # Check deterministic 6-cut guard clears threshold at eps in {1, 1/2, 1/4}
            for en, ed in eps_list:
                _, _, M_g, J_g, _, _, _ = guard_select_6cut(
                    rows, atoms, colour, j_row, n, d, s, F, en, ed
                )
                if not passes_guard_threshold(M_g, J_g, n, s, F, en, ed):
                    violations["guard_threshold"] += 1
                    first_viol.setdefault(
                        "guard_threshold", {"col": col, "eps": (en, ed), "M": M_g, "J": J_g}
                    )

    return {
        "alphabet_size": len(alphabet),
        "max_n": max_n,
        "repr_mode": repr_mode,
        "columns_checked": cols_checked,
        "cuts_checked": cuts_checked,
        "max_min_deg": max_deg_seen,
        "max_2K_plus_ell_over_2d": round(max_2k_ell_ratio, 6),
        "min_2d_minus_2K_minus_ell_slack": worst_2k_ell_slack,
        "violations": dict(violations),
        "first_violation": first_viol,
    }


def check_monte_carlo_fused_rate():
    """Verify empirical fused_rand removal rate eps/3 on self and non-self rows."""
    # Take tiers k=8 after 1 round, obstruction k=14, and random binary 800
    C = rc.corpus()
    test_inputs = [
        ("tiers_k8_init", oc.tier_double(8)),
        ("obstruction_k14_init", oc.perm_input(staircase_obstruction(14))),
        ("random_binary_800", oc.bwt_input(C["random binary 800"])),
        ("thue_morse_1024", oc.bwt_input(C["Thue-Morse 1024"])),
    ]
    out = []
    for name, (perm, lab0) in test_inputs:
        rows, f, obs, key, _ = init_state(perm, lab0, "itin")
        lab, d, pos = compute_bands(rows, f, key)
        atoms, _, finv = compute_structure(rows, f, lab, pos)
        _, colour, proper = peel_4colour(d, atoms)
        assert proper
        n_self = sum(hi - lo for (a, b), (lo, hi, _) in atoms.items() if a == b)
        n_nonself = len(rows) - n_self
        # Analytical check + Monte Carlo over 1200 draws at eps = 1 and eps = 0.5
        for en, ed in ((1, 1), (1, 2)):
            exact_ok = exact_analytical_marginals(rows, atoms, colour, fractions.Fraction(en, ed))
            assert exact_ok
            rng = random.Random(101 + en * 7 + ed)
            trials = 1200
            eps_f = en / ed
            self_rem = 0
            nonself_rem = 0
            self_rows = {
                rows[i] for (a, b), (lo, hi, _) in atoms.items() if a == b for i in range(lo, hi)
            }
            for _ in range(trials):
                cut = BALANCED_CUTS[rng.randrange(6)]
                comps, pows = cut_components_and_powers(rows, atoms, colour, cut)
                items = [("comp", c) for c in comps] + [("pow", p) for p in pows]
                weights = [eps_f] * len(comps) + [eps_f / 3.0] * len(pows)
                picked = shifted_unit_grid_sample(items, weights, rng)
                for kind, obj in picked:
                    if kind == "pow":
                        self_rem += obj[1] - obj[0]
                    else:
                        nonself_rem += obj[1] - obj[0]
            rate_self = (self_rem / (trials * n_self)) if n_self > 0 else None
            rate_nonself = (nonself_rem / (trials * n_nonself)) if n_nonself > 0 else None
            rate_all = (self_rem + nonself_rem) / (trials * len(rows))
            out.append(
                {
                    "state": name,
                    "eps": f"{en}/{ed}",
                    "target": round(eps_f / 3.0, 6),
                    "analytical_exact_all_rows": exact_ok,
                    "n_self": n_self,
                    "n_nonself": n_nonself,
                    "mc_rate_self": round(rate_self, 5) if rate_self is not None else None,
                    "mc_rate_nonself": round(rate_nonself, 5) if rate_nonself is not None else None,
                    "mc_rate_all": round(rate_all, 5),
                }
            )
    return out


# ---------------------------------------------------------------------------
# Benchmark suite builder (T46)
# ---------------------------------------------------------------------------


def build_benchmark_cases():
    """Build the 24-case T46 benchmark suite across synthetic obstructions and corpus."""
    cases = []
    # Tiers
    for k in (8, 16, 32, 48):
        cases.append((f"tiers k={k}", "tiers", oc.tier_double(k)))
    # Staircase obstruction
    for k in (14, 26, 50):
        cases.append((f"obstruction k={k}", "obstruction", oc.perm_input(staircase_obstruction(k))))
    # Five-letter Omega(sqrt(n)) obstruction (19:22Z §4)
    for k in (6, 10, 14):
        cases.append((f"five-letter k={k}", "five_letter", five_letter_obstruction(k)))
    # Minimal-stratum chain (18:25Z)
    for m in (5, 12, 20, 40):
        k_val, b_map = min_stratum_family(m)
        p = strata_perm_of(b_map)
        n = len(p)
        lab_raw = [None] * n
        for i, bx in b_map.items():
            for j in range(bx.width):
                lab_raw[bx.top + j] = i
        order = {i: r for r, i in enumerate(sorted(b_map, key=lambda i: b_map[i].top))}
        lab = [order[l] for l in lab_raw]
        cases.append((f"min-stratum k={k_val}", "min_stratum", (p, lab)))
    # Two-storey
    for M in (16, 64):
        cases.append((f"two-storey M={M}", "two_storey", oc.perm_input(oc.two_storey(M))))
    # Rotation recurrence (19:01Z §3)
    W, S = 1, 1
    for t in range(1, 7):
        W, S = 3 * W + 2 * S, W + S
        n = W + S
        if t in (3, 5, 6):
            perm = [(x + S) % n for x in range(n)]
            cases.append((f"rot-recur t={t} (n={n})", "rot_recur", oc.perm_input(perm)))
    # Corpus
    C = rc.corpus()
    for nm in (
        "random binary 800",
        "Fibonacci 610",
        "Thue-Morse 1024",
        "journal text 2500",
        "periodic+noise 1500",
    ):
        cases.append((nm, "corpus", oc.bwt_input(C[nm])))
    return cases


def check_adversarial_stress():
    """Stress-test multi-round invariants on all ternary n=2..7 and 120 random 4/5-letter columns."""
    rng = random.Random(20261208)
    runs = 0
    total_states = 0
    violations = collections.Counter()
    first_viol = {}

    # 1. Multi-round full runs on all 505 single-cycle ternary columns n=2..7 (guarded_fused & guarded_hybrid, eps=1 and 1/2)
    ternary_small = 0
    for n in range(2, 8):
        for col in itertools.product((0, 1, 2), repeat=n):
            perm = lf_of(col)
            if not is_single_cycle(perm):
                continue
            ternary_small += 1
            _, lab0 = oc.bwt_input(col)
            for repr_mode in ("itin", "deriv"):
                for pol in ("guarded_fused", "guarded_hybrid"):
                    for eps in ((1, 1), (1, 2)):
                        res = run_policy(
                            perm,
                            lab0,
                            pol,
                            repr_mode=repr_mode,
                            eps=eps,
                            seed=7,
                            tries=4,
                            verify_two_pass=True,
                        )
                        runs += 1
                        total_states += res["R"]
                        for vk, vc in res["violations"].items():
                            violations[vk] += vc
                            first_viol.setdefault(
                                vk,
                                {
                                    "col": col,
                                    "pol": pol,
                                    "repr": repr_mode,
                                    "eps": eps,
                                    "detail": res["first_violation"][vk],
                                },
                            )

    # 2. Seeded random 4-letter and 5-letter single-cycle columns n in 12..80
    rand_cols = 0
    for alpha in (4, 5):
        count = 0
        while count < 60:
            n = rng.randint(12, 80)
            col = tuple(rng.randrange(alpha) for _ in range(n))
            perm = lf_of(col)
            if not is_single_cycle(perm):
                continue
            count += 1
            rand_cols += 1
            _, lab0 = oc.bwt_input(col)
            for repr_mode in ("itin", "deriv"):
                for pol in ("guarded_fused", "guarded_hybrid", "fused_rand"):
                    for eps in ((1, 1), (1, 2), (1, 4)):
                        res = run_policy(
                            perm,
                            lab0,
                            pol,
                            repr_mode=repr_mode,
                            eps=eps,
                            seed=count,
                            tries=8,
                            verify_two_pass=True,
                        )
                        runs += 1
                        total_states += res["R"]
                        for vk, vc in res["violations"].items():
                            violations[vk] += vc
                            first_viol.setdefault(
                                vk,
                                {
                                    "col": col[:20],
                                    "n": n,
                                    "alpha": alpha,
                                    "pol": pol,
                                    "repr": repr_mode,
                                    "eps": eps,
                                    "detail": res["first_violation"][vk],
                                },
                            )

    return {
        "ternary_n2_7_columns": ternary_small,
        "random_4_5_letter_columns": rand_cols,
        "total_full_runs": runs,
        "total_round_states_checked": total_states,
        "violations": dict(violations),
        "first_violation": first_viol,
    }


def main():
    """Run all T49 and T46 checks and write or verify results.json and TSV tables."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.dirname(os.path.abspath(__file__)))
    ap.add_argument("--check", action="store_true", help="Verify against committed results.json")
    args = ap.parse_args()

    t0 = time.time()
    print("=== Part A: T49 Replications ===", flush=True)
    t49_bbca = check_t49_bbca_and_3cycle()
    print(
        f"  bbca pure optimum: {t49_bbca['bbca_pure_optimum']} (max rows/round={t49_bbca['bbca_max_rows_per_pure_round']}); 3-cycle fused optimum: {t49_bbca['three_cycle_fused_optimum']}",
        flush=True,
    )

    t49_rot1 = check_t49_rotation_by_1()
    for row in t49_rot1:
        print(
            f"  rot-by-1 n={row['n']:3d}: slow R={row['slow_R']:3d} (max d={row['slow_max_d']}) vs guarded_fused R={row['guarded_fused_R']:2d} W={row['guarded_fused_W']:3d}, guarded_hybrid R={row['guarded_hybrid_R']:2d} W={row['guarded_hybrid_W']:3d}",
            flush=True,
        )

    t49_ternary_itin = check_t49_exhaustive((0, 1, 2), 8, "itin")
    t49_ternary_deriv = check_t49_exhaustive((0, 1, 2), 8, "deriv")
    t49_binary_itin = check_t49_exhaustive((0, 1), 12, "itin")
    print(
        f"  ternary n=2..8 (itin):  {t49_ternary_itin['columns_checked']} cols, {t49_ternary_itin['cuts_checked']} cuts, max_deg={t49_ternary_itin['max_min_deg']}, min_slack={t49_ternary_itin['min_2d_minus_2K_minus_ell_slack']}, viols={t49_ternary_itin['violations']}",
        flush=True,
    )
    print(
        f"  ternary n=2..8 (deriv): {t49_ternary_deriv['columns_checked']} cols, {t49_ternary_deriv['cuts_checked']} cuts, max_deg={t49_ternary_deriv['max_min_deg']}, viols={t49_ternary_deriv['violations']}",
        flush=True,
    )
    print(
        f"  binary n=2..12 (itin):  {t49_binary_itin['columns_checked']} cols, {t49_binary_itin['cuts_checked']} cuts, max_deg={t49_binary_itin['max_min_deg']}, viols={t49_binary_itin['violations']}",
        flush=True,
    )

    t49_mc = check_monte_carlo_fused_rate()
    print(
        f"  Monte Carlo + analytical 1/3 rate checks: {len(t49_mc)} cells, all exact={all(x['analytical_exact_all_rows'] for x in t49_mc)}",
        flush=True,
    )

    print("\n=== Part B: T46 Main Suite (itin, eps in {1, 1/2, 1/4}) ===", flush=True)
    cases = build_benchmark_cases()
    t46_rows = []
    # For randomized policies (fused_rand), average over 5 seeds (0..4) and record worst peak/violations
    for name, family, (perm, lab0) in cases:
        # Unmodified baselines (eps-independent)
        res_h = run_policy(perm, lab0, "hybrid", "itin", eps=(1, 1), seed=9, verify_two_pass=False)
        res_allp = None
        if family in ("tiers", "obstruction", "five_letter"):
            res_allp = run_policy(
                perm, lab0, "allP_hybrid", "itin", eps=(1, 1), seed=9, verify_two_pass=False
            )

        t46_rows.append(
            {
                "case": name,
                "family": family,
                "repr": "itin",
                "policy": "hybrid",
                "eps": "neutral",
                **res_h,
            }
        )
        if res_allp is not None:
            t46_rows.append(
                {
                    "case": name,
                    "family": family,
                    "repr": "itin",
                    "policy": "allP_hybrid",
                    "eps": "neutral",
                    **res_allp,
                }
            )

        for eps in ((1, 1), (1, 2), (1, 4)):
            eps_str = f"{eps[0]}/{eps[1]}"
            # Deterministic guarded policies (and guarded_hybrid with seed=9)
            for pol in ("guarded_fused", "guarded_hybrid"):
                r = run_policy(perm, lab0, pol, "itin", eps=eps, seed=9, verify_two_pass=True)
                t46_rows.append(
                    {
                        "case": name,
                        "family": family,
                        "repr": "itin",
                        "policy": pol,
                        "eps": eps_str,
                        **r,
                    }
                )
            if family in ("tiers", "obstruction", "five_letter"):
                r_ap = run_policy(
                    perm, lab0, "guarded_allP_hybrid", "itin", eps=eps, seed=9, verify_two_pass=True
                )
                t46_rows.append(
                    {
                        "case": name,
                        "family": family,
                        "repr": "itin",
                        "policy": "guarded_allP_hybrid",
                        "eps": eps_str,
                        **r_ap,
                    }
                )

            # Randomized fused_rand: 5 seeds
            fr_runs = [
                run_policy(perm, lab0, "fused_rand", "itin", eps=eps, seed=sd, verify_two_pass=True)
                for sd in range(5)
            ]
            all_viols = collections.Counter()
            for rr in fr_runs:
                all_viols.update(rr["violations"])
            fr_agg = {
                "case": name,
                "family": family,
                "repr": "itin",
                "policy": "fused_rand_mean5",
                "eps": eps_str,
                "n": fr_runs[0]["n"],
                "d0": fr_runs[0]["d0"],
                "s": fr_runs[0]["s"],
                "R": round(sum(rr["R"] for rr in fr_runs) / 5.0, 2),
                "W": round(sum(rr["W"] for rr in fr_runs) / 5.0, 2),
                "W_over_d0": round(sum(rr["W_over_d0"] for rr in fr_runs) / 5.0, 3),
                "W_norm": round(sum(rr["W_norm"] for rr in fr_runs) / 5.0, 3),
                "R_over_log2n": round(sum(rr["R_over_log2n"] for rr in fr_runs) / 5.0, 3),
                "max_d": max(rr["max_d"] for rr in fr_runs),
                "max_d_over_d0": round(max(rr["max_d_over_d0"] for rr in fr_runs), 3),
                "max_F": max(rr["max_F"] for rr in fr_runs),
                "max_F_over_s": round(max(rr["max_F_over_s"] for rr in fr_runs), 3),
                "prods": round(sum(rr["prods"] for rr in fr_runs) / 5.0, 1),
                "fallbacks": 0,
                "fallback_budget": 0,
                "fallback_low_score": 0,
                "fallback_high_score": 0,
                "high_fringe_rounds": 0,
                "max_min_deg": max(rr["max_min_deg"] for rr in fr_runs),
                "final_exact": all(rr["final_exact"] for rr in fr_runs),
                "violations": dict(all_viols),
                "first_violation": next(
                    (rr["first_violation"] for rr in fr_runs if rr["first_violation"]), {}
                ),
            }
            t46_rows.append(fr_agg)

        # Print quick line at eps=1
        gf1 = next(
            x
            for x in t46_rows
            if x["case"] == name and x["policy"] == "guarded_fused" and x["eps"] == "1/1"
        )
        gh1 = next(
            x
            for x in t46_rows
            if x["case"] == name and x["policy"] == "guarded_hybrid" and x["eps"] == "1/1"
        )
        fr1 = next(
            x
            for x in t46_rows
            if x["case"] == name and x["policy"] == "fused_rand_mean5" and x["eps"] == "1/1"
        )
        print(
            f"  {name:22s} n={res_h['n']:5d} d0={res_h['d0']:4d} | "
            f"hyb R={res_h['R']:3d} W/d0={res_h['W_over_d0']:5.2f} P={res_h['prods']:4d} | "
            f"gh1 R={gh1['R']:3d} W/d0={gh1['W_over_d0']:5.2f} md={gh1['max_d_over_d0']:.2f} fb={gh1['fallbacks']:2d} P={gh1['prods']:4d} | "
            f"gf1 R={gf1['R']:3d} W/d0={gf1['W_over_d0']:5.2f} md={gf1['max_d_over_d0']:.2f} P={gf1['prods']:4d} | "
            f"fr1 R={fr1['R']:4.1f} Wnorm={fr1['W_norm']:4.2f} md={fr1['max_d_over_d0']:.2f}",
            flush=True,
        )

    print(
        "\n=== Part C: Finer Derivation-Token Bands (deriv) vs Coalesced Itinerary Bands (itin) ===",
        flush=True,
    )
    deriv_rows = []
    for name, family, (perm, lab0) in cases:
        for pol in ("hybrid", "guarded_hybrid", "guarded_fused"):
            eps = (1, 1)
            r_it = next(
                x
                for x in t46_rows
                if x["case"] == name
                and x["policy"] == pol
                and x["repr"] == "itin"
                and (x["eps"] == "neutral" if pol == "hybrid" else x["eps"] == "1/1")
            )
            r_dv = run_policy(perm, lab0, pol, "deriv", eps=eps, seed=9, verify_two_pass=True)
            deriv_rows.append(
                {
                    "case": name,
                    "family": family,
                    "policy": pol,
                    "eps": "neutral" if pol == "hybrid" else "1/1",
                    "itin_R": r_it["R"],
                    "deriv_R": r_dv["R"],
                    "itin_W": r_it["W"],
                    "deriv_W": r_dv["W"],
                    "W_ratio_deriv_over_itin": round(r_dv["W"] / r_it["W"], 4),
                    "itin_max_d_over_d0": round(r_it["max_d_over_d0"], 3),
                    "deriv_max_d_over_d0": round(r_dv["max_d_over_d0"], 3),
                    "deriv_max_F_over_s": round(r_dv["max_F_over_s"], 3),
                    "itin_prods": r_it["prods"],
                    "deriv_prods": r_dv["prods"],
                    "deriv_fallbacks": r_dv["fallbacks"],
                    "deriv_violations": r_dv["violations"],
                    "deriv_first_violation": r_dv["first_violation"],
                }
            )
        gh_d = next(x for x in deriv_rows if x["case"] == name and x["policy"] == "guarded_hybrid")
        gf_d = next(x for x in deriv_rows if x["case"] == name and x["policy"] == "guarded_fused")
        print(
            f"  {name:22s} | gh deriv/itin: R {gh_d['deriv_R']:3d}/{gh_d['itin_R']:3d}, W ratio {gh_d['W_ratio_deriv_over_itin']:.3f}, max_d/d0 {gh_d['deriv_max_d_over_d0']:.2f}, viols={gh_d['deriv_violations']} | "
            f"gf deriv/itin: R {gf_d['deriv_R']:3d}/{gf_d['itin_R']:3d}, W ratio {gf_d['W_ratio_deriv_over_itin']:.3f}, max_d/d0 {gf_d['deriv_max_d_over_d0']:.2f}, viols={gf_d['deriv_violations']}",
            flush=True,
        )

    print("\n=== Part D: Adversarial Multi-Round Stress Search ===", flush=True)
    stress = check_adversarial_stress()
    print(
        f"  {stress['total_full_runs']} full runs across {stress['total_round_states_checked']} round states "
        f"({stress['ternary_n2_7_columns']} ternary n=2..7 + {stress['random_4_5_letter_columns']} random 4/5-letter cols), "
        f"violations={stress['violations']}",
        flush=True,
    )

    # Extra scaling check: tiers k=64 on guarded_hybrid, guarded_allP_hybrid, guarded_fused, hybrid, allP_hybrid
    print("\n=== Part E: Tiers k=64 Scaling Check (n=8,446, d0=256) ===", flush=True)
    p64, lab64 = oc.tier_double(64)
    k64_results = {}
    for pol, eps in (
        ("hybrid", (1, 1)),
        ("allP_hybrid", (1, 1)),
        ("guarded_hybrid", (1, 1)),
        ("guarded_allP_hybrid", (1, 1)),
        ("guarded_fused", (1, 1)),
        ("guarded_hybrid", (1, 2)),
        ("guarded_fused", (1, 2)),
    ):
        key_nm = f"{pol}_eps{eps[0]}_{eps[1]}" if pol != "hybrid" and pol != "allP_hybrid" else pol
        r64 = run_policy(p64, lab64, pol, "itin", eps=eps, seed=9, verify_two_pass=True)
        k64_results[key_nm] = r64
        print(
            f"  tiers k=64 {key_nm:26s}: R={r64['R']:3d} (R/log2n={r64['R_over_log2n']:.2f}) "
            f"W/d0={r64['W_over_d0']:5.2f} Wnorm={r64['W_norm']:4.2f} max_d/d0={r64['max_d_over_d0']:.2f} "
            f"max_F/s={r64['max_F_over_s']:.2f} fb={r64['fallbacks']:2d} P={r64['prods']:5d} viols={r64['violations']}",
            flush=True,
        )

    print("\n=== Part F: Reachable High-Fringe (F > 6s) Guard Branch Stress Test ===", flush=True)
    hf_results = []
    C_corp = rc.corpus()
    hf_targets = [
        ("rot_37_200", oc.perm_input([(x + 37) % 200 for x in range(200)])),
        ("rot_recur_t5", oc.perm_input([(x + 362) % 1351 for x in range(1351)])),
        ("Fibonacci_610", oc.bwt_input(C_corp["Fibonacci 610"])),
        ("obstruction_14", oc.perm_input(staircase_obstruction(14))),
        ("five_letter_6", five_letter_obstruction(6)),
        ("periodic_1500", oc.bwt_input(C_corp["periodic+noise 1500"])),
    ]
    hf_viols = collections.Counter()
    for hf_name, (perm_hf, lab0_hf) in hf_targets:
        n_hf = len(perm_hf)
        rows_h, f_h, obs_h, key_h, _ = init_state(perm_hf, lab0_hf, "itin")
        _, d0_hf, _ = compute_bands(rows_h, f_h, key_h)
        s_hf = d0_hf - 1
        reached = False
        steps_to_hf = 0
        for step_i in range(60):
            lab_h, d_h, pos_h = compute_bands(rows_h, f_h, key_h)
            atoms_h, _, finv_h = compute_structure(rows_h, f_h, lab_h, pos_h)
            _, F_h, cross_h, j_row_h = compute_fringe_and_j_per_row(n_hf, rows_h, lab_h, finv_h)
            if F_h > 6 * s_hf:
                reached = True
                steps_to_hf = step_i
                break
            best_mv = None
            for k_a, (lo_a, hi_a, _) in atoms_h.items():
                U_a = {rows_h[i] for i in range(lo_a, hi_a)}
                r2_a, f2_a, o2_a = induce_single_pass(rows_h, f_h, obs_h, U_a)
                if len(r2_a) <= 1:
                    continue
                K_X2_a = 1 + sum(1 for i in range(1, len(r2_a)) if r2_a[i] != r2_a[i - 1] + 1)
                F2_a = 2 * K_X2_a - (r2_a[0] == 0) - (r2_a[-1] == n_hf - 1)
                sc_a = (F2_a - F_h, -len(U_a))
                if best_mv is None or sc_a > best_mv[0]:
                    best_mv = (sc_a, r2_a, f2_a, o2_a)
            if best_mv is None:
                break
            rows_h, f_h, obs_h = best_mv[1], best_mv[2], best_mv[3]
            key_h = obs_h
        assert reached, f"expected to reach F > 6s on {hf_name}"
        lab_h, d_h, pos_h = compute_bands(rows_h, f_h, obs_h)
        atoms_h, _, finv_h = compute_structure(rows_h, f_h, lab_h, pos_h)
        _, F_h, cross_h, j_row_h = compute_fringe_and_j_per_row(n_hf, rows_h, lab_h, finv_h)
        max_deg_h, col_h, prop_h = peel_4colour(d_h, atoms_h)
        if not (
            d_h <= d0_hf + F_h / 2.0 + 1e-12 and cross_h <= 2 * s_hf and max_deg_h <= 3 and prop_h
        ):
            hf_viols["hf_pre_structural"] += 1
        eps_checks = []
        for en, ed in ((1, 1), (1, 2), (1, 4)):
            p_set, pair_r, M_g, J_g, w2k, ki, is_hf = guard_select_6cut(
                rows_h, atoms_h, col_h, j_row_h, len(rows_h), d_h, s_hf, F_h, en, ed
            )
            ok_g = passes_guard_threshold(M_g, J_g, len(rows_h), s_hf, F_h, en, ed)
            r2_g, f2_g, o2_g, _, _, _, tp_g = execute_fused_two_pass(
                rows_h, f_h, obs_h, obs_h, lab_h, finv_h, "itin", None, p_set, pair_r, True
            )
            K_X2_g = 1 + sum(1 for i in range(1, len(r2_g)) if r2_g[i] != r2_g[i - 1] + 1)
            F2_g = 2 * K_X2_g - (r2_g[0] == 0) - (r2_g[-1] == n_hf - 1)
            d2_g = compute_bands(r2_g, f2_g, o2_g)[1] if len(r2_g) > 1 else 1
            dphi_g = (math.log(len(rows_h)) - math.log(len(r2_g))) + (F_h - F2_g) / (8.0 * s_hf)
            if not (
                is_hf
                and ok_g
                and tp_g
                and w2k <= 2 * d_h
                and F2_g < F_h
                and F2_g <= 8 * s_hf
                and dphi_g >= en / (12.0 * ed) - 1e-12
            ):
                hf_viols["hf_step_check"] += 1
            eps_checks.append(
                {
                    "eps": f"{en}/{ed}",
                    "M": M_g,
                    "J": J_g,
                    "F_before": F_h,
                    "F_after": F2_g,
                    "d_before": d_h,
                    "d_after": d2_g,
                    "dphi": round(dphi_g, 4),
                    "ok": ok_g,
                }
            )
        hf_results.append(
            {
                "name": hf_name,
                "n": n_hf,
                "m": len(rows_h),
                "d0": d0_hf,
                "s": s_hf,
                "steps_to_hf": steps_to_hf,
                "d": d_h,
                "F": F_h,
                "F_over_s": round(F_h / s_hf, 3),
                "cross": cross_h,
                "eps_checks": eps_checks,
            }
        )
        print(
            f"  {hf_name:16s} step={steps_to_hf:2d} F={F_h:3d} ({F_h / s_hf:.2f}s) cross={cross_h:2d}/{2 * s_hf:2d} d={d_h:2d} -> "
            f"eps=1: F->{eps_checks[0]['F_after']:2d} d->{eps_checks[0]['d_after']:2d} J={eps_checks[0]['J']:2d} dphi={eps_checks[0]['dphi']:.3f}",
            flush=True,
        )

    print(
        "\n=== Part G: Strict band_id Kernel Representation (Zero Coalescing) vs itin ===",
        flush=True,
    )
    band_id_rows = []
    band_id_viols = collections.Counter()
    for name, family, (perm, lab0) in cases:
        for pol in ("guarded_hybrid", "guarded_fused"):
            r_it = next(
                x
                for x in t46_rows
                if x["case"] == name
                and x["policy"] == pol
                and x["repr"] == "itin"
                and x["eps"] == "1/1"
            )
            r_bi = run_policy(perm, lab0, pol, "band_id", eps=(1, 1), seed=9, verify_two_pass=True)
            band_id_viols.update(r_bi["violations"])
            band_id_rows.append(
                {
                    "case": name,
                    "policy": pol,
                    "itin_R": r_it["R"],
                    "band_id_R": r_bi["R"],
                    "itin_W": r_it["W"],
                    "band_id_W": r_bi["W"],
                    "W_ratio": round(r_bi["W"] / r_it["W"], 4),
                    "band_id_max_d_over_d0": round(r_bi["max_d_over_d0"], 3),
                    "violations": r_bi["violations"],
                }
            )
    # Also test fused_rand on corpus across eps in {1, 1/2, 1/4} x 5 seeds to observe genuine band_id > itin divergence
    band_id_fr_diffs = []
    for nm in (
        "random binary 800",
        "Thue-Morse 1024",
        "journal text 2500",
        "periodic+noise 1500",
        "Fibonacci 610",
    ):
        p_c, l_c = oc.bwt_input(C_corp[nm])
        for eps in ((1, 1), (1, 2), (1, 4)):
            for sd in range(5):
                r_it_fr = run_policy(
                    p_c, l_c, "fused_rand", "itin", eps=eps, seed=sd, verify_two_pass=True
                )
                r_bi_fr = run_policy(
                    p_c, l_c, "fused_rand", "band_id", eps=eps, seed=sd, verify_two_pass=True
                )
                band_id_viols.update(r_it_fr["violations"])
                band_id_viols.update(r_bi_fr["violations"])
                if r_bi_fr["W"] != r_it_fr["W"] or r_bi_fr["R"] != r_it_fr["R"]:
                    band_id_fr_diffs.append(
                        {
                            "case": nm,
                            "eps": f"{eps[0]}/{eps[1]}",
                            "seed": sd,
                            "itin_R": r_it_fr["R"],
                            "band_id_R": r_bi_fr["R"],
                            "itin_W": r_it_fr["W"],
                            "band_id_W": r_bi_fr["W"],
                            "W_ratio": round(r_bi_fr["W"] / r_it_fr["W"], 4),
                            "band_id_max_d_over_d0": round(r_bi_fr["max_d_over_d0"], 3),
                        }
                    )
    det_diffs = sum(1 for x in band_id_rows if x["band_id_W"] != x["itin_W"])
    max_fr_ratio = max((x["W_ratio"] for x in band_id_fr_diffs), default=1.0)
    print(
        f"  Deterministic guarded (24 cases x 2 policies): {det_diffs}/48 differ from itin; "
        f"corpus fused_rand (75 runs): {len(band_id_fr_diffs)}/75 differ, max W_band_id/W_itin={max_fr_ratio:.4f}, viols={dict(band_id_viols)}",
        flush=True,
    )

    elapsed = round(time.time() - t0, 2)
    summary = {
        "t49_bbca_3cycle": t49_bbca,
        "t49_rotation_by_1": t49_rot1,
        "t49_exhaustive_ternary_itin": t49_ternary_itin,
        "t49_exhaustive_ternary_deriv": t49_ternary_deriv,
        "t49_exhaustive_binary_itin": t49_binary_itin,
        "t49_monte_carlo_rate": t49_mc,
        "t46_main_suite": t46_rows,
        "t46_deriv_vs_itin": deriv_rows,
        "adversarial_stress": stress,
        "tiers_k64": k64_results,
        "high_fringe_branch": hf_results,
        "band_id_deterministic": band_id_rows,
        "band_id_fused_rand_divergences": band_id_fr_diffs,
    }

    # Aggregate violation check
    total_viols = collections.Counter()
    for blk in (t49_ternary_itin, t49_ternary_deriv, t49_binary_itin, stress):
        total_viols.update(blk["violations"])
    total_viols.update(hf_viols)
    total_viols.update(band_id_viols)
    for r in t46_rows:
        total_viols.update(r["violations"])
    for r in deriv_rows:
        total_viols.update(r["deriv_violations"])
    for r in k64_results.values():
        total_viols.update(r["violations"])
    summary["total_violations"] = dict(total_viols)
    print(
        f"\nDONE in {elapsed}s. Total invariant violations across all checks: {dict(total_viols)}",
        flush=True,
    )

    out_json = os.path.join(args.out, "results.json")
    if args.check:
        with open(out_json, "r", encoding="utf-8") as fh:
            saved = json.load(fh)
        assert saved == summary, (
            "CHECK FAILED: reproduced results.json differs from committed artifact!"
        )
        print("CHECK PASSED: results.json reproduced identically.")
        return

    os.makedirs(args.out, exist_ok=True)
    with open(out_json, "w", encoding="utf-8") as fh:
        json.dump(summary, fh, indent=2, sort_keys=True)
        fh.write("\n")

    # Write compact TSV tables for easy inspection
    tsv_main = os.path.join(args.out, "t46_suite.tsv")
    cols_main = [
        "case",
        "family",
        "repr",
        "policy",
        "eps",
        "n",
        "d0",
        "R",
        "R_over_log2n",
        "W",
        "W_over_d0",
        "W_norm",
        "max_d",
        "max_d_over_d0",
        "max_F",
        "max_F_over_s",
        "prods",
        "fallbacks",
        "fallback_budget",
        "fallback_low_score",
        "fallback_high_score",
        "high_fringe_rounds",
        "max_min_deg",
        "final_exact",
        "violations_count",
    ]
    with open(tsv_main, "w", encoding="utf-8") as fh:
        fh.write("\t".join(cols_main) + "\n")
        for r in t46_rows:
            vals = []
            for c in cols_main:
                if c == "violations_count":
                    vals.append(str(sum(r["violations"].values())))
                elif isinstance(r[c], float):
                    vals.append(f"{r[c]:.4f}")
                else:
                    vals.append(str(r[c]))
            fh.write("\t".join(vals) + "\n")

    tsv_deriv = os.path.join(args.out, "t46_deriv_vs_itin.tsv")
    cols_deriv = [
        "case",
        "family",
        "policy",
        "eps",
        "itin_R",
        "deriv_R",
        "itin_W",
        "deriv_W",
        "W_ratio_deriv_over_itin",
        "itin_max_d_over_d0",
        "deriv_max_d_over_d0",
        "deriv_max_F_over_s",
        "itin_prods",
        "deriv_prods",
        "deriv_fallbacks",
        "violations_count",
    ]
    with open(tsv_deriv, "w", encoding="utf-8") as fh:
        fh.write("\t".join(cols_deriv) + "\n")
        for r in deriv_rows:
            vals = []
            for c in cols_deriv:
                if c == "violations_count":
                    vals.append(str(sum(r["deriv_violations"].values())))
                else:
                    vals.append(str(r[c]))
            fh.write("\t".join(vals) + "\n")


if __name__ == "__main__":
    main()
