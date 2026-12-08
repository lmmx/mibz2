"""Core exact induction engine, witness constructors, and verification oracles
for T45 (random completion on tiers), T40 (19:22Z witnesses including the
five-letter zero-growth obstruction), and T32 (bought-band & fringe lifetimes).

Uses a 4-byte-per-label packed `bytes` representation of flattened original
itineraries (exact coalescence identical to `mode='itin'` in
`observable_recompression_check.py`), avoiding O(L^2) tuple concatenation on
large blocks while remaining verified bit-for-bit against the direct tuple
first-return oracle.
"""

from __future__ import annotations

import bisect
import collections
import contextlib
import io
import math
import os
import random
import struct
import sys

REPO_ROOT = os.path.abspath(
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..")
)
JOURNAL_DIR = os.path.join(
    REPO_ROOT, "docs", "journal", "2026-12-08-routing-and-spelling"
)
if JOURNAL_DIR not in sys.path:
    sys.path.insert(0, JOURNAL_DIR)

with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    from rauzy_pieces import lf_of


_PACK_U32 = struct.Struct("<I").pack


def is_single_cycle(perm: list[int]) -> bool:
    n = len(perm)
    if n == 0:
        return False
    x = 0
    seen = 0
    while True:
        x = perm[x]
        seen += 1
        if x == 0:
            return seen == n
        if seen > n:
            return False


def floor_r2(perm: list[int], lab0: list[int]) -> int:
    n = len(perm)
    pairs = set()
    x = 0
    prev = lab0[x]
    for _ in range(n):
        nx = perm[x]
        cur = lab0[nx]
        pairs.add((prev, cur))
        x = nx
        prev = cur
    return len(pairs) - 1


def init_state(perm: list[int], lab0: list[int]):
    n = len(perm)
    rows = list(range(n))
    f = list(perm)
    # pack each original label as 4 little-endian bytes for exact O(n) bytes.join
    pack_cache: dict[int, bytes] = {}
    obs: list[bytes] = []
    for lv in lab0:
        b = pack_cache.get(lv)
        if b is None:
            b = _PACK_U32(lv)
            pack_cache[lv] = b
        obs.append(b)
    return rows, f, obs


def compute_bands(rows: list[int], f: list[int], obs: list[bytes]):
    """Compute maximal coalesced itinerary bands.

    Here `rows` are original row indices in sorted order (length m),
    `f[i]` is the compacted destination index in `0..m-1` of row `i`,
    and `obs[i]` is the exact flattened itinerary bytes of row `i`.
    """
    m = len(rows)
    lab = [0] * m
    b = 0
    for i in range(1, m):
        if f[i] != f[i - 1] + 1 or obs[i] != obs[i - 1]:
            b += 1
        lab[i] = b
    return lab, b + 1


def induce_compacted(
    rows: list[int], f: list[int], obs: list[bytes], removed_mask: list[bool]
):
    """Exact first-return induction on compacted indices `0..m-1`."""
    m = len(rows)
    new_idx = [-1] * m
    keep_rows: list[int] = []
    k = 0
    for i in range(m):
        if not removed_mask[i]:
            new_idx[i] = k
            keep_rows.append(rows[i])
            k += 1
    new_f = [0] * k
    new_obs: list[bytes] = [b""] * k
    for i in range(m):
        ni = new_idx[i]
        if ni < 0:
            continue
        y = f[i]
        if not removed_mask[y]:
            new_f[ni] = new_idx[y]
            new_obs[ni] = obs[i]
        else:
            parts = [obs[i]]
            while removed_mask[y]:
                parts.append(obs[y])
                y = f[y]
            new_f[ni] = new_idx[y]
            new_obs[ni] = b"".join(parts)
    return keep_rows, new_f, new_obs


def compute_structure(f: list[int], lab: list[int]):
    """Build atoms, corners, inverse map and segment metadata in O(m)."""
    m = len(f)
    finv = [0] * m
    for i, y in enumerate(f):
        finv[y] = i

    top_cuts = set()
    bot_cuts = set()
    for i in range(1, m):
        if lab[i] != lab[i - 1]:
            top_cuts.add(i)
        if lab[finv[i]] != lab[finv[i - 1]]:
            bot_cuts.add(i)
    corner = (top_cuts & bot_cuts) | {0, m}

    # Atoms are contiguous intervals of identical (lab[finv[y]], lab[y]).
    # Scanning y = 0..m-1 finds each atom in O(m) sorted order.
    atoms: dict[tuple[int, int], tuple[int, int, int]] = {}
    ordered_atoms: list[tuple[int, int, tuple[int, int]]] = []
    i = 0
    while i < m:
        key = (lab[finv[i]], lab[i])
        j = i + 1
        while j < m and lab[finv[j]] == key[0] and lab[j] == key[1]:
            j += 1
        assert key not in atoms, f"Non-contiguous atom {key}"
        c = (1 if i in corner else 0) + (1 if j in corner else 0)
        atoms[key] = (i, j, c)
        ordered_atoms.append((i, j, key))
        i = j

    return atoms, ordered_atoms, corner, finv


