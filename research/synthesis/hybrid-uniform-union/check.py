#!/usr/bin/env python3
"""T39 (Hybrid union uniform) and 19:22Z Q2 investigation harness.

Implements and verifies:
  - Exact original-connection fringe tracker (1922-chatgpt.md section 1):
    verifies interior aligned-middle invariance, F_t == F_orig(X_t),
    d_t <= d_0 + F_t, and d_t <= d_0 + F_orig(X_t)//2 on every transition.
  - Non-chaining legality & exact single-cycle itinerary reconstruction checks.
  - Baselines (19:01Z hybrid, 19:22Z uniform) and T39 union variants
    (hu-hyb, hu-uni, hu-band, hu-uni-band, plus allP rescue variants).
  - Full scaling matrix (tiers, staircase obstruction, 5-letter obstruction,
    minimal-stratum chain, two-storey, journal corpus).
  - Exact/high-sample probes for 19:22Z Q2 conditions (a) and (b), fringe drift,
    per-round band-budget violations, and minimal constructive counterexamples.
"""

from __future__ import annotations

import bisect
import collections
import contextlib
import io
import json
import math
import os
import random
import sys
import time

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
JOURNAL_DIR = os.path.join(REPO_ROOT, "docs", "journal", "2026-12-08-routing-and-spelling")
sys.path.insert(0, JOURNAL_DIR)

with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import hybrid_rounds_check as hr
    import uniform_removal_check as ur
    import phase_rounds as pr
    import recompression_check as rc
    import boundary_potential_check as bp
    from staircase_obstruction_check import obstruction as staircase_obstruction
    from minimal_stratum_chain_check import family as minimal_stratum_family
    from exchange_strata import perm_of as strata_perm_of


# ---------------------------------------------------------------------------
# Input families
# ---------------------------------------------------------------------------


def single_cycle(perm: list[int]) -> bool:
    """Return True iff perm is a single cycle on 0..len(perm)-1."""
    n = len(perm)
    x = 0
    c = 1
    while perm[x] != 0:
        x = perm[x]
        c += 1
        if c > n:
            return False
    return c == n


def five_letter_obstruction(k: int) -> tuple[list[int], list[int]]:
    """1922-chatgpt.md section 4: 5-letter Omega(sqrt(n)) zero-growth obstruction."""
    assert k >= 6 and k % 4 == 2
    Z = 24 * k - 1
    w = [Z - i - 1 for i in range(k)]
    h = k // 2

    def build_z(s1: list[int], s2: list[int]) -> list[int]:
        c1 = [0] * k
        inter = [0] * k
        for u in range(h):
            if s1[u] == 0:
                c1[2 * u], c1[2 * u + 1] = 0, 1
                inter[u], inter[u + h] = 2 * u, 2 * u + 1
            else:
                c1[2 * u], c1[2 * u + 1] = 1, 0
                inter[u], inter[u + h] = 2 * u + 1, 2 * u
        c2 = [0] * k
        for v in range(h):
            a, b = inter[2 * v], inter[2 * v + 1]
            if s2[v] == 0:
                c2[a], c2[b] = 0, 1
            else:
                c2[a], c2[b] = 1, 0
        return [2 * c2[i] + c1[i] for i in range(k)]

    def cycles_induced(z: list[int]) -> int:
        order = sorted(range(k), key=lambda i: (z[i], i))
        om = [0] * k
        for r, i in enumerate(order):
            om[i] = r
        nxt = {}
        for y0 in range(2 * k):
            y = y0
            while y < Z - 2 * k:
                y += 2 * k
            delta = y - (Z - 2 * k)
            u = delta // 2
            if delta % 2 == 0:
                nxt[y0] = om[k - 1 - u]
            else:
                nxt[y0] = k + u
        seen = set()
        cycs = 0
        for x in range(2 * k):
            if x not in seen:
                cycs += 1
                while x not in seen:
                    seen.add(x)
                    x = nxt[x]
        return cycs

    s1 = [0] * h
    s2 = [0] * h
    cur = cycles_induced(build_z(s1, s2))
    while cur > 1:
        improved = False
        for arr in (s1, s2):
            for idx in range(h):
                arr[idx] ^= 1
                c = cycles_induced(build_z(s1, s2))
                if c < cur:
                    cur = c
                    improved = True
                    break
                arr[idx] ^= 1
            if improved:
                break
        if not improved:
            raise RuntimeError(f"five_letter_obstruction stuck at {cur} cycles for k={k}")

    z = build_z(s1, s2)
    col: list[int] = []
    for i in range(k):
        col.extend([4] * (w[i] - 1))
        col.append(z[i])
    col.extend([3] * (Z - k))
    perm, lab = oc.bwt_input(tuple(col))
    assert single_cycle(perm)
    assert len(set(col)) == 5
    return perm, lab


def minimal_stratum_input(m: int) -> tuple[list[int], list[int]]:
    """Build the 18:25Z minimal-stratum chain family(m) with k = 4m+1 singletons."""
    _, b = minimal_stratum_family(m)
    p = strata_perm_of(b)
    n = len(p)
    lab = [0] * n
    order = {i: r for r, i in enumerate(sorted(b, key=lambda i: b[i].top))}
    for i, band in b.items():
        r = order[i]
        for j in range(band.width):
            lab[band.top + j] = r
    assert single_cycle(p)
    return p, lab


def cyclic_rotation_equal(w1: tuple[int, ...], w2: tuple[int, ...]) -> bool:
    """Return True iff tuple w1 is a cyclic rotation of tuple w2."""
    if len(w1) != len(w2):
        return False
    if not w1:
        return True
    # Booth / simple KMP check via doubled tuple or start index search
    n = len(w1)
    first = w1[0]
    for i, v in enumerate(w2):
        if v == first:
            if w2[i:] + w2[:i] == w1:
                return True
    return False


# ---------------------------------------------------------------------------
# Exact Original-Connection Fringe Tracker (1922-chatgpt.md section 1)
# ---------------------------------------------------------------------------


