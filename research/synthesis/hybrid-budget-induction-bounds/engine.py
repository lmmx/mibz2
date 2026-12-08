"""Exact itinerary-band induction engine, soft-budgeted hybrid policies, and independent original-cycle oracle.

Implements:
- Exact flattened original-label itinerary tracking (using packed 4-byte integers per original label,
  which preserves exact word equality and itinerary coalescence h_t > 0).
- Independent original-cycle oracle recomputing first returns directly from (perm, lab0).
- Policies:
  * phases: deterministic greedy end phases (matching phase_rounds.py).
  * stretch: best of `tries` random bipartitions with full stretch rule (matching observable_recompression_check.py).
  * hybrid (block_free): 19:01Z hybrid_rounds_check.run extended with soft pair budget B_t = ceil(eps * d_t);
    matches hybrid_rounds_check.run bit-for-bit at eps = 0.
  * hybrid (budgeted_all): T31/T36 strict soft budget where splitting block rounds (v > 0) also draw from
    B_t = ceil(eps * d_t) and compete by removed mass with budgeted pair rounds, guaranteeing d_{t+1} - d_t <= B_t
    on every non-fallback round.
  * hybrid with completion='all_p': deterministic all-P completion of unlocked bands (19:36Z stress test).
  * uniform: 19:22Z equal-probability removal policy (matching uniform_removal_check.py) for counterexample controls.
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
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[3]
JOURNAL_DIR = REPO_ROOT / "docs" / "journal" / "2026-12-08-routing-and-spelling"
if str(JOURNAL_DIR) not in sys.path:
    sys.path.insert(0, str(JOURNAL_DIR))


def _pack_label(label: int) -> bytes:
    return struct.pack("<I", label)


def unpack_word(word: bytes) -> tuple[int, ...]:
    """Decode a packed 4-byte-per-label itinerary back into a tuple of original label IDs."""
    n = len(word) // 4
    return struct.unpack(f"<{n}I", word)


def single_cycle(perm: list[int]) -> bool:
    """Return True iff perm is a single cycle covering all 0..len(perm)-1."""
    n = len(perm)
    if n == 0:
        return False
    x = 0
    seen = 1
    while perm[x] != 0:
        x = perm[x]
        seen += 1
        if seen > n:
            return False
    return seen == n


def perm_input(perm: list[int]) -> tuple[list[int], list[int]]:
    """Return (perm, lab) where lab numbers maximal translation bands in top order."""
    lab: list[int] = []
    b = 0
    for x in range(len(perm)):
        if x > 0 and perm[x] != perm[x - 1] + 1:
            b += 1
        lab.append(b)
    return list(perm), lab


def lf_of(col: tuple | list | str) -> list[int]:
    """Compute the stable LF permutation of a BWT column."""
    order = sorted(range(len(col)), key=lambda i: (col[i], i))
    lf = [0] * len(col)
    for r, i in enumerate(order):
        lf[i] = r
    return lf


def bwt_input(col: tuple | list | str) -> tuple[list[int], list[int]]:
    """Return (lf, lab) for a BWT column with maximal equal-letter run labels."""
    lf = lf_of(col)
    lab: list[int] = []
    b = -1
    prev = object()
    for c in col:
        if c != prev:
            b += 1
            prev = c
        lab.append(b)
    return lf, lab


def floor_r2(perm: list[int], lab: list[int]) -> int:
    """Compute the distinct-adjacent-pair production lower bound r_2 - 1 along the orbit."""
    n = len(perm)
    w = []
    x = 0
    for _ in range(n):
        w.append(lab[x])
        x = perm[x]
    return len({(w[i], w[(i + 1) % n]) for i in range(n)}) - 1


def init_state(
    perm: list[int], lab0: list[int]
) -> tuple[list[int], dict[int, int], dict[int, bytes]]:
    """Initialise live rows, map f, and packed original-label itineraries."""
    rows = list(range(len(perm)))
    f = {x: perm[x] for x in rows}
    obs = {x: _pack_label(lab0[x]) for x in rows}
    return rows, f, obs


def bands_of(
    rows: list[int], f: dict[int, int], obs: dict[int, bytes]
) -> tuple[dict[int, int], int]:
    """Partition live rows into maximal itinerary-preserving translation bands."""
    pos = {x: i for i, x in enumerate(rows)}
    lab: dict[int, int] = {}
    b = 0
    prev_img = -2
    prev_obs = b""
    for i, x in enumerate(rows):
        img = pos[f[x]]
        ox = obs[x]
        if i > 0 and (img != prev_img + 1 or ox != prev_obs):
            b += 1
        lab[x] = b
        prev_img = img
        prev_obs = ox
    return lab, b + 1


def induce(
    rows: list[int],
    f: dict[int, int],
    obs: dict[int, bytes],
    removed: set[int],
) -> tuple[list[int], dict[int, int], dict[int, bytes]]:
    """Compute the first-return induced permutation and concatenated itineraries on retained rows."""
    keep = [x for x in rows if x not in removed]
    g: dict[int, int] = {}
    o: dict[int, bytes] = {}
    for x in keep:
        y = f[x]
        if y not in removed:
            g[x] = y
            o[x] = obs[x]
        else:
            parts = [obs[x]]
            while y in removed:
                parts.append(obs[y])
                y = f[y]
            g[x] = y
            o[x] = b"".join(parts)
    return keep, g, o


def oracle_first_return(
    perm: list[int],
    lab0: list[int],
    keep: list[int],
) -> tuple[dict[int, int], dict[int, bytes]]:
    """Independent oracle recomputing first return and exact flattened itinerary directly from (perm, lab0)."""
    keep_set = set(keep)
    g: dict[int, int] = {}
    o: dict[int, bytes] = {}
    for x in keep:
        parts = [_pack_label(lab0[x])]
        y = perm[x]
        steps = 1
        while y not in keep_set:
            parts.append(_pack_label(lab0[y]))
            y = perm[y]
            steps += 1
            if steps > len(perm):
                raise AssertionError("Oracle cycle failure: non-returning orbit")
        g[x] = y
        o[x] = b"".join(parts)
    # Verify single cycle on keep
    if keep:
        cur = keep[0]
        cnt = 1
        while g[cur] != keep[0]:
            cur = g[cur]
            cnt += 1
            if cnt > len(keep):
                raise AssertionError("Oracle cycle failure: cycle exceeds |keep|")
        if cnt != len(keep):
            raise AssertionError(f"Oracle cycle failure: cycle length {cnt} != {len(keep)}")
    return g, o


def structure(
    rows: list[int],
    f: dict[int, int],
    lab: dict[int, int],
) -> tuple[dict[tuple[int, int], tuple[int, int, int]], set[int], dict[int, int], dict[int, int]]:
    """Compute atoms, corners, inverse map, and row positions for the current band state."""
    m = len(rows)
    pos = {x: i for i, x in enumerate(rows)}
    finv = {y: x for x, y in f.items()}
    top = {i for i in range(1, m) if lab[rows[i]] != lab[rows[i - 1]]}
    bot = {i for i in range(1, m) if lab[finv[rows[i]]] != lab[finv[rows[i - 1]]]}
    corner = (top & bot) | {0, m}
    at: dict[tuple[int, int], list[int]] = collections.defaultdict(list)
    for y in rows:
        at[(lab[finv[y]], lab[y])].append(pos[y])
    atoms: dict[tuple[int, int], tuple[int, int, int]] = {}
    for k, pts in at.items():
        lo, hi = min(pts), max(pts) + 1
        assert hi - lo == len(pts), f"Non-contiguous atom {k}: {pts}"
        atoms[k] = (lo, hi, (lo in corner) + (hi in corner))
    return atoms, corner, finv, pos


def phases(
    rows: list[int],
    f: dict[int, int],
    lab: dict[int, int],
    atoms: dict[tuple[int, int], tuple[int, int, int]],
    corner: set[int],
) -> list[tuple[int, int]]:
    """Exact copy of phase_rounds.phases."""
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
                p = atoms[k][0] if side == "left" else atoms[k][1]
                while True:
                    nk = at_hi.get(p) if side == "left" else at_lo.get(p)
                    if nk is None or p in corner or nk[share] != key:
                        break
                    run.append(nk)
                    p = atoms[nk][0] if side == "left" else atoms[nk][1]
                if any(a == b for a, b in run):
                    continue
                srcs = {a for a, _ in run}
                tgts = {b for _, b in run}
                if srcs & tgts:
                    continue
                cand.append((sum(atoms[x][1] - atoms[x][0] for x in run), run, srcs, tgts))
    cand.sort(key=lambda t: -t[0])
    role: dict[int, str] = {}
    sel: set[tuple[int, int]] = set()
    for _mass, run, srcs, tgts in cand:
        if any(role.get(a) == "Q" for a in srcs) or any(role.get(b) == "P" for b in tgts):
            continue
        for a in srcs:
            role[a] = "P"
        for b in tgts:
            role[b] = "Q"
        sel |= set(run)
    return list(sel)


def roles_of(sel: list[tuple[int, int]]) -> dict[int, str]:
    """Extract source ('P') and target ('Q') band roles committed by a phase selection."""
    role: dict[int, str] = {}
    for a, b in sel:
        role[a] = "P"
        role[b] = "Q"
    return role


def choose_budgeted(
    atoms: dict[tuple[int, int], tuple[int, int, int]],
    corner: set[int],
    P: set[int],
    budget: int = 0,
    policy: str = "stretch",
) -> tuple[list[tuple[int, int]], dict[str, int]]:
    """Select stretches under exact soft budget `budget` (#interior - #whole <= budget)."""
    cand = sorted((lo, hi, k) for k, (lo, hi, _c) in atoms.items() if k[0] in P and k[1] not in P)
    if policy == "full":
        return [k for _, _, k in cand], {
            "whole": 0,
            "touch": 0,
            "interior_avail": 0,
            "interior_taken": 0,
        }
    if policy == "c1":
        return [k for _, _, k in cand if atoms[k][2] >= 1], {
            "whole": 0,
            "touch": 0,
            "interior_avail": 0,
            "interior_taken": 0,
        }

    cs = sorted(corner)
    runs: list[list] = []
    for lo, hi, k in cand:
        if runs and runs[-1][1] == lo and lo not in corner:
            runs[-1][1] = hi
            runs[-1][2].append(k)
        else:
            runs.append([lo, hi, [k]])

    whole: list[list[tuple[int, int]]] = []
    touch: list[list[tuple[int, int]]] = []
    interior: list[list[tuple[int, int]]] = []
    for lo, hi, ks in runs:
        i = bisect.bisect_right(cs, lo) - 1
        segl, segr = cs[i], cs[i + 1]
        if lo == segl and hi == segr:
            whole.append(ks)
        elif lo == segl or hi == segr:
            touch.append(ks)
        else:
            interior.append(ks)

    interior.sort(key=lambda ks: sum(atoms[k][1] - atoms[k][0] for k in ks), reverse=True)
    cap = len(whole) + budget
    taken_interior = interior[:cap]
    out = [k for ks in whole + touch for k in ks]
    for ks in taken_interior:
        out.extend(ks)
    meta = {
        "whole": len(whole),
        "touch": len(touch),
        "interior_avail": len(interior),
        "interior_taken": len(taken_interior),
        "net_stretch_price": len(taken_interior) - len(whole),
    }
    return out, meta


def self_band_records(
    rows: list[int],
    f: dict[int, int],
    lab: dict[int, int],
    d: int,
) -> list[dict]:
    """Exact self-overlapping band descriptors: width w, shift s, quotient q, remainder v, price 1_{v>0}, removed rows."""
    pos = {x: i for i, x in enumerate(rows)}
    src_lo = [len(rows)] * d
    src_hi = [-1] * d
    for i, x in enumerate(rows):
        b = lab[x]
        if i < src_lo[b]:
            src_lo[b] = i
        if i + 1 > src_hi[b]:
            src_hi[b] = i + 1
    out = []
    for b in range(d):
        lo, hi = src_lo[b], src_hi[b]
        w = hi - lo
        if w <= 1:
            continue
        img_lo = pos[f[rows[lo]]]
        img_hi = img_lo + w
        ov_lo = max(lo, img_lo)
        ov_hi = min(hi, img_hi)
        if ov_lo < ov_hi:
            s = abs(img_lo - lo)
            assert 0 < s < w
            q, v = divmod(w, s)
            removed_rows = {rows[i] for i in range(ov_lo, ov_hi)}
            out.append(
                {
                    "band": b,
                    "w": w,
                    "s": s,
                    "q": q,
                    "v": v,
                    "mass": w - s,
                    "price": 1 if v > 0 else 0,
                    "rows": removed_rows,
                }
            )
    return out


def compute_budget(d: int, eps: float) -> int:
    """Return the per-round soft band purchase budget ceil(eps * d) (0 when eps <= 0)."""
    if eps <= 0.0:
        return 0
    return math.ceil(eps * d)


def run_policy(
    perm: list[int],
    lab0: list[int],
    policy: str = "hybrid",
    eps: float = 0.0,
    variant: str = "block_free",
    completion: str = "random",
    rng: random.Random | None = None,
    tries: int = 16,
    verify_oracle: bool = False,
    record_trace: bool = False,
    cap: int = 10**6,
    stop_at_rows: int = 1,
) -> dict:
    """Run itinerary-band induction under the specified policy and return full metrics."""
    if rng is None:
        rng = random.Random(9)
    rows, f, obs = init_state(perm, lab0)
    n = len(perm)
    d0 = max(lab0) + 1
    D: list[int] = []
    M: list[int] = []
    trace: list[dict] = []
    R = 0
    prods = 0
    block_rounds = 0
    pair_rounds = 0
    fallbacks = 0
    max_price_violation = 0
    budget_purchases_total = 0

    while len(rows) > stop_at_rows and R < cap:
        lab, d = bands_of(rows, f, obs)
        D.append(d)
        M.append(len(rows))
        finv = {y: x for x, y in f.items()}
        B_t = compute_budget(d, eps)

        self_recs = self_band_records(rows, f, lab, d)
        has_block = len(self_recs) > 0

        round_kind = ""
        U: set[int] = set()
        sel_atoms: list[tuple[int, int]] = []
        used_fallback = False
        pred_price = 0
        sel_P: set[int] | None = None

        if policy == "phases":
            if has_block:
                round_kind = "block"
                for rec in self_recs:
                    U |= rec["rows"]
                pred_price = sum(rec["price"] for rec in self_recs)
            else:
                round_kind = "pair"
                atoms, corner, _, _ = structure(rows, f, lab)
                sel_atoms = phases(rows, f, lab, atoms, corner)
                if not sel_atoms:
                    used_fallback = True
                    sel_atoms = [k for k in atoms if k[0] != k[1]][:1]
                U = {rows[i] for k in sel_atoms for i in range(atoms[k][0], atoms[k][1])}
                sel_P = {a for a, _ in sel_atoms}
                pred_price = 0 if not used_fallback else 1

        elif policy == "stretch":
            if has_block:
                round_kind = "block"
                for rec in self_recs:
                    U |= rec["rows"]
                pred_price = sum(rec["price"] for rec in self_recs)
            else:
                round_kind = "pair"
                atoms, corner, _, _ = structure(rows, f, lab)
                best = None
                for _ in range(tries):
                    P = {a for a in range(d) if rng.random() < 0.5}
                    sel, meta = choose_budgeted(atoms, corner, P, budget=B_t, policy="stretch")
                    mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                    if best is None or mass > best[0]:
                        best = (mass, sel, P, meta)
                assert best is not None
                if best[0] == 0:
                    used_fallback = True
                    for _ in range(tries):
                        P = {a for a in range(d) if rng.random() < 0.5}
                        sel, meta = choose_budgeted(atoms, corner, P, budget=B_t, policy="full")
                        mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                        if mass > best[0]:
                            best = (mass, sel, P, meta)
                    if best[0] == 0:
                        k0 = next(k for k in atoms if k[0] != k[1])
                        best = (
                            atoms[k0][1] - atoms[k0][0],
                            [k0],
                            {k0[0]},
                            {"net_stretch_price": 1},
                        )
                sel_atoms = best[1]
                sel_P = best[2]
                pred_price = best[3].get("net_stretch_price", 0)
                U = {rows[i] for k in sel_atoms for i in range(atoms[k][0], atoms[k][1])}

        elif policy == "hybrid":
            if variant == "block_free" and has_block:
                round_kind = "block"
                for rec in self_recs:
                    U |= rec["rows"]
                pred_price = sum(rec["price"] for rec in self_recs)
            else:
                # Build budgeted block candidate if self_recs exist (variant == 'budgeted_all')
                blk_U: set[int] = set()
                blk_price = 0
                if has_block:
                    free_recs = [r for r in self_recs if r["price"] == 0]
                    paid_recs = sorted(
                        (r for r in self_recs if r["price"] > 0), key=lambda r: -r["mass"]
                    )
                    chosen_recs = free_recs + paid_recs[:B_t]
                    for rec in chosen_recs:
                        blk_U |= rec["rows"]
                    blk_price = sum(rec["price"] for rec in chosen_recs)

                # Build budgeted pair candidate (non-self atoms only)
                atoms, corner, _, _ = structure(rows, f, lab)
                role = roles_of(phases(rows, f, lab, atoms, corner))
                best = None
                if completion == "all_p":
                    P = {a for a in range(d) if role.get(a) != "Q"}
                    sel, meta = choose_budgeted(atoms, corner, P, budget=B_t, policy="stretch")
                    mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                    best = (mass, sel, P, meta)
                elif completion == "all_q":
                    P = {a for a in range(d) if role.get(a) == "P"}
                    sel, meta = choose_budgeted(atoms, corner, P, budget=B_t, policy="stretch")
                    mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                    best = (mass, sel, P, meta)
                else:
                    for _ in range(tries):
                        P = {
                            a
                            for a in range(d)
                            if role.get(a) == "P" or (a not in role and rng.random() < 0.5)
                        }
                        sel, meta = choose_budgeted(atoms, corner, P, budget=B_t, policy="stretch")
                        mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                        if best is None or mass > best[0]:
                            best = (mass, sel, P, meta)
                assert best is not None
                pair_mass, pair_sel, pair_P, pair_meta = best

                if has_block and len(blk_U) > 0 and len(blk_U) >= pair_mass:
                    round_kind = "block"
                    U = blk_U
                    pred_price = blk_price
                elif pair_mass > 0:
                    round_kind = "pair"
                    sel_atoms = pair_sel
                    sel_P = pair_P
                    pred_price = pair_meta["net_stretch_price"]
                    U = {rows[i] for k in sel_atoms for i in range(atoms[k][0], atoms[k][1])}
                else:
                    # Fallback when both budgeted block and budgeted pair remove 0 rows
                    used_fallback = True
                    if has_block:
                        round_kind = "block"
                        rec0 = max(self_recs, key=lambda r: r["mass"])
                        U = set(rec0["rows"])
                        pred_price = rec0["price"]
                    else:
                        round_kind = "pair"
                        k0 = next(k for k in atoms if k[0] != k[1])
                        sel_atoms = [k0]
                        sel_P = {k0[0]}
                        pred_price = 1
                        U = {rows[i] for i in range(atoms[k0][0], atoms[k0][1])}
        else:
            raise ValueError(f"Unknown policy: {policy}")

        if used_fallback:
            fallbacks += 1

        # Verify non-chaining for pair rounds
        if round_kind == "pair":
            pair_rounds += 1
            if verify_oracle:
                for y in U:
                    assert f[y] not in U, "Chaining violation in pair round"
                if sel_P is not None:
                    for a, b in sel_atoms:
                        assert a in sel_P and b not in sel_P and a != b
        else:
            block_rounds += 1

        rows2, f2, o2 = induce(rows, f, obs, U)
        if round_kind == "block":
            round_prods = len({(lab[x], len(o2[x]) // 4) for x in rows2 if f[x] in U})
        else:
            round_prods = len(sel_atoms)
        prods += round_prods

        d2 = bands_of(rows2, f2, o2)[1] if len(rows2) > 0 else 0
        delta_d = d2 - d
        if delta_d > 0:
            budget_purchases_total += delta_d

        if verify_oracle:
            og, oo = oracle_first_return(perm, lab0, rows2)
            assert f2 == og, f"Oracle first-return mismatch at round {R}"
            assert o2 == oo, f"Oracle itinerary mismatch at round {R}"
            if len(rows2) > 1 and not used_fallback:
                if round_kind == "pair":
                    assert delta_d <= pred_price, (
                        f"Pair price bound violated: d2-d={delta_d} > pred={pred_price}"
                    )
                    assert delta_d <= B_t, f"Pair budget violated: d2-d={delta_d} > B_t={B_t}"
                elif variant == "budgeted_all":
                    assert delta_d <= pred_price, (
                        f"Block price bound violated: d2-d={delta_d} > pred={pred_price}"
                    )
                    assert delta_d <= B_t, f"Block budget violated: d2-d={delta_d} > B_t={B_t}"
        else:
            if len(rows2) > 1 and not used_fallback:
                if round_kind == "pair" or variant == "budgeted_all":
                    if delta_d > B_t:
                        max_price_violation = max(max_price_violation, delta_d - B_t)

        if record_trace:
            trace.append(
                {
                    "round": R,
                    "rows": len(rows),
                    "d": d,
                    "B_t": B_t,
                    "kind": round_kind,
                    "removed": len(U),
                    "d_next": d2,
                    "delta_d": delta_d,
                    "pred_price": pred_price,
                    "prods": round_prods,
                    "fallback": used_fallback,
                }
            )

        rows, f, obs = rows2, f2, o2
        R += 1

    if verify_oracle and stop_at_rows == 1 and len(rows) == 1:
        x0 = rows[0]
        assert f[x0] == x0
        final_word = unpack_word(obs[x0])
        assert len(final_word) == n
        # Check exact cycle word starting at x0
        expected = []
        cur = x0
        for _ in range(n):
            expected.append(lab0[cur])
            cur = perm[cur]
        assert final_word == tuple(expected), "Final itinerary does not match original cycle word"
        r2 = floor_r2(perm, lab0)
        assert prods >= r2, f"Productions {prods} below r2 floor {r2}"

    W = sum(D)
    max_d = max(D) if D else d0
    log2_n = math.log2(n) if n > 1 else 1.0
    denom_work = d0 * (1.0 + math.log(max(1.0, n / d0)))
    return {
        "n": n,
        "d0": d0,
        "R": R,
        "W": W,
        "max_d": max_d,
        "max_d_ratio": max_d / d0,
        "prods": prods,
        "block_rounds": block_rounds,
        "pair_rounds": pair_rounds,
        "fallbacks": fallbacks,
        "R_over_log2n": R / log2_n,
        "W_over_d0": W / d0,
        "W_over_d0_log2n": W / (d0 * log2_n),
        "W_over_d0_1p_ln": W / denom_work,
        "budget_purchases_total": budget_purchases_total,
        "max_price_violation": max_price_violation,
        "final_rows": len(rows),
        "D": D,
        "M": M,
        "trace": trace,
    }


def _sample_subset(items: list, eps: float, rng: random.Random) -> list:
    k = len(items)
    if k == 0 or eps <= 0.0:
        return []
    if eps >= 1.0:
        return list(items)
    x = eps * k
    lo = int(math.floor(x))
    size = lo + (1 if rng.random() < x - lo else 0)
    return rng.sample(items, size)


def run_uniform(
    perm: list[int],
    lab0: list[int],
    eps: float = 1.0,
    rng: random.Random | None = None,
    verify_oracle: bool = False,
    cap: int = 10**6,
) -> dict:
    """19:22Z equal-probability removal policy (ChatGPT work theorem / uniform_removal_check.py)."""
    if rng is None:
        rng = random.Random(9)
    rows, f, obs = init_state(perm, lab0)
    n = len(perm)
    d0 = max(lab0) + 1
    D: list[int] = []
    R = 0
    prods = 0
    block_rounds = 0
    pair_rounds = 0
    while len(rows) > 1 and R < cap:
        lab, d = bands_of(rows, f, obs)
        D.append(d)
        if rng.random() < 0.8:
            pair_rounds += 1
            atoms, corner, _, _ = structure(rows, f, lab)
            P = {a for a in range(d) if rng.random() < 0.5}
            cand = sorted(
                (lo, hi, k) for k, (lo, hi, _c) in atoms.items() if k[0] in P and k[1] not in P
            )
            stretches: list[list] = []
            for lo, hi, k in cand:
                if stretches and stretches[-1][1] == lo and lo not in corner:
                    stretches[-1][1] = hi
                    stretches[-1][2].append(k)
                else:
                    stretches.append([lo, hi, [k]])
            chosen = _sample_subset(stretches, eps, rng)
            sel = [k for _, _, ks in chosen for k in ks]
            U = {rows[i] for k in sel for i in range(atoms[k][0], atoms[k][1])}
            rows2, f2, o2 = induce(rows, f, obs, U)
            prods += len(sel)
        else:
            block_rounds += 1
            self_recs = self_band_records(rows, f, lab, d)
            chosen_bands = set(_sample_subset(list(range(d)), eps, rng))
            U = set()
            for rec in self_recs:
                if rec["band"] in chosen_bands:
                    U |= rec["rows"]
            rows2, f2, o2 = induce(rows, f, obs, U)
            prods += len({(lab[x], len(o2[x]) // 4) for x in rows2 if f[x] in U})
        if verify_oracle:
            og, oo = oracle_first_return(perm, lab0, rows2)
            assert f2 == og and o2 == oo
        rows, f, obs = rows2, f2, o2
        R += 1
    W = sum(D)
    max_d = max(D) if D else d0
    log2_n = math.log2(n) if n > 1 else 1.0
    denom_work = d0 * (1.0 + math.log(max(1.0, n / d0)))
    return {
        "n": n,
        "d0": d0,
        "R": R,
        "W": W,
        "max_d": max_d,
        "max_d_ratio": max_d / d0,
        "prods": prods,
        "block_rounds": block_rounds,
        "pair_rounds": pair_rounds,
        "R_over_log2n": R / log2_n,
        "W_over_d0": W / d0,
        "W_over_d0_log2n": W / (d0 * log2_n),
        "W_over_d0_1p_ln": W / denom_work,
        "D": D,
    }


def exhaustive_small_check() -> dict:
    """Verify exact oracle agreement and budget invariants on all 116 single-cycle binary (n<=7) and ternary (n<=5) columns."""
    import itertools

    cols = []
    for n in range(2, 8):
        for col in itertools.product((0, 1), repeat=n):
            if single_cycle(lf_of(col)):
                cols.append(col)
    for n in range(2, 6):
        for col in itertools.product((0, 1, 2), repeat=n):
            if len(set(col)) == 3 and single_cycle(lf_of(col)):
                cols.append(col)

    runs = 0
    transitions = 0
    for idx, col in enumerate(cols):
        perm, lab0 = bwt_input(col)
        for variant in ("block_free", "budgeted_all"):
            for eps in (0.0, 0.25, 0.5, 1.0):
                out = run_policy(
                    perm,
                    lab0,
                    policy="hybrid",
                    eps=eps,
                    variant=variant,
                    rng=random.Random(9 + idx),
                    verify_oracle=True,
                )
                assert out["final_rows"] == 1
                assert out["max_price_violation"] == 0
                runs += 1
                transitions += out["R"]
    return {"columns": len(cols), "runs": runs, "transitions": transitions}


def verify_journal_parity() -> dict:
    """Verify bit-for-bit parity with docs/journal/2026-12-08-routing-and-spelling/hybrid_rounds_check.py at eps=0."""
    with contextlib.redirect_stdout(io.StringIO()):
        import hybrid_rounds_check as hrc
        import observable_recompression_check as oc
        import recompression_check as rc

    cases = {f"tiers k={k}": oc.tier_double(k) for k in (8, 16, 32)}
    C = rc.corpus()
    for nm in ("random binary 800", "Thue-Morse 1024", "journal text 2500", "periodic+noise 1500"):
        cases[nm] = oc.bwt_input(C[nm])

    checked = 0
    for nm, (p, lab) in cases.items():
        ref = hrc.run(p, lab, "itin", random.Random(9))
        ours = run_policy(
            p,
            lab,
            policy="hybrid",
            eps=0.0,
            variant="block_free",
            rng=random.Random(9),
            verify_oracle=(len(p) <= 1024),
        )
        assert ours["R"] == ref["R"], f"R mismatch on {nm}: {ours['R']} vs {ref['R']}"
        assert ours["D"] == ref["D"], f"D mismatch on {nm}: {ours['D']} vs {ref['D']}"
        assert ours["prods"] == ref["prods"], (
            f"prods mismatch on {nm}: {ours['prods']} vs {ref['prods']}"
        )
        assert ours["block_rounds"] == ref["blocks"], f"blocks mismatch on {nm}"
        checked += 1
    return {"parity_cases": checked}


if __name__ == "__main__":
    p = verify_journal_parity()
    print("Journal parity:", p)
    ex = exhaustive_small_check()
    print("Exhaustive small check:", ex)