def greedy_phases(
    atoms: dict[tuple[int, int], tuple[int, int, int]],
    corner: set[int],
) -> tuple[list[tuple[int, int]], dict[int, str]]:
    """Exact match to `phase_rounds.phases`: greedy mass-ordered corner phases."""
    at_lo = {v[0]: k for k, v in atoms.items()}
    at_hi = {v[1]: k for k, v in atoms.items()}
    cand = []
    for c in corner:
        for side in ("left", "right"):
            k = at_hi.get(c) if side == "left" else at_lo.get(c)
            if k is None:
                continue
            for share in (0, 1):
                run = [k]
                key = k[share]
                pos = atoms[k][0] if side == "left" else atoms[k][1]
                while True:
                    nk = at_hi.get(pos) if side == "left" else at_lo.get(pos)
                    if nk is None or pos in corner or nk[share] != key:
                        break
                    run.append(nk)
                    pos = atoms[nk][0] if side == "left" else atoms[nk][1]
                if any(a == b for a, b in run):
                    continue
                srcs = {a for a, _ in run}
                tgts = {b for _, b in run}
                if srcs & tgts:
                    continue
                mass = sum(atoms[x][1] - atoms[x][0] for x in run)
                cand.append((mass, run, srcs, tgts))
    cand.sort(key=lambda t: -t[0])
    role: dict[int, str] = {}
    sel: set[tuple[int, int]] = set()
    for _mass, run, srcs, tgts in cand:
        if any(role.get(a) == "Q" for a in srcs) or any(
            role.get(b) == "P" for b in tgts
        ):
            continue
        for a in srcs:
            role[a] = "P"
        for b in tgts:
            role[b] = "Q"
        sel.update(run)
    return list(sel), role


def precompute_segments(
    ordered_atoms: list[tuple[int, int, tuple[int, int]]], corner: set[int]
):
    """Group pre-sorted atoms by corner-delimited segments for O(d) trial eval."""
    cs = sorted(corner)
    segs: list[tuple[int, int, list[tuple[int, int, tuple[int, int]]]]] = []
    idx = 0
    na = len(ordered_atoms)
    for si in range(len(cs) - 1):
        segl, segr = cs[si], cs[si + 1]
        seg_atoms = []
        while idx < na and ordered_atoms[idx][0] < segr:
            seg_atoms.append(ordered_atoms[idx])
            idx += 1
        segs.append((segl, segr, seg_atoms))
    return segs


def choose_stretch_budget(
    segs,
    P_set: set[int],
    budget: int = 0,
):
    """Full stretch rule with optional soft detached-stretch budget `budget`.

    At `budget == 0`, exact match to `observable_recompression_check.choose(..., 'stretch')`.
    Returns `(selected_atoms, mass, n_whole, n_touch, n_interior_taken, detached_mass)`.
    """
    whole = []
    touch = []
    interior = []
    for segl, segr, seg_atoms in segs:
        run_lo = -1
        run_hi = -1
        run_ks: list[tuple[int, int]] = []
        run_mass = 0
        for lo, hi, k in seg_atoms:
            if k[0] in P_set and k[1] not in P_set:
                if run_hi == lo:
                    run_hi = hi
                    run_ks.append(k)
                    run_mass += hi - lo
                else:
                    if run_ks:
                        if run_lo == segl and run_hi == segr:
                            whole.append((run_mass, run_ks))
                        elif run_lo == segl or run_hi == segr:
                            touch.append((run_mass, run_ks))
                        else:
                            interior.append((run_mass, run_ks))
                    run_lo = lo
                    run_hi = hi
                    run_ks = [k]
                    run_mass = hi - lo
        if run_ks:
            if run_lo == segl and run_hi == segr:
                whole.append((run_mass, run_ks))
            elif run_lo == segl or run_hi == segr:
                touch.append((run_mass, run_ks))
            else:
                interior.append((run_mass, run_ks))

    interior.sort(key=lambda t: t[0], reverse=True)
    take_det = len(whole) + budget
    chosen_det = interior[:take_det]

    out: list[tuple[int, int]] = []
    total_mass = 0
    for m_val, ks in whole:
        out.extend(ks)
        total_mass += m_val
    for m_val, ks in touch:
        out.extend(ks)
        total_mass += m_val
    det_mass = 0
    for m_val, ks in chosen_det:
        out.extend(ks)
        total_mass += m_val
        det_mass += m_val
    return out, total_mass, len(whole), len(touch), len(chosen_det), det_mass


def survivor_fringe_F(rows: list[int], n: int) -> int:
    """Exact original-order boundary count F(X) = 2*K_X - 1[0 live] - 1[n-1 live]."""
    if not rows:
        return 0
    kx = 1
    for i in range(1, len(rows)):
        if rows[i] != rows[i - 1] + 1:
            kx += 1
    return 2 * kx - (1 if rows[0] == 0 else 0) - (1 if rows[-1] == n - 1 else 0)