class ConnectionTracker:
    """Tracks the s = d0 - 1 original gap connections, aligned middles, and fringe F_t."""

    def __init__(self, rows: list[int], f: dict[int, int], obs: dict[int, tuple[int, ...]]):
        self.n = len(rows)
        assert rows == list(range(self.n))
        lab0, d0 = oc.bands(rows, f, obs)
        self.d0 = d0
        self.s = d0 - 1
        finv0 = {y: x for x, y in f.items()}

        # A gap (x, x+1) continues to (f[x], f[x]+1) iff lab0[x] == lab0[x+1].
        # It starts a connection iff finv0[x] and finv0[x+1] are NOT adjacent in the same band.
        starts = []
        for x in range(self.n - 1):
            px, py = finv0[x], finv0[x + 1]
            if not (py == px + 1 and lab0[px] == lab0[py]):
                starts.append(x)

        assert len(starts) == self.s, f"expected {self.s} connections, got {len(starts)}"
        self.middles: list[list[tuple[int, int]]] = []
        self.fringe_L: list[set[int]] = []
        self.fringe_R: list[set[int]] = []
        covered = set()
        for x0 in starts:
            chain = []
            x = x0
            while True:
                assert x not in covered, f"duplicate gap {x}"
                covered.add(x)
                chain.append((x, x + 1))
                if lab0[x] != lab0[x + 1]:
                    break
                x = f[x]
            self.middles.append(chain)
            self.fringe_L.append(set())
            self.fringe_R.append(set())

        assert len(covered) == self.n - 1, f"covered {len(covered)} != {self.n - 1}"

    def F_count(self) -> int:
        """Return total surviving fringe occurrences across all original connections."""
        return sum(len(fl) + len(fr) for fl, fr in zip(self.fringe_L, self.fringe_R))

    def F_orig(self, live_set: set[int]) -> int:
        """Return original-coordinate boundary count F_orig(X) = #{j : (j-1 in X) != (j in X)}."""
        return sum(1 for j in range(1, self.n) if ((j - 1) in live_set) != (j in live_set))

    def verify_state(
        self,
        rows: list[int],
        f: dict[int, int],
        lab: dict[int, int],
        d: int,
        finv: dict[int, int],
    ) -> dict[str, int]:
        """Assert F_t == F_orig, bridge inequalities, and interior aligned-middle invariance."""
        live_set = set(rows)
        F = self.F_count()
        Fo = self.F_orig(live_set)
        assert F == Fo, f"F_t ({F}) != F_orig ({Fo})"
        assert d <= self.d0 + F, f"bridge violated: d={d} > d0={self.d0} + F={F}"
        assert d <= self.d0 + Fo // 2, (
            f"half-F bridge violated: d={d} > d0={self.d0} + F/2={Fo // 2}"
        )

        # Check aligned-middle invariant:
        # - Every pair (a, b) in middle except possibly the last has lab[a] == lab[b].
        # - Every interior pair (1 <= idx <= len-2) has same incoming AND outgoing band (same atom).
        interior_checked = 0
        for mid in self.middles:
            m = len(mid)
            for idx, (a, b) in enumerate(mid):
                if idx < m - 1:
                    assert lab[a] == lab[b], f"non-last middle pair ({a},{b}) split bands"
                if 0 < idx < m - 1:
                    assert lab[finv[a]] == lab[finv[b]] and lab[a] == lab[b], (
                        f"interior middle pair ({a},{b}) split atoms"
                    )
                    interior_checked += 1
        return {
            "F": F,
            "F_orig": Fo,
            "d": d,
            "interior_checked": interior_checked,
        }

    def step(self, U: set[int]) -> dict[str, int]:
        """Advance middles and fringes across removal set U; assert no interior split."""
        births = 0
        deaths = 0
        end_splits = 0
        active_ends = 0
        for c in range(self.s):
            fl = self.fringe_L[c]
            fr = self.fringe_R[c]
            dl = len(fl & U)
            dr = len(fr & U)
            if dl:
                fl.difference_update(U)
                deaths += dl
            if dr:
                fr.difference_update(U)
                deaths += dr

            mid = self.middles[c]
            m = len(mid)
            if m > 0:
                active_ends += 1 if m == 1 else 2
            new_mid = []
            for idx, (a, b) in enumerate(mid):
                ra = a in U
                rb = b in U
                if not ra and not rb:
                    new_mid.append((a, b))
                elif ra and rb:
                    pass
                else:
                    # Must be an endpoint of the current aligned middle!
                    assert idx == 0 or idx == m - 1, (
                        f"INTERIOR middle pair ({a},{b}) at idx={idx}/{m} split asymmetrically!"
                    )
                    end_splits += 1
                    births += 1
                    if not ra:
                        fl.add(a)
                    else:
                        fr.add(b)
            self.middles[c] = new_mid
        return {
            "births": births,
            "deaths": deaths,
            "end_splits": end_splits,
            "active_ends": active_ends,
            "F_after": self.F_count(),
        }

    def clone(self) -> "ConnectionTracker":
        """Return a deep copy of the connection tracker state."""
        obj = ConnectionTracker.__new__(ConnectionTracker)
        obj.n = self.n
        obj.d0 = self.d0
        obj.s = self.s
        obj.middles = [list(m) for m in self.middles]
        obj.fringe_L = [set(fl) for fl in self.fringe_L]
        obj.fringe_R = [set(fr) for fr in self.fringe_R]
        return obj


# ---------------------------------------------------------------------------
# Policy step builders
# ---------------------------------------------------------------------------