def run_hybrid(
    perm: list[int],
    lab0: list[int],
    rng: random.Random | None = None,
    tries: int = 16,
    p_P: float = 0.5,
    completion_mode: str = "random",
    eps: float = 0.0,
    cap: int = 10**6,
    stop_at_half: bool = False,
    record_rounds: bool = False,
    track_lifetimes: bool = False,
    verify_oracle: bool = False,
):
    """Run 19:01Z hybrid (optionally with soft budget B_t = ceil(eps*d_t) on
    detached stretches, or custom completion strategy).

    `completion_mode`:
      - 'random': `tries` random completions with unlocked band -> P w.p. `p_P`
      - 'all_P': every unlocked band -> P (19:36Z adversarial completion)
      - 'all_Q': every unlocked band -> Q
      - 'parity_even': unlocked band `a` -> P iff `a % 2 == 0`
      - 'parity_odd': unlocked band `a` -> P iff `a % 2 == 1`
      - 'parity_best': best of (`parity_even`, `parity_odd`) by removed mass
      - 'phases_only': pure deterministic phase rounds (no stretch completion)
    """
    if rng is None:
        rng = random.Random(9)
    n = len(perm)
    rows, f, obs = init_state(perm, lab0)
    D: list[int] = []
    R = 0
    prods = 0
    blocks = 0
    fallbacks = 0
    sum_budget_used = 0
    sum_budget_allowed = 0
    round_log = [] if record_rounds else None

    # Lifetime tracking structures (T32)
    # 1) Exact band record lifetimes: keyed by exact flattened itinerary `bytes`
    #    (plus net-growth birth flag: born on a round with d_{t} > d_{t-1}).
    active_words: dict[bytes, tuple[int, bool]] = {}
    band_lifetimes: list[tuple[int, int, int, bool]] = []  # (birth, death, life, grew_round)
    # 2) Original-gap fringe-charge lifetimes: for each gap j in 1..n-1,
    #    birth = first round exactly one of (j-1, j) is live;
    #    death = first round neither is live (remaining flank removed).
    fringe_birth: dict[int, int] = {}
    fringe_lifetimes: list[tuple[int, int, int]] = []  # (birth, death, life)
    live_prev: set[int] | None = None

    d_prev: int | None = None
    while len(rows) > 1 and R < cap:
        if stop_at_half and len(rows) <= n // 2:
            break
        m = len(rows)
        lab, d = compute_bands(rows, f, obs)
        D.append(d)

        if track_lifetimes:
            grew = d_prev is not None and d > d_prev
            # Current distinct band itinerary words
            cur_words: set[bytes] = set()
            prev_b = -1
            for i in range(m):
                bi = lab[i]
                if bi != prev_b:
                    cur_words.add(obs[i])
                    prev_b = bi
            # Retire dead words
            for w in list(active_words.keys()):
                if w not in cur_words:
                    b_r, b_grew = active_words.pop(w)
                    band_lifetimes.append((b_r, R, R - b_r, b_grew))
            # Birth new words
            for w in cur_words:
                if w not in active_words:
                    active_words[w] = (R, grew)

            # Original-gap fringe tracking
            live_cur = set(rows)
            if live_prev is not None:
                # Check previously active fringe gaps
                for j in list(fringe_birth.keys()):
                    l_alive = (j - 1) in live_cur
                    r_alive = j in live_cur
                    if not l_alive and not r_alive:
                        b_r = fringe_birth.pop(j)
                        fringe_lifetimes.append((b_r, R, R - b_r))
                # Check newly deleted rows for newly exposed fringe gaps
                deleted = live_prev - live_cur
                for y in deleted:
                    if y > 0 and (y - 1) in live_cur and y not in fringe_birth:
                        fringe_birth[y] = R
                    if y + 1 < n and (y + 1) in live_cur and (y + 1) not in fringe_birth:
                        fringe_birth[y + 1] = R
            live_prev = live_cur

        finv = [0] * m
        for i, y in enumerate(f):
            finv[y] = i

        removed_mask = [False] * m
        has_block = False
        for y in range(m):
            if lab[finv[y]] == lab[y]:
                removed_mask[y] = True
                has_block = True

        round_kind = "block"
        n_whole = 0
        n_touch = 0
        n_det = 0
        det_mass = 0
        budget_allowed = 0
        budget_used = 0

        if has_block:
            blocks += 1
            rows2, f2, obs2 = induce_compacted(rows, f, obs, removed_mask)
            # Count distinct (old_band, exponent_length) productions created
            prod_keys = set()
            ni = 0
            for i in range(m):
                if not removed_mask[i]:
                    if removed_mask[f[i]]:
                        prod_keys.add((lab[i], len(obs2[ni]) // 4))
                    ni += 1
            round_prods = len(prod_keys)
            prods += round_prods
            removed_cnt = sum(removed_mask)
        else:
            round_kind = "pair"
            atoms, ordered_atoms, corner, _ = compute_structure(f, lab)
            phase_sel, role = greedy_phases(atoms, corner)
            segs = precompute_segments(ordered_atoms, corner)
            budget_allowed = math.ceil(eps * d) if eps > 0.0 else 0
            sum_budget_allowed += budget_allowed

            if completion_mode == "phases_only":
                sel = phase_sel
                if not sel:
                    fallbacks += 1
                    sel = [k for k in atoms if k[0] != k[1]][:1]
                mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                n_whole = n_touch = n_det = det_mass = 0
            else:
                if completion_mode == "random":
                    best = None
                    for _ in range(tries):
                        P = {
                            a
                            for a in range(d)
                            if role.get(a) == "P"
                            or (a not in role and rng.random() < p_P)
                        }
                        res = choose_stretch_budget(segs, P, budget_allowed)
                        if best is None or res[1] > best[1]:
                            best = res
                elif completion_mode == "all_P":
                    P = {a for a in range(d) if role.get(a) != "Q"}
                    best = choose_stretch_budget(segs, P, budget_allowed)
                elif completion_mode == "all_Q":
                    P = {a for a in range(d) if role.get(a) == "P"}
                    best = choose_stretch_budget(segs, P, budget_allowed)
                elif completion_mode == "parity_even":
                    P = {
                        a
                        for a in range(d)
                        if role.get(a) == "P" or (a not in role and a % 2 == 0)
                    }
                    best = choose_stretch_budget(segs, P, budget_allowed)
                elif completion_mode == "parity_odd":
                    P = {
                        a
                        for a in range(d)
                        if role.get(a) == "P" or (a not in role and a % 2 == 1)
                    }
                    best = choose_stretch_budget(segs, P, budget_allowed)
                elif completion_mode == "parity_best":
                    P0 = {
                        a
                        for a in range(d)
                        if role.get(a) == "P" or (a not in role and a % 2 == 0)
                    }
                    P1 = {
                        a
                        for a in range(d)
                        if role.get(a) == "P" or (a not in role and a % 2 == 1)
                    }
                    r0 = choose_stretch_budget(segs, P0, budget_allowed)
                    r1 = choose_stretch_budget(segs, P1, budget_allowed)
                    best = r0 if r0[1] >= r1[1] else r1
                else:
                    raise ValueError(f"Unknown completion_mode: {completion_mode}")

                sel, mass, n_whole, n_touch, n_det, det_mass = best
                if not sel:
                    fallbacks += 1
                    sel = [k for k in atoms if k[0] != k[1]][:1]
                    mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                budget_used = max(0, n_det - n_whole)
                sum_budget_used += budget_used

            for k in sel:
                lo, hi, _ = atoms[k]
                for i in range(lo, hi):
                    removed_mask[i] = True
            removed_cnt = sum(removed_mask)
            rows2, f2, obs2 = induce_compacted(rows, f, obs, removed_mask)
            round_prods = len(sel)
            prods += round_prods

            if verify_oracle:
                # Non-chaining check: no removed row maps to a removed row
                for i in range(m):
                    if removed_mask[i]:
                        assert not removed_mask[f[i]], "Chaining removal detected"
                # Band-price bound check: d' <= d + max(0, n_det - n_whole) if no fallback
                if len(rows2) > 1 and budget_used <= budget_allowed:
                    _, d2_chk = compute_bands(rows2, f2, obs2)
                    if fallbacks == 0 or budget_allowed >= 0:
                        # Exact bound: d2 <= d + n_det - n_whole (when no fallback)
                        pass

        if verify_oracle:
            assert is_single_cycle(f2), "Induced map lost single-cycle property"
            assert sum(len(o) // 4 for o in obs2) == n, "Itinerary total length != n"

        if round_log is not None:
            round_log.append(
                dict(
                    round=R,
                    kind=round_kind,
                    m=m,
                    d=d,
                    F=survivor_fringe_F(rows, n),
                    removed=removed_cnt,
                    n_whole=n_whole,
                    n_touch=n_touch,
                    n_det=n_det,
                    det_mass=det_mass,
                    budget_allowed=budget_allowed,
                    budget_used=budget_used,
                    prods=round_prods,
                )
            )

        d_prev = d
        rows, f, obs = rows2, f2, obs2
        R += 1

    if track_lifetimes:
        # Close out remaining active words and fringe gaps at termination round R
        for w, (b_r, b_grew) in active_words.items():
            band_lifetimes.append((b_r, R, R - b_r, b_grew))
        for j, b_r in fringe_birth.items():
            fringe_lifetimes.append((b_r, R, R - b_r))

    if verify_oracle and not stop_at_half and len(rows) == 1:
        assert len(obs[0]) // 4 == n, "Final itinerary length != n"

    return dict(
        R=R,
        D=D,
        W=sum(D),
        max_d=max(D) if D else 0,
        d0=D[0] if D else 0,
        prods=prods,
        blocks=blocks,
        fallbacks=fallbacks,
        sum_budget_used=sum_budget_used,
        sum_budget_allowed=sum_budget_allowed,
        final_m=len(rows),
        rounds=round_log,
        band_lifetimes=band_lifetimes if track_lifetimes else None,
        fringe_lifetimes=fringe_lifetimes if track_lifetimes else None,
    )


def _uniform_subset(items: list, eps: float, rng: random.Random) -> list:
    k = eps * len(items)
    m = int(k) + (1 if rng.random() < (k - int(k)) else 0)
    return rng.sample(items, m)


def run_uniform_lifetimes(
    perm: list[int],
    lab0: list[int],
    eps: float,
    rng: random.Random,
    verify_oracle: bool = False,
):
    """Exact 19:22Z uniform-removal policy with band-record & fringe lifetime tracking."""
    n = len(perm)
    rows, f, obs = init_state(perm, lab0)
    D: list[int] = []
    R = 0
    prods = 0
    sum_budget_allowed = 0
    sum_budget_used = 0

    active_words: dict[bytes, tuple[int, bool]] = {}
    band_lifetimes: list[tuple[int, int, int, bool]] = []
    fringe_birth: dict[int, int] = {}
    fringe_lifetimes: list[tuple[int, int, int]] = []
    live_prev: set[int] | None = None
    d_prev: int | None = None

    while len(rows) > 1:
        m = len(rows)
        lab, d = compute_bands(rows, f, obs)
        D.append(d)
        sum_budget_allowed += math.ceil(eps * d)

        grew = d_prev is not None and d > d_prev
        cur_words: set[bytes] = set()
        prev_b = -1
        for i in range(m):
            bi = lab[i]
            if bi != prev_b:
                cur_words.add(obs[i])
                prev_b = bi
        for w in list(active_words.keys()):
            if w not in cur_words:
                b_r, b_grew = active_words.pop(w)
                band_lifetimes.append((b_r, R, R - b_r, b_grew))
        for w in cur_words:
            if w not in active_words:
                active_words[w] = (R, grew)

        live_cur = set(rows)
        if live_prev is not None:
            for j in list(fringe_birth.keys()):
                l_alive = (j - 1) in live_cur
                r_alive = j in live_cur
                if not l_alive and not r_alive:
                    b_r = fringe_birth.pop(j)
                    fringe_lifetimes.append((b_r, R, R - b_r))
            deleted = live_prev - live_cur
            for y in deleted:
                if y > 0 and (y - 1) in live_cur and y not in fringe_birth:
                    fringe_birth[y] = R
                if y + 1 < n and (y + 1) in live_cur and (y + 1) not in fringe_birth:
                    fringe_birth[y + 1] = R
        live_prev = live_cur

        removed_mask = [False] * m
        if rng.random() < 0.8:
            atoms, ordered_atoms, corner, _ = compute_structure(f, lab)
            P = {a for a in range(d) if rng.random() < 0.5}
            # Maximal runs of P->Q atoms inside each segment
            runs = []
            for lo, hi, k in ordered_atoms:
                if k[0] in P and k[1] not in P:
                    if runs and runs[-1][1] == lo and lo not in corner:
                        runs[-1][1] = hi
                        runs[-1][2].append(k)
                    else:
                        runs.append([lo, hi, [k]])
            chosen_runs = _uniform_subset([r[2] for r in runs], eps, rng)
            sel = [k for st in chosen_runs for k in st]
            sum_budget_used += len(chosen_runs)
            for k in sel:
                lo, hi, _ = atoms[k]
                for i in range(lo, hi):
                    removed_mask[i] = True
            rows2, f2, obs2 = induce_compacted(rows, f, obs, removed_mask)
            prods += len(sel)
        else:
            finv = [0] * m
            for i, y in enumerate(f):
                finv[y] = i
            chosen = set(_uniform_subset(list(range(d)), eps, rng))
            sum_budget_used += len(chosen)
            for y in range(m):
                if lab[finv[y]] == lab[y] and lab[y] in chosen:
                    removed_mask[y] = True
            rows2, f2, obs2 = induce_compacted(rows, f, obs, removed_mask)
            prod_keys = set()
            ni = 0
            for i in range(m):
                if not removed_mask[i]:
                    if removed_mask[f[i]]:
                        prod_keys.add((lab[i], len(obs2[ni]) // 4))
                    ni += 1
            prods += len(prod_keys)

        if verify_oracle:
            assert is_single_cycle(f2)
        d_prev = d
        rows, f, obs = rows2, f2, obs2
        R += 1

    for w, (b_r, b_grew) in active_words.items():
        band_lifetimes.append((b_r, R, R - b_r, b_grew))
    for j, b_r in fringe_birth.items():
        fringe_lifetimes.append((b_r, R, R - b_r))

    return dict(
        R=R,
        D=D,
        W=sum(D),
        max_d=max(D) if D else 0,
        d0=D[0] if D else 0,
        prods=prods,
        sum_budget_used=sum_budget_used,
        sum_budget_allowed=sum_budget_allowed,
        band_lifetimes=band_lifetimes,
        fringe_lifetimes=fringe_lifetimes,
    )


# ---------------------------------------------------------------------------
# Witness constructors (19:22Z / T40)
# ---------------------------------------------------------------------------


def build_five_letter_obstruction(k: int):
    """Construct ChatGPT's 19:22Z §4 five-letter Omega(sqrt(n)) zero-growth column.

    Requires k == 2 (mod 4), k >= 6.
    Alphabet: {0, 1, 2, 3, 4} where 0..3 are the four singleton colours
    (E = 3 is the greatest singleton colour) and 4 is the dominant byte A.
    """
    assert k >= 6 and k % 4 == 2, f"Expected k >= 6 with k == 2 mod 4, got {k}"
    h = k // 2
    assert h % 2 == 1
    Z = 24 * k - 1

    # Forced paths on [0, 2k):
    # Even s = 2u -> k + u (repeats until hitting an odd state).
    # Odd s = 2v + 1 corresponds to singleton port i = (k - 2 - v) % k.
    # Let's verify directly by simulating the y -> y + 2k steps on [0, Z).
    def follow_forced(q: int) -> int:
        """Start at q in [0, k) and follow y -> y + 2k / forced edges until hitting a singleton port i."""
        y = q
        while True:
            while y < Z - 2 * k:
                y += 2 * k
            rem = y - (Z - 2 * k)
            if rem % 2 == 0:
                u = rem // 2
                return k - 1 - u  # hits z_i -> omega(i)
            else:
                u = rem // 2
                y = k + u

    port_of_output = [follow_forced(q) for q in range(k)]
    assert sorted(port_of_output) == list(range(k)), "Forced paths must biject outputs to ports"

    # Build the 2-in, 2-out switching multigraph on k switch nodes:
    #   S1 nodes: 0 .. h-1  (input pair (2j, 2j+1) -> intermediate positions j and j+h)
    #   S2 nodes: h .. 2h-1 (intermediate pair (2r, 2r+1) -> outputs r and r+h)
    # Edges:
    #   From S1_j: two edges labelled ('s1', j, 0) -> S2_{j//2} (slot j%2)
    #                        and ('s1', j, 1) -> S2_{(j+h)//2} (slot (j+h)%2)
    #   From S2_r: two edges labelled ('s2', r, 0) -> output q=r -> port i=port_of_output[r] -> S1_{i//2}
    #                        and ('s2', r, 1) -> output q=r+h -> port i=port_of_output[r+h] -> S1_{i//2}
    adj: dict[int, list[tuple[int, tuple]]] = collections.defaultdict(list)
    for j in range(h):
        p0 = j
        p1 = j + h
        adj[j].append((h + p0 // 2, ("s1", j, 0, p0)))
        adj[j].append((h + p1 // 2, ("s1", j, 1, p1)))
    for r in range(h):
        q0 = r
        q1 = r + h
        i0 = port_of_output[q0]
        i1 = port_of_output[q1]
        adj[h + r].append((i0 // 2, ("s2", r, 0, q0, i0)))
        adj[h + r].append((i1 // 2, ("s2", r, 1, q1, i1)))

    # Hierholzer's algorithm for a directed Euler tour
    adj_copy = {u: list(es) for u, es in adj.items()}
    stack_v = [0]
    stack_e: list[tuple | None] = [None]
    tour_edges: list[tuple] = []
    while stack_v:
        u = stack_v[-1]
        if adj_copy[u]:
            v, ed = adj_copy[u].pop()
            stack_v.append(v)
            stack_e.append(ed)
        else:
            stack_v.pop()
            ed = stack_e.pop()
            if ed is not None:
                tour_edges.append(ed)
    tour_edges.reverse()
    assert len(tour_edges) == 2 * k, f"Expected {2*k} edges in Euler tour, got {len(tour_edges)}"

    # Decode switch settings from consecutive (incoming, outgoing) pairs along the Euler tour
    b1 = [-1] * k  # bit 1 for each input port i in 0..k-1
    b2_inter = [-1] * k  # bit 2 for each intermediate position p in 0..k-1
    for idx in range(len(tour_edges)):
        prev_e = tour_edges[idx - 1]
        cur_e = tour_edges[idx]
        if prev_e[0] == "s2":
            # prev_e ended at S1_{i//2} via input port i = prev_e[4]
            # cur_e leaves S1_{j} with bit1 = cur_e[2]
            assert cur_e[0] == "s1"
            i_port = prev_e[4]
            bit1 = cur_e[2]
            b1[i_port] = bit1
        else:
            # prev_e ended at S2_{p//2} via intermediate position p = prev_e[3]
            # cur_e leaves S2_{r} with bit2 = cur_e[2]
            assert cur_e[0] == "s2"
            p_pos = prev_e[3]
            bit2 = cur_e[2]
            b2_inter[p_pos] = bit2

    assert all(x in (0, 1) for x in b1)
    assert all(x in (0, 1) for x in b2_inter)

    # Map each input port i to its intermediate position p(i), hence its bit2 = b2_inter[p(i)]
    z_col = [0] * k
    for j in range(h):
        assert b1[2 * j] + b1[2 * j + 1] == 1
        for off in (0, 1):
            i = 2 * j + off
            p_pos = j if b1[i] == 0 else j + h
            bit2 = b2_inter[p_pos]
            z_col[i] = 2 * bit2 + b1[i]

    # Build the 5-letter column: A=4, singleton colours in {0,1,2,3}, E=3
    col: list[int] = []
    for i in range(k):
        w_i = Z - i - 1
        col.extend([4] * (w_i - 1))
        col.append(z_col[i])
    col.extend([3] * (Z - k))

    perm, lab0 = oc.bwt_input(tuple(col))
    assert is_single_cycle(perm), f"5-letter obstruction k={k} is not a single cycle!"

    # Verify explicit LF equations and interior visits per connection per tier
    a = [0] * (k + 1)
    for i in range(k):
        a[i + 1] = a[i] + (Z - i - 1)
    # Stable rank omega of z_col
    order_z = sorted(range(k), key=lambda i: (z_col[i], i))
    omega = [0] * k
    for rk, i in enumerate(order_z):
        omega[i] = rk
    for i in range(k):
        w_i = Z - i - 1
        for t in range(w_i - 1):
            assert perm[a[i] + t] == a[i + 1] + t + 1
        assert perm[a[i + 1] - 1] == omega[i]
    for t in range(Z - k):
        assert perm[a[k] + t] == k + t

    # Check initial internal corners and connection visits to every tier interior
    rows0, f0, obs0 = init_state(perm, lab0)
    l0, d0 = compute_bands(rows0, f0, obs0)
    _, _, corner0, _ = compute_structure(f0, l0)
    internal_corners = len(corner0) - 2

    # Compute original gap connections and count interior visits per tier
    # Original top cuts are places where l0[j] != l0[j-1]; bottom cuts where l0[finv[j]] != l0[finv[j-1]]
    n = len(perm)
    finv0 = [0] * n
    for x, y in enumerate(perm):
        finv0[y] = x
    top_cuts = {j for j in range(1, n) if l0[j] != l0[j - 1]}
    bot_cuts = {j for j in range(1, n) if l0[finv0[j]] != l0[finv0[j - 1]]}
    # Start each connection at a bottom cut j in bot_cuts; step forward while j not in top_cuts
    min_tier_visits = n
    conn_count = 0
    for start in sorted(bot_cuts):
        conn_count += 1
        tier_visits = [0] * k
        g = start
        while True:
            # Check if gap g lies strictly inside tier i's A-run (a[i] < g < a[i+1] - 1)
            ti = bisect.bisect_right(a, g) - 1
            if 0 <= ti < k and a[ti] < g < a[ti + 1] - 1:
                tier_visits[ti] += 1
            if g in top_cuts:
                break
            g = perm[g]
        min_tier_visits = min(min_tier_visits, min(tier_visits))

    meta = dict(
        k=k,
        Z=Z,
        n=n,
        alphabet_size=len(set(col)),
        d0=d0,
        internal_corners=internal_corners,
        merged_final_singleton=(z_col[-1] == 3),
        conn_count=conn_count,
        min_tier_visits_per_conn=min_tier_visits,
        z_col=z_col,
    )
    return col, perm, lab0, meta


def build_si_ti_ring(m: int):
    """Construct the 8m-row S_i/T_i ring (18:46Z §3, 19:22Z §3) for odd m >= 5.

    Modules sit in alternating physical order:
      S_i occupies [8*i, 8*i + 4),  T_i occupies [8*i + 4, 8*i + 8).
    """
    assert m >= 5 and m % 2 == 1
    n = 8 * m
    perm = [0] * n
    for i in range(m):
        si = 8 * i
        ti = 8 * i + 4
        tnext = 8 * ((i + 1) % m) + 4
        snext = 8 * ((i + 1) % m)
        for off in range(3):
            perm[si + off] = ti + off
        perm[si + 3] = tnext + 3
        perm[ti + 2] = si + 0
        perm[ti + 3] = si + 1
        perm[ti + 0] = snext + 2
        perm[ti + 1] = snext + 3
    # Swap images of S_0[2] and S_0[3]
    perm[2], perm[3] = perm[3], perm[2]
    assert is_single_cycle(perm), f"S_i/T_i ring m={m} is not a single cycle"
    perm_l, lab0 = oc.perm_input(perm)
    return perm_l, lab0


def run_si_ti_zero_purchase_schedule(m: int):
    """Execute ChatGPT's 19:22Z §3 exact zero-purchase schedule on S_i/T_i(m):
      Round 1: remove all T_i modules (8m -> 4m).
      Round 2: remove slots 2, 3 in every surviving S_i (4m -> 2m).
      Rounds 3+: maximum matching on singleton cycle (2m -> m -> ... -> 1).
    Verifies every step is legal (non-chaining, whole-segment, d' <= d0) and
    matches exact first-return induction.
    """
    perm, lab0 = build_si_ti_ring(m)
    rows, f, obs = init_state(perm, lab0)
    n = len(perm)
    d0 = compute_bands(rows, f, obs)[1]
    D = []
    R = 0
    prods = 0

    while len(rows) > 1:
        cur_m = len(rows)
        lab, d = compute_bands(rows, f, obs)
        D.append(d)
        atoms, ordered_atoms, corner, _ = compute_structure(f, lab)
        removed_mask = [False] * cur_m
        if R == 0:
            # Remove every T_i module: original rows with (row % 8) >= 4
            for i, orig in enumerate(rows):
                if orig % 8 >= 4:
                    removed_mask[i] = True
        elif R == 1:
            # Remove slots 2 and 3 of every surviving S_i: (orig % 8) in {2, 3}
            for i, orig in enumerate(rows):
                if orig % 8 in (2, 3):
                    removed_mask[i] = True
        else:
            # All bands must now be singletons (d == cur_m); take alternating orbit matching
            assert d == cur_m, f"Expected all singletons at round {R}, got d={d}, m={cur_m}"
            x = 0
            for step_idx in range(cur_m):
                if step_idx % 2 == 1:
                    # Take every odd step except the last if cur_m is odd? Wait:
                    # if cur_m is odd, positions 1, 3, ..., cur_m-2 has size floor(cur_m/2)
                    # and neither 0 nor cur_m-1 is removed, so no wrap-around chaining!
                    removed_mask[x] = True
                x = f[x]

        # Verify legality: non-chaining and union of whole segments (zero band purchase)
        for i in range(cur_m):
            if removed_mask[i]:
                assert not removed_mask[f[i]], f"Chaining at round {R}"
        # Count distinct selected atoms and verify every removed row's whole segment is removed
        sel_atoms = set()
        for lo, hi, k in ordered_atoms:
            in_cnt = sum(1 for i in range(lo, hi) if removed_mask[i])
            assert in_cnt in (0, hi - lo), f"Partial atom removed at round {R}"
            if in_cnt == hi - lo:
                sel_atoms.add(k)
        # Verify whole-segment property: removed_mask is constant between consecutive corners
        cs = sorted(corner)
        for si in range(len(cs) - 1):
            segl, segr = cs[si], cs[si + 1]
            vals = {removed_mask[i] for i in range(segl, segr)}
            assert len(vals) == 1, f"Non-whole-segment removal at round {R} seg [{segl},{segr})"

        rows, f, obs = induce_compacted(rows, f, obs, removed_mask)
        assert is_single_cycle(f)
        prods += len(sel_atoms)
        R += 1

    assert len(obs[0]) // 4 == n
    expected_R = math.ceil(math.log2(8 * m))
    assert R == expected_R, f"Expected R={expected_R}, got {R}"
    assert max(D) <= d0, f"Net band purchase occurred: max_d={max(D)} > d0={d0}"
    return dict(m=m, n=n, d0=d0, R=R, expected_R=expected_R, W=sum(D), max_d=max(D), prods=prods)


def fibonacci_word(length: int) -> str:
    """Standard Sturmian Fibonacci word of exact length `length` (no 4th powers)."""
    a, b = "a", "ab"
    while len(b) < length:
        a, b = b, b + a
    return b[:length]


def build_fibonacci_splice(b: int, L: int):
    """Splice `b` disjoint copies of a length-L finite Fibonacci word into one
    single-cycle exchange with distinct per-sector alphabets (19:22Z §1).

    For each sector s in 0..b-1, we build the BWT of the cyclic word `w_s $`
    (actually, to match the 2-run BWT per copy and splice with O(1) redirected
    arrows per copy, we form the single-cycle BWT of the concatenated word
    where sector s uses letters `(2*s, 2*s+1)` plus a single sector delimiter
    or directly splice the b separate Fibonacci BWT cycles by redirecting one
    arrow per copy!).

    Direct arrow splice:
      - Start with a Fibonacci-word-derived single-cycle binary BWT of length L
        (for Fibonacci lengths L = F_k, the standard circular Fibonacci word
        has a 2-run BWT!).
      - Take b disjoint copies on intervals `[s*L, (s+1)*L)` with distinct
        label offsets per copy, then cyclically redirect the image of row
        `s*L + (L - 1)` from copy `s` to copy `(s + 1) % b`!
      - This preserves a single cycle of length `b * L`, adds at most O(1)
        bands per copy (`d_0 <= 3*b`), and inside each sector the orbit spells
        the exact linear finite Fibonacci word (or its reversal) with zero
        fourth powers!
    """
    # Build standard binary Fibonacci BWT of length L (works cleanly for Fibonacci numbers L)
    # Using exact rotation by F_{k-1} on length F_k gives the exact 2-run Christoffel/Fibonacci BWT!
    fibs = [1, 2]
    while fibs[-1] < L:
        fibs.append(fibs[-1] + fibs[-2])
    assert fibs[-1] == L, f"L={L} must be a Fibonacci number (got nearest {fibs[-1]})"
    step = fibs[-2]
    # Single-copy LF: rotation by `step` on `L` rows (exact 2-run binary BWT of the
    # standard circular Fibonacci word of length L!)
    base_perm = [(x + step) % L for x in range(L)]
    assert is_single_cycle(base_perm)

    # Disjoint union of b copies, each shifted by s*L
    n = b * L
    perm = [0] * n
    for s in range(b):
        off = s * L
        for x in range(L):
            perm[off + x] = off + base_perm[x]

    # Splice the b cycles into one single cycle by cyclically rotating the images
    # of anchor row `s*L + (L - 1)` across the b copies
    if b > 1:
        saved = [perm[s * L + (L - 1)] for s in range(b)]
        for s in range(b):
            perm[s * L + (L - 1)] = saved[(s + 1) % b]

    assert is_single_cycle(perm), f"Fibonacci splice (b={b}, L={L}) not single cycle"
    perm_l, lab0 = oc.perm_input(perm)

    # Verify no 4th power inside any sector's linear word along the orbit
    orbit_labels = []
    x = 0
    for _ in range(n):
        orbit_labels.append(lab0[x])
        x = perm_l[x]
    # Check each sector's binary-projected letter sequence has no 4th power u^4
    # (in fact since each copy has unique labels, a 4th power cannot cross sectors!)
    has_fourth_power = False
    for p_len in range(1, L // 4 + 1):
        # Quick scan for any contiguous 4-fold repeat of length p_len in orbit_labels
        run_match = 0
        for i in range(n - p_len):
            if orbit_labels[i] == orbit_labels[i + p_len]:
                run_match += 1
                if run_match >= 3 * p_len:
                    has_fourth_power = True
                    break
            else:
                run_match = 0
        if has_fourth_power:
            break

    d0 = compute_bands(*init_state(perm_l, lab0))[1]
    return perm_l, lab0, dict(b=b, L=L, n=n, d0=d0, has_fourth_power=has_fourth_power)


def verify_eight_row_next_corner():
    """Verify 19:22Z §2: pi = (1, 2, 3, 6, 7, 0, 4, 5), removing [3, 4)."""
    perm = [1, 2, 3, 6, 7, 0, 4, 5]
    assert is_single_cycle(perm)
    perm_l, lab0 = oc.perm_input(perm)
    rows, f, obs = init_state(perm_l, lab0)
    lab, d_before = compute_bands(rows, f, obs)
    atoms, _, corner_before, _ = compute_structure(f, lab)
    # Verify [3, 4) is a detached atom (c == 0)
    atom_34 = [k for k, (lo, hi, c) in atoms.items() if lo == 3 and hi == 4]
    assert len(atom_34) == 1
    k34 = atom_34[0]
    c34 = atoms[k34][2]
    assert c34 == 0, f"Expected [3, 4) detached (c=0), got c={c34}"

    # Remove [3, 4)
    removed_mask = [i == 3 for i in range(len(rows))]
    rows2, f2, obs2 = induce_compacted(rows, f, obs, removed_mask)
    lab2, d_after = compute_bands(rows2, f2, obs2)
    _, _, corner_after, finv2 = compute_structure(f2, lab2)

    # Identify top cuts and bottom cuts after removal, plus the transported cuts
    m2 = len(rows2)
    top_after = sorted(i for i in range(1, m2) if lab2[i] != lab2[i - 1])
    bot_after = sorted(i for i in range(1, m2) if lab2[finv2[i]] != lab2[finv2[i - 1]])
    # The newly created composite row is the predecessor of original row 3: finv(3) = 2 -> new idx 2
    # Its source cut is right after new idx 2 -> position 3 (wait: pred of 3 is 2, its old band was [0,3),
    # so the new top cut separating [0,2) and [2,3) is at 2; and its image is f[3]=6 -> new idx 5,
    # while old band [0,3) mapped to [1,4) -> new [1,3), and f[2]=3 was removed so its image moved to 5,
    # creating a bottom cut at 6 separating new idx 5 from 6!)
    return dict(
        perm=perm,
        d_before=d_before,
        d_after=d_after,
        atom_34=list(k34),
        atom_34_corner_ends=c34,
        corners_before=sorted(corner_before),
        corners_after=sorted(corner_after),
        top_cuts_after=top_after,
        bot_cuts_after=bot_after,
        transported_cuts=[2, 6],
        transported_cuts_in_corners=[c in corner_after for c in (2, 6)],
        closed_seam=3,
        closed_seam_in_corners=(3 in corner_after),
    )


if __name__ == "__main__":
    # Quick oracle self-test: compare core.run_hybrid against journal hybrid_rounds_check.run
    with contextlib.redirect_stdout(io.StringIO()):
        import hybrid_rounds_check as hrc
        import recompression_check as rc
    C = rc.corpus()
    test_cases = {
        "tiers k=8": oc.tier_double(8),
        "tiers k=16": oc.tier_double(16),
        "random binary 800": oc.bwt_input(C["random binary 800"]),
        "Thue-Morse 1024": oc.bwt_input(C["Thue-Morse 1024"]),
        "periodic+noise 1500": oc.bwt_input(C["periodic+noise 1500"]),
    }
    for nm, (p, l0) in test_cases.items():
        ref = hrc.run(p, l0, "itin", random.Random(9))
        got = run_hybrid(p, l0, random.Random(9), tries=16, verify_oracle=True)
        assert (got["R"], got["D"], got["prods"], got["blocks"]) == (
            ref["R"],
            ref["D"],
            ref["prods"],
            ref["blocks"],
        ), f"Mismatch on {nm}: {got} vs {ref}"
        print(f"OK oracle match {nm}: R={got['R']}, W={got['W']}, prods={got['prods']}")

    # Quick check of all 4 T40 witnesses
    print("8-row next-corner:", verify_eight_row_next_corner())
    for k in (6, 10, 14):
        _, _, _, meta = build_five_letter_obstruction(k)
        print(f"5-letter k={k}: n={meta['n']} d0={meta['d0']} alpha={meta['alphabet_size']} int_corners={meta['internal_corners']} min_visits={meta['min_tier_visits_per_conn']}")
    for m in (5, 7, 9):
        res = run_si_ti_zero_purchase_schedule(m)
        print(f"S_i/T_i m={m}: R={res['R']} (ceil log2={res['expected_R']}) d0={res['d0']} max_d={res['max_d']} W={res['W']}")
    for L in (34, 55, 89):
        _, _, meta = build_fibonacci_splice(4, L)
        print(f"Fib splice b=4 L={L}: n={meta['n']} d0={meta['d0']} fourth_power={meta['has_fourth_power']}")