def hybrid_batch(
    rows: list[int],
    f: dict[int, int],
    lab: dict[int, int],
    d: int,
    finv: dict[int, int],
    rng: random.Random,
    tries: int = 16,
    all_P: bool = False,
) -> tuple[str, list[tuple[int, int]], set[int]]:
    """Return (kind, pair_atoms, power_bands) for the 19:01Z hybrid (or 19:36Z all-P hybrid)."""
    block_bands = {lab[y] for y in rows if lab[finv[y]] == lab[y]}
    if block_bands:
        return "block", [], block_bands
    atoms, corner, _, _ = oc.structure(rows, f, lab)
    phase_sel = pr.phases(rows, f, lab, atoms, corner)
    role = hr.roles_of(phase_sel)
    if all_P:
        P = {a for a in range(d) if role.get(a) != "Q"}
        sel = oc.choose(rows, f, lab, d, atoms, corner, P, "stretch")
        if not sel:
            sel = [q for q in atoms if q[0] != q[1]][:1]
        return "pair", sel, set()
    best = None
    for _ in range(tries):
        P = {a for a in range(d) if role.get(a) == "P" or (a not in role and rng.random() < 0.5)}
        sel = oc.choose(rows, f, lab, d, atoms, corner, P, "stretch")
        m = sum(atoms[q][1] - atoms[q][0] for q in sel)
        if best is None or m > best[0]:
            best = (m, sel)
    sel = best[1] or [q for q in atoms if q[0] != q[1]][:1]
    return "pair", sel, set()


def uniform_batch(
    rows: list[int],
    f: dict[int, int],
    lab: dict[int, int],
    d: int,
    finv: dict[int, int],
    eps: float,
    rng: random.Random,
) -> tuple[str, list[tuple[int, int]], set[int]]:
    """Return (kind, pair_atoms, power_bands) for the 19:22Z uniform policy."""
    if rng.random() < 0.8:
        atoms, corner, _, _ = oc.structure(rows, f, lab)
        P = {a for a in range(d) if rng.random() < 0.5}
        sel = [q for st in ur.subset(ur.stretches(atoms, corner, P), eps, rng) for q in st]
        return "pair", sel, set()
    else:
        chosen = set(ur.subset(list(range(d)), eps, rng))
        # Restrict to bands that actually have self-atoms on this state
        self_bands = {lab[y] for y in rows if lab[finv[y]] == lab[y] and lab[y] in chosen}
        return "block", [], self_bands


def combine_nonchaining(
    rows: list[int],
    f: dict[int, int],
    lab: dict[int, int],
    finv: dict[int, int],
    atoms: dict[tuple[int, int], tuple[int, int, int]],
    primary_pair: list[tuple[int, int]],
    primary_pow: set[int],
    secondary_pair: list[tuple[int, int]],
    secondary_pow: set[int],
    band_bipartite: bool = False,
) -> tuple[list[tuple[int, int]], set[int], set[int], int, int]:
    """Unite primary and secondary batches, dropping secondary units that would chain.

    Returns (sel_pair_atoms, sel_pow_bands, U_rows, sec_units_total, sec_units_dropped).
    """
    sel_pair: list[tuple[int, int]] = []
    sel_pair_set: set[tuple[int, int]] = set()
    sel_pow: set[int] = set(primary_pow)
    sources: set[int] = set()
    targets: set[int] = set()

    U_pair: set[int] = set()
    U_pow: set[int] = set()
    if sel_pow:
        for y in rows:
            if lab[finv[y]] == lab[y] and lab[y] in sel_pow:
                U_pow.add(y)

    for q in primary_pair:
        if q not in sel_pair_set:
            sel_pair_set.add(q)
            sel_pair.append(q)
            sources.add(q[0])
            targets.add(q[1])
            lo, hi, _ = atoms[q]
            for i in range(lo, hi):
                U_pair.add(rows[i])

    # Pre-index self-rows per band if secondary_pow has new bands
    sec_total = len(secondary_pair) + len(secondary_pow)
    sec_dropped = 0

    # Add compatible secondary power bands
    for b in sorted(secondary_pow):
        if b in sel_pow:
            continue
        if b in sources or b in targets:
            sec_dropped += 1
            continue
        sel_pow.add(b)
        for y in rows:
            if lab[finv[y]] == lab[y] and lab[y] == b:
                U_pow.add(y)

    # Add compatible secondary pair atoms (sorted by position for determinism)
    U_all = U_pair | U_pow
    for q in sorted(secondary_pair, key=lambda x: atoms[x][0]):
        if q in sel_pair_set:
            continue
        a, b = q
        if a in sel_pow or b in sel_pow:
            sec_dropped += 1
            continue
        if band_bipartite and (a in targets or b in sources):
            sec_dropped += 1
            continue
        lo, hi, _ = atoms[q]
        conflict = False
        for i in range(lo, hi):
            y = rows[i]
            if y in U_all or f[y] in U_all or finv[y] in U_all:
                conflict = True
                break
        if conflict:
            sec_dropped += 1
            continue
        sel_pair_set.add(q)
        sel_pair.append(q)
        sources.add(a)
        targets.add(b)
        for i in range(lo, hi):
            y = rows[i]
            U_pair.add(y)
            U_all.add(y)

    # Assert exact legality on U_pair and U_pow
    for u in U_pair:
        assert f[u] not in U_all, f"chaining violation: u={u}, f[u]={f[u]} both in U"
        assert finv[u] not in U_all, f"chaining violation: finv[u]={finv[u]}, u={u} both in U"
    assert not (sel_pow & (sources | targets)), "power band collides with pair band"
    if band_bipartite:
        assert not (sources & targets), "band-bipartite violation"

    return sel_pair, sel_pow, U_all, sec_total, sec_dropped


# ---------------------------------------------------------------------------
# Full induction runner with exact invariant and fringe verification
# ---------------------------------------------------------------------------


def run_policy(
    perm: list[int],
    lab0: list[int],
    policy: str,
    eps: float = 1.0,
    seed: int = 0,
    verify_final_word: bool = True,
    cap: int = 5000,
) -> dict:
    """Run one itinerary-band induction policy to termination with exact invariant checks."""
    rng = random.Random(seed)
    # Separate RNG streams for hybrid completions vs uniform sampling when uniting,
    # so the uniform draw is genuinely independent of hybrid's random completions.
    rng_hyb = random.Random(seed * 1000003 + 17)
    rng_uni = random.Random(seed * 1000003 + 97)

    rows, f, obs = oc.init(perm, lab0, "itin")
    n = len(perm)
    tracker = ConnectionTracker(rows, f, obs)
    d0 = tracker.d0
    s = tracker.s

    # Expected cyclic original label word (for exact reconstruction verification)
    orig_word = None
    if verify_final_word and n <= 5000:
        w = []
        x = 0
        for _ in range(n):
            w.append(lab0[x])
            x = perm[x]
        orig_word = tuple(w)

    D: list[int] = []
    F_hist: list[int] = []
    R = 0
    prods = 0
    sec_total_sum = 0
    sec_dropped_sum = 0
    budget_violations = 0
    max_delta_d = 0
    max_excess_over_budget = 0
    interior_checks_total = 0

    while len(rows) > 1 and R < cap:
        lab, d = oc.bands(rows, f, obs)
        finv = {y: x for x, y in f.items()}
        st_info = tracker.verify_state(rows, f, lab, d, finv)
        interior_checks_total += st_info["interior_checked"]
        D.append(d)
        F_hist.append(st_info["F"])

        atoms, _, _, _ = oc.structure(rows, f, lab)

        if policy == "hybrid":
            _, sel_pair, sel_pow = hybrid_batch(rows, f, lab, d, finv, rng, tries=16, all_P=False)
            U = set()
            if sel_pow:
                U = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in sel_pow}
            else:
                for q in sel_pair:
                    lo, hi, _ = atoms[q]
                    for i in range(lo, hi):
                        U.add(rows[i])
        elif policy == "allP-hybrid":
            _, sel_pair, sel_pow = hybrid_batch(rows, f, lab, d, finv, rng, tries=16, all_P=True)
            U = set()
            if sel_pow:
                U = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in sel_pow}
            else:
                for q in sel_pair:
                    lo, hi, _ = atoms[q]
                    for i in range(lo, hi):
                        U.add(rows[i])
        elif policy == "uniform":
            _, sel_pair, sel_pow = uniform_batch(rows, f, lab, d, finv, eps, rng)
            U = set()
            if sel_pow:
                U = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in sel_pow}
            else:
                for q in sel_pair:
                    lo, hi, _ = atoms[q]
                    for i in range(lo, hi):
                        U.add(rows[i])
        elif policy in ("hu-hyb", "hu-uni", "hu-band", "hu-uni-band", "hu-allP-hyb", "hu-allP-uni"):
            all_P = policy in ("hu-allP-hyb", "hu-allP-uni")
            band_bip = policy in ("hu-band", "hu-uni-band")
            uni_first = policy in ("hu-uni", "hu-uni-band", "hu-allP-uni")
            _, h_pair, h_pow = hybrid_batch(rows, f, lab, d, finv, rng_hyb, tries=16, all_P=all_P)
            _, u_pair, u_pow = uniform_batch(rows, f, lab, d, finv, eps, rng_uni)
            if uni_first:
                sel_pair, sel_pow, U, stot, sdrp = combine_nonchaining(
                    rows, f, lab, finv, atoms, u_pair, u_pow, h_pair, h_pow, band_bipartite=band_bip
                )
            else:
                sel_pair, sel_pow, U, stot, sdrp = combine_nonchaining(
                    rows, f, lab, finv, atoms, h_pair, h_pow, u_pair, u_pow, band_bipartite=band_bip
                )
            sec_total_sum += stot
            sec_dropped_sum += sdrp
        else:
            raise ValueError(f"unknown policy: {policy}")

        # Induce and count exact productions
        rows2, f2, o2 = oc.induce(rows, f, obs, U)
        round_prods = len(sel_pair)
        if sel_pow:
            U_pow = {y for y in U if lab[finv[y]] == lab[y] and lab[y] in sel_pow}
            round_prods += len({(lab[x], len(o2[x])) for x in rows2 if f[x] in U_pow})
        prods += round_prods

        # Advance fringe tracker and verify single cycle
        tracker.step(U)
        if len(rows2) > 1:
            # Verify single cycle
            x0 = rows2[0]
            cur = f2[x0]
            cnt = 1
            while cur != x0:
                cur = f2[cur]
                cnt += 1
            assert cnt == len(rows2), (
                f"induced map lost single-cycle property: {cnt} != {len(rows2)}"
            )
            _, d2 = oc.bands(rows2, f2, o2)
            dd = d2 - d
            if dd > max_delta_d:
                max_delta_d = dd
            B_t = math.ceil(eps * d)
            if dd > B_t:
                budget_violations += 1
                max_excess_over_budget = max(max_excess_over_budget, dd - B_t)

        rows, f, obs = rows2, f2, o2
        R += 1

    assert len(rows) == 1, f"{policy} hit cap={cap} with {len(rows)} rows left"
    final_obs = obs[rows[0]]
    assert len(final_obs) == n, f"final itinerary length {len(final_obs)} != {n}"
    if orig_word is not None:
        assert cyclic_rotation_equal(final_obs, orig_word), "final itinerary word mismatch!"

    W = sum(D)
    denom = d0 * (1.0 + math.log(n / d0))
    return {
        "n": n,
        "d0": d0,
        "s": s,
        "R": R,
        "R_over_log2n": R / math.log2(n),
        "W": W,
        "W_norm": W / denom,
        "W_over_d0_log2n": W / (d0 * math.log2(n)),
        "max_d": max(D),
        "max_d_over_d0": max(D) / d0,
        "max_F": max(F_hist),
        "max_F_over_s": max(F_hist) / s if s > 0 else 0.0,
        "mean_F_over_s": (sum(F_hist) / len(F_hist)) / s if s > 0 else 0.0,
        "prods": prods,
        "sec_total": sec_total_sum,
        "sec_dropped": sec_dropped_sum,
        "drop_frac": (sec_dropped_sum / sec_total_sum) if sec_total_sum > 0 else 0.0,
        "budget_violations": budget_violations,
        "max_delta_d": max_delta_d,
        "max_excess_over_budget": max_excess_over_budget,
        "interior_checks": interior_checks_total,
    }


# ---------------------------------------------------------------------------
# Probes for 19:22Z Q2: Conditions (a), (b), fringe drift, and counterexamples
# ---------------------------------------------------------------------------


def probe_conditional_state(
    rows: list[int],
    f: dict[int, int],
    obs: dict[int, tuple[int, ...]],
    tracker: ConnectionTracker,
    policy: str,
    eps: float,
    samples: int = 2000,
    seed: int = 12345,
) -> dict:
    """Estimate exact conditional E[row removed], E[F_{t+1}], E[births], E[deaths] from one state."""
    lab, d = oc.bands(rows, f, obs)
    finv = {y: x for x, y in f.items()}
    atoms, _, _, _ = oc.structure(rows, f, lab)
    F_now = tracker.F_count()
    s = tracker.s
    p = eps / 5.0

    # Identify current fringe rows and aligned-middle endpoints
    fringe_rows = set()
    for fl, fr in zip(tracker.fringe_L, tracker.fringe_R):
        fringe_rows |= fl | fr

    row_hits = collections.Counter()
    births_sum = 0
    deaths_sum = 0
    F_next_sum = 0
    budget_viol = 0
    max_dd = -(10**9)
    rng = random.Random(seed)
    rng_hyb = random.Random(seed + 11)
    rng_uni = random.Random(seed + 29)

    for _ in range(samples):
        if policy == "uniform":
            _, sel_pair, sel_pow = uniform_batch(rows, f, lab, d, finv, eps, rng)
            U = set()
            if sel_pow:
                U = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in sel_pow}
            else:
                for q in sel_pair:
                    lo, hi, _ = atoms[q]
                    for i in range(lo, hi):
                        U.add(rows[i])
        else:
            uni_first = policy in ("hu-uni", "hu-uni-band")
            band_bip = policy in ("hu-band", "hu-uni-band")
            _, h_pair, h_pow = hybrid_batch(rows, f, lab, d, finv, rng_hyb, tries=16, all_P=False)
            _, u_pair, u_pow = uniform_batch(rows, f, lab, d, finv, eps, rng_uni)
            if uni_first:
                _, _, U, _, _ = combine_nonchaining(
                    rows, f, lab, finv, atoms, u_pair, u_pow, h_pair, h_pow, band_bipartite=band_bip
                )
            else:
                _, _, U, _, _ = combine_nonchaining(
                    rows, f, lab, finv, atoms, h_pair, h_pow, u_pair, u_pow, band_bipartite=band_bip
                )

        for y in U:
            row_hits[y] += 1
        tc = tracker.clone()
        info = tc.step(U)
        births_sum += info["births"]
        deaths_sum += info["deaths"]
        F_next_sum += info["F_after"]
        rows2, f2, o2 = oc.induce(rows, f, obs, U)
        if len(rows2) > 1:
            _, d2 = oc.bands(rows2, f2, o2)
            dd = d2 - d
            if dd > max_dd:
                max_dd = dd
            if dd > math.ceil(eps * d):
                budget_viol += 1

    probs = {y: row_hits[y] / samples for y in rows}
    min_row = min(rows, key=lambda y: probs[y])
    min_prob = probs[min_row]
    min_fringe_prob = min((probs[y] for y in fringe_rows), default=None)
    E_F_next = F_next_sum / samples
    E_births = births_sum / samples
    E_deaths = deaths_sum / samples
    drift_bound = (1.0 - p) * F_now + 4.0 * p * s
    # Condition (b): E[births] <= 2 * C * p * s  =>  C_eff = E[births] / (2 * p * s)
    C_eff = E_births / (2.0 * p * s) if (p > 0 and s > 0) else 0.0
    drift_ratio = (E_F_next - (1.0 - p) * F_now) / (4.0 * p * s) if (p > 0 and s > 0) else 0.0

    return {
        "policy": policy,
        "eps": eps,
        "p": p,
        "d": d,
        "s": s,
        "F_now": F_now,
        "min_row": min_row,
        "min_prob": min_prob,
        "min_prob_over_p": min_prob / p if p > 0 else 0.0,
        "min_fringe_prob": min_fringe_prob,
        "E_births": E_births,
        "E_deaths": E_deaths,
        "E_F_next": E_F_next,
        "drift_bound_4ps": drift_bound,
        "drift_exceeds": E_F_next > drift_bound,
        "C_eff": C_eff,
        "drift_over_4ps": drift_ratio,
        "budget_viol_rate": budget_viol / samples,
        "max_dd": max_dd,
        "B_t": math.ceil(eps * d),
    }


def build_minimal_condition_a_b_witness() -> dict:
    """Construct and exactly verify minimal single-cycle counterexamples for Conditions (a) and (b).

    1. Minimal counterexample for Condition (a) under hu-hyb (exact Pr(y in U) = 0 < eps/5):
       Use a small single-cycle exchange (e.g. 5-row rotation or 8-row two-storey) where
       a deterministic phase batch H_t selects a row x whose successor y = f(x) is NOT in H_t.
       Under hu-hyb, y is strictly blocked from removal on every single uniform sample S_t!
    2. Exact family for Condition (b) (C_eff = Theta(1/eps) -> inf as eps -> 0) under BOTH
       hu-hyb and hu-uni:
       Two-storey M (and tiers k) where deterministic hybrid H_t asymmetrically splits
       Omega(s) aligned-middle endpoints with probability 1 (independent of eps).
    """
    # Witness 1: Minimal single-cycle BWT/permutation where H_t deterministically shields a row y.
    # Take perm = [2, 3, 4, 1, 0]? Check single cycle: 0->2->4->0 (no).
    # Take rotation by 2 on 5 rows: perm = [2, 3, 4, 0, 1] (single cycle, d0=2, s=1).
    # Wait: rotation by 2 on 5 rows has a self-atom? Band 0 is [0,1,2]->[2,3,4], row 2 has finv[2]=0 in band 0 -> self-atom!
    # We want a state with NO self-atoms (block = empty) so pair round runs!
    # Take two_storey(4): n=8, d0=5, no self-atoms! Let's check both two_storey(4) and an even smaller n=4/5/6!
    witnesses = {}

    # Find smallest single-cycle permutation with no self-atoms where hybrid deterministically
    # removes x and leaves f(x) shielded (Pr(f(x) in U | hu-hyb) == 0).
    # Check two_storey(4) (n=8) and also exhaustive n=4, 5, 6!
    import itertools

    smallest = None
    for n in range(4, 9):
        for p in itertools.permutations(range(n)):
            if not single_cycle(list(p)):
                continue
            perm, lab0 = oc.perm_input(list(p))
            rows, f, obs = oc.init(perm, lab0, "itin")
            lab, d = oc.bands(rows, f, obs)
            finv = {y: x for x, y in f.items()}
            if any(lab[finv[y]] == lab[y] for y in rows):
                continue
            # Check if phases deterministically fixes a nonempty set H_phase
            atoms, corner, _, _ = oc.structure(rows, f, lab)
            psel = pr.phases(rows, f, lab, atoms, corner)
            if not psel:
                continue
            # Check if all completions give the exact same H or at least some row y is ALWAYS shielded
            # by phase_sel alone (since hybrid ALWAYS keeps phase_sel's roles P->Q and phase_sel is
            # end-touching/whole so every atom of phase_sel is ALWAYS in hybrid's batch H!).
            phase_rows = {rows[i] for q in psel for i in range(atoms[q][0], atoms[q][1])}
            shielded = [
                y
                for y in rows
                if y not in phase_rows and (f[y] in phase_rows or finv[y] in phase_rows)
            ]
            if shielded:
                # Also check if we can reach a state with an actual FRINGE row shielded in 1 step!
                smallest = {
                    "n": n,
                    "perm": list(perm),
                    "lab0": list(lab0),
                    "d0": d,
                    "phase_atoms": [list(q) for q in sorted(psel)],
                    "phase_rows": sorted(phase_rows),
                    "shielded_rows": sorted(shielded),
                }
                break
        if smallest is not None:
            break
    witnesses["smallest_condition_a"] = smallest

    # Also verify exact conditional probabilities on smallest_condition_a AND on a 1-step-induced
    # state with an actual live FRINGE row shielded to Pr = 0!
    p = smallest["perm"]
    lab0 = smallest["lab0"]
    rows, f, obs = oc.init(p, lab0, "itin")
    tracker = ConnectionTracker(rows, f, obs)
    witnesses["smallest_condition_a_probes"] = {
        pol: probe_conditional_state(rows, f, obs, tracker, pol, eps=1.0, samples=4000, seed=7)
        for pol in ("uniform", "hu-hyb", "hu-uni", "hu-band", "hu-uni-band")
    }

    # Find a state after 1 round of two_storey(16) (or smallest) where an actual FRINGE row is shielded
    p_ts, lab_ts = oc.perm_input(oc.two_storey(16))
    rows, f, obs = oc.init(p_ts, lab_ts, "itin")
    tr = ConnectionTracker(rows, f, obs)
    # Run 1 uniform round with seed=0 to create genuine fringe rows, then test next round
    lab, d = oc.bands(rows, f, obs)
    finv = {y: x for x, y in f.items()}
    atoms, _, _, _ = oc.structure(rows, f, lab)
    # Find first state in a uniform trajectory that has F_t > 0 and no self-atoms and a shielded fringe row
    rng_seek = random.Random(3)
    fringe_shield_state = None
    for step_idx in range(10):
        lab, d = oc.bands(rows, f, obs)
        finv = {y: x for x, y in f.items()}
        atoms, corner, _, _ = oc.structure(rows, f, lab)
        block = {y for y in rows if lab[finv[y]] == lab[y]}
        fringe_rows = set().union(*tr.fringe_L, *tr.fringe_R)
        if not block and fringe_rows:
            psel = pr.phases(rows, f, lab, atoms, corner)
            prows = {rows[i] for q in psel for i in range(atoms[q][0], atoms[q][1])}
            sh_fringe = sorted(
                y for y in fringe_rows if y not in prows and (f[y] in prows or finv[y] in prows)
            )
            if sh_fringe:
                fringe_shield_state = {
                    "family": "two-storey M=16",
                    "step": step_idx,
                    "live_rows": len(rows),
                    "d": d,
                    "F_now": tr.F_count(),
                    "shielded_fringe_rows": sh_fringe,
                    "probes": {
                        pol: probe_conditional_state(
                            rows, f, obs, tr, pol, eps=1.0, samples=2000, seed=19
                        )
                        for pol in ("uniform", "hu-hyb", "hu-uni")
                    },
                }
                break
        _, sp, spow = uniform_batch(rows, f, lab, d, finv, 1.0, rng_seek)
        U = (
            {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in spow}
            if spow
            else {rows[i] for q in sp for i in range(atoms[q][0], atoms[q][1])}
        )
        tr.step(U)
        rows, f, obs = oc.induce(rows, f, obs, U)
    witnesses["fringe_shield_witness"] = fringe_shield_state

    # Witness 2: Condition (b) refutation across eps in {1, 1/2, 1/4, 1/8, 1/16}
    # Test on two_storey(16), tiers k=8, and staircase obstruction k=14 (state t=0)
    cond_b_results = {}
    for name, (pm, lb) in [
        ("two-storey M=16", oc.perm_input(oc.two_storey(16))),
        ("tiers k=8", oc.tier_double(8)),
        ("minimal-stratum m=5", minimal_stratum_input(5)),
    ]:
        rows, f, obs = oc.init(pm, lb, "itin")
        tr0 = ConnectionTracker(rows, f, obs)
        entries = []
        for eps in (1.0, 0.5, 0.25, 0.125, 0.0625):
            for pol in ("uniform", "hu-hyb", "hu-uni", "hu-band", "hu-uni-band"):
                res = probe_conditional_state(
                    rows, f, obs, tr0, pol, eps=eps, samples=1000, seed=42
                )
                entries.append(res)
        cond_b_results[name] = entries
    witnesses["condition_b_eps_sweep"] = cond_b_results
    return witnesses


# ---------------------------------------------------------------------------
# Main benchmark suite
# ---------------------------------------------------------------------------


def build_benchmark_cases() -> list[tuple[str, tuple[list[int], list[int]], str]]:
    """Construct the full frozen synthetic and corpus benchmark suite."""
    cases = []
    for k in (8, 16, 32, 48):
        cases.append((f"tiers k={k}", oc.tier_double(k), "tiers"))
    for k in (14, 26, 50):
        cases.append((f"staircase k={k}", oc.perm_input(staircase_obstruction(k)), "obstruction"))
    for k in (6, 10, 14, 26):
        cases.append((f"five-letter k={k}", five_letter_obstruction(k), "obstruction"))
    for m in (5, 10, 20, 40):
        k = 4 * m + 1
        cases.append((f"min-stratum k={k}", minimal_stratum_input(m), "min-stratum"))
    for M in (16, 32, 64, 128):
        cases.append((f"two-storey M={M}", oc.perm_input(oc.two_storey(M)), "two-storey"))
    C = rc.corpus()
    for nm in (
        "random binary 800",
        "Fibonacci 610",
        "Thue-Morse 1024",
        "journal text 2500",
        "periodic+noise 1500",
    ):
        cases.append((nm, oc.bwt_input(C[nm]), "corpus"))
    return cases


def agg(runs: list[dict]) -> dict:
    """Aggregate summary statistics across seeded runs of one benchmark."""
    k = len(runs)
    return {
        "n": runs[0]["n"],
        "d0": runs[0]["d0"],
        "s": runs[0]["s"],
        "R_mean": sum(r["R"] for r in runs) / k,
        "R_min": min(r["R"] for r in runs),
        "R_max": max(r["R"] for r in runs),
        "R_over_log2n": sum(r["R_over_log2n"] for r in runs) / k,
        "W_mean": sum(r["W"] for r in runs) / k,
        "W_norm_mean": sum(r["W_norm"] for r in runs) / k,
        "W_norm_max": max(r["W_norm"] for r in runs),
        "W_over_d0_log2n": sum(r["W_over_d0_log2n"] for r in runs) / k,
        "max_d_over_d0_mean": sum(r["max_d_over_d0"] for r in runs) / k,
        "max_d_over_d0_max": max(r["max_d_over_d0"] for r in runs),
        "max_F_over_s_max": max(r["max_F_over_s"] for r in runs),
        "mean_F_over_s_mean": sum(r["mean_F_over_s"] for r in runs) / k,
        "prods_mean": sum(r["prods"] for r in runs) / k,
        "drop_frac_mean": sum(r["drop_frac"] for r in runs) / k,
        "budget_violations_total": sum(r["budget_violations"] for r in runs),
        "max_excess_over_budget": max(r["max_excess_over_budget"] for r in runs),
        "interior_checks_total": sum(r["interior_checks"] for r in runs),
    }


def main() -> None:
    """Execute the full T39 benchmark matrix and conditional-expectation probes."""
    t0 = time.time()
    out_dir = os.path.dirname(os.path.abspath(__file__))
    cases = build_benchmark_cases()

    print("=== 1. Main benchmark matrix (eps=1.0, 5 seeds 0..4) ===", flush=True)
    main_results = {}
    policies_eps1 = ("hybrid", "uniform", "hu-hyb", "hu-uni", "hu-band", "hu-uni-band")
    total_transitions = 0
    total_interior_checks = 0

    for name, (perm, lab), group in cases:
        main_results[name] = {"group": group}
        row_parts = []
        for pol in policies_eps1:
            runs = [
                run_policy(perm, lab, pol, eps=1.0, seed=sd, verify_final_word=(len(perm) <= 5000))
                for sd in range(5)
            ]
            a = agg(runs)
            main_results[name][pol] = a
            total_transitions += sum(r["R"] for r in runs)
            total_interior_checks += a["interior_checks_total"]
            if pol in ("hybrid", "uniform", "hu-hyb", "hu-uni"):
                row_parts.append(
                    f"{pol}: R={a['R_mean']:5.1f} Wn={a['W_norm_mean']:4.2f} md={a['max_d_over_d0_max']:4.2f} "
                    f"mF={a['max_F_over_s_max']:4.2f} P={a['prods_mean']:6.1f} bv={a['budget_violations_total']}"
                )
        print(
            f"{name:22s} n={len(perm):5d} d0={main_results[name]['hybrid']['d0']:4d} | "
            + " | ".join(row_parts),
            flush=True,
        )

    # Also test tiers k=64 at eps=1.0 (3 seeds)
    print("\n=== 1b. Extra large tiers k=64 (n=8446, eps=1.0, 3 seeds) ===", flush=True)
    p64, l64 = oc.tier_double(64)
    tiers64 = {}
    for pol in ("hybrid", "uniform", "hu-hyb", "hu-uni", "hu-band", "hu-uni-band"):
        runs = [
            run_policy(p64, l64, pol, eps=1.0, seed=sd, verify_final_word=False) for sd in range(3)
        ]
        a = agg(runs)
        tiers64[pol] = a
        total_transitions += sum(r["R"] for r in runs)
        total_interior_checks += a["interior_checks_total"]
        print(
            f"  tiers k=64 {pol:12s}: R={a['R_mean']:5.1f} (R/log2n={a['R_over_log2n']:.2f}) "
            f"Wn={a['W_norm_mean']:4.2f} max_d/d0={a['max_d_over_d0_max']:4.2f} "
            f"max_F/s={a['max_F_over_s_max']:4.2f} P={a['prods_mean']:7.1f} bv={a['budget_violations_total']}",
            flush=True,
        )

    print(
        "\n=== 2. Small-eps sweep (eps in {1.0, 0.5, 0.25, 0.125, 0.0625}, 5 seeds) ===", flush=True
    )
    eps_cases = [
        ("tiers k=16", oc.tier_double(16)),
        ("staircase k=14", oc.perm_input(staircase_obstruction(14))),
        ("staircase k=26", oc.perm_input(staircase_obstruction(26))),
        ("five-letter k=10", five_letter_obstruction(10)),
        ("min-stratum k=41", minimal_stratum_input(10)),
        ("two-storey M=64", oc.perm_input(oc.two_storey(64))),
        ("Thue-Morse 1024", oc.bwt_input(rc.corpus()["Thue-Morse 1024"])),
        ("journal text 2500", oc.bwt_input(rc.corpus()["journal text 2500"])),
    ]
    eps_sweep = {}
    for name, (perm, lab) in eps_cases:
        eps_sweep[name] = {}
        for eps in (1.0, 0.5, 0.25, 0.125, 0.0625):
            eps_sweep[name][str(eps)] = {}
            for pol in ("uniform", "hu-hyb", "hu-uni"):
                runs = [
                    run_policy(
                        perm, lab, pol, eps=eps, seed=sd, verify_final_word=(len(perm) <= 2600)
                    )
                    for sd in range(5)
                ]
                a = agg(runs)
                eps_sweep[name][str(eps)][pol] = a
                total_transitions += sum(r["R"] for r in runs)
                total_interior_checks += a["interior_checks_total"]
        # Print concise summary at eps=0.25 and eps=0.0625
        for eps_s in ("0.25", "0.0625"):
            parts = []
            for pol in ("uniform", "hu-hyb", "hu-uni"):
                a = eps_sweep[name][eps_s][pol]
                parts.append(
                    f"{pol}: R={a['R_mean']:5.1f} Wn={a['W_norm_mean']:5.2f} "
                    f"md={a['max_d_over_d0_max']:4.2f} mF={a['max_F_over_s_max']:4.2f} bv={a['budget_violations_total']}"
                )
            print(f"  {name:18s} eps={eps_s:6s} | " + " | ".join(parts), flush=True)

    print(
        "\n=== 3. DR4: 19:36Z all-P slow hybrid rescue on tiers (k=8, 16, 32, 48, 5 seeds) ===",
        flush=True,
    )
    allP_rescue = {}
    for k in (8, 16, 32, 48):
        p, lab = oc.tier_double(k)
        allP_rescue[f"tiers k={k}"] = {}
        base = run_policy(p, lab, "allP-hybrid", eps=1.0, seed=0, verify_final_word=(k <= 32))
        allP_rescue[f"tiers k={k}"]["allP-hybrid"] = base
        total_transitions += base["R"]
        total_interior_checks += base["interior_checks"]
        parts = [
            f"allP: R={base['R']:2d} (R/log2n={base['R_over_log2n']:.2f}) Wn={base['W_norm']:.2f}"
        ]
        for pol in ("hu-allP-hyb", "hu-allP-uni"):
            runs = [
                run_policy(p, lab, pol, eps=1.0, seed=sd, verify_final_word=(k <= 32))
                for sd in range(5)
            ]
            a = agg(runs)
            allP_rescue[f"tiers k={k}"][pol] = a
            total_transitions += sum(r["R"] for r in runs)
            total_interior_checks += a["interior_checks_total"]
            parts.append(
                f"{pol}: R={a['R_mean']:5.1f} (R/log2n={a['R_over_log2n']:.2f}) Wn={a['W_norm_mean']:.2f} md={a['max_d_over_d0_max']:.2f}"
            )
        print(f"  tiers k={k:2d} (n={len(p):4d}) | " + " | ".join(parts), flush=True)

    print("\n=== 4. DR2 & DR3: Conditional-expectation probes & counterexamples ===", flush=True)
    witnesses = build_minimal_condition_a_b_witness()
    sm = witnesses["smallest_condition_a"]
    print(
        f"  Minimal Condition (a) witness: n={sm['n']}, perm={sm['perm']}, d0={sm['d0']}, phase_rows={sm['phase_rows']}, shielded={sm['shielded_rows']}"
    )
    for pol, prb in witnesses["smallest_condition_a_probes"].items():
        print(
            f"    {pol:12s}: min_row={prb['min_row']} min_prob={prb['min_prob']:.4f} (min/p={prb['min_prob_over_p']:.3f}) "
            f"E_births={prb['E_births']:.3f} C_eff={prb['C_eff']:.3f} drift/4ps={prb['drift_over_4ps']:.3f}"
        )
    if witnesses["fringe_shield_witness"]:
        fw = witnesses["fringe_shield_witness"]
        print(
            f"  Fringe-row shield witness ({fw['family']} step {fw['step']}, F={fw['F_now']}, shielded_fringe={fw['shielded_fringe_rows']}):"
        )
        for pol, prb in fw["probes"].items():
            print(
                f"    {pol:12s}: min_prob={prb['min_prob']:.4f} min_fringe_prob={prb['min_fringe_prob']:.4f} "
                f"E_F_next={prb['E_F_next']:.2f} vs bound={prb['drift_bound_4ps']:.2f} C_eff={prb['C_eff']:.2f}"
            )
    print("  Condition (b) eps sweep (C_eff = E[births]/(2*p*s); uniform bound is C <= 2.0):")
    for cname, entries in witnesses["condition_b_eps_sweep"].items():
        print(f"    [{cname}]")
        for e in entries:
            if e["policy"] in ("uniform", "hu-hyb", "hu-uni") and e["eps"] in (1.0, 0.25, 0.0625):
                print(
                    f"      eps={e['eps']:6.4f} {e['policy']:8s}: E_births={e['E_births']:6.2f} "
                    f"C_eff={e['C_eff']:7.2f} E_F_next={e['E_F_next']:6.2f} vs 4ps={e['drift_bound_4ps']:5.2f} "
                    f"min_prob/p={e['min_prob_over_p']:.3f} bv_rate={e['budget_viol_rate']:.3f} max_dd={e['max_dd']}/{e['B_t']}"
                )

    summary = {
        "total_transitions_verified": total_transitions,
        "total_interior_aligned_pairs_checked": total_interior_checks,
        "elapsed_sec": round(time.time() - t0, 2),
        "main_eps1": main_results,
        "tiers_k64_eps1": tiers64,
        "eps_sweep": eps_sweep,
        "allP_rescue": allP_rescue,
        "witnesses": witnesses,
    }
    out_path = os.path.join(out_dir, "results.json")
    with open(out_path, "w") as fh:
        json.dump(summary, fh, indent=2)
    print(
        f"\nDone in {summary['elapsed_sec']}s. Verified {total_transitions} transitions, {total_interior_checks} interior aligned-middle pairs. Saved {out_path}."
    )


if __name__ == "__main__":
    main()
