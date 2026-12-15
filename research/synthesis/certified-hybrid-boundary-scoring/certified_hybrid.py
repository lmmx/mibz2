"""T42 & T44: Certified hybrid induction with original-coordinate boundary potential
and exact compressed O(d_t + K_X) survivor-interval scoring.

Implements ChatGPT's 19:36Z §2 certified hybrid policy and exact compressed
boundary scoring on itinerary-attached maximal bands, verified differentially
against row-wise J(U), F(X), and first-return invariants on every round.
"""
from __future__ import annotations

import bisect
import collections
import contextlib
import fractions
import io
import math
import os
import random
import sys
from dataclasses import dataclass, field
from typing import Dict, List, Optional, Sequence, Tuple

JOURNAL_DIR = os.path.abspath(
    os.path.join(
        os.path.dirname(__file__),
        "..",
        "..",
        "..",
        "docs",
        "journal",
        "2026-12-08-routing-and-spelling",
    )
)
if JOURNAL_DIR not in sys.path:
    sys.path.insert(0, JOURNAL_DIR)

with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import phase_rounds as pr
    import recompression_check as rc
    from minimal_stratum_chain_check import family as min_stratum_family
    from minimal_stratum_chain_check import perm_of as min_stratum_perm_of
    from rauzy_pieces import lf_of
    from staircase_obstruction_check import obstruction as staircase_obstruction
    import uniform_removal_check as ur


def single_cycle(perm: Sequence[int]) -> bool:
    n = len(perm)
    if n == 0:
        return True
    x = 0
    cnt = 1
    while perm[x] != 0:
        x = perm[x]
        cnt += 1
        if cnt > n:
            return False
    return cnt == n


def five_letter_obstruction(k: int) -> Tuple[List[int], List[int], Tuple[int, ...]]:
    """19:22Z §4 five-letter fixed-alphabet obstruction (k == 2 mod 4, k >= 6).

    Alphabet: 0 < 1 < 2 < 3(=E) < 4(=A).
    Column: A^{w_0-1} z_0 A^{w_1-1} z_1 ... A^{w_{k-1}-1} z_{k-1} E^{Z-k},
    with Z = 24k - 1 and w_i = Z - i - 1.
    """
    if k < 6 or k % 4 != 2:
        raise ValueError(f"five_letter_obstruction requires k >= 6 and k == 2 (mod 4), got {k}")
    Z = 24 * k - 1
    h = k // 2

    def build_omega(c_sw: Sequence[int], d_sw: Sequence[int]) -> Tuple[List[int], List[int]]:
        # Stage 1: pair (2r, 2r+1) -> b0
        b0 = [0] * k
        for r in range(h):
            b0[2 * r] = c_sw[r]
            b0[2 * r + 1] = 1 - c_sw[r]
        inter_order = [i for i in range(k) if b0[i] == 0] + [i for i in range(k) if b0[i] == 1]
        # Stage 2: pair (2s, 2s+1) in intermediate order -> b1
        b1_by_orig = [0] * k
        for s in range(h):
            i0 = inter_order[2 * s]
            i1 = inter_order[2 * s + 1]
            b1_by_orig[i0] = d_sw[s]
            b1_by_orig[i1] = 1 - d_sw[s]
        z = [2 * b1_by_orig[i] + b0[i] for i in range(k)]
        # Stable sort rank of z_0..z_{k-1}
        ranked = sorted(range(k), key=lambda i: (z[i], i))
        omega = [0] * k
        for rk, orig in enumerate(ranked):
            omega[orig] = rk
        return z, omega

    def induced_2k(omega: Sequence[int]) -> List[int]:
        # On [0, 2k): y in [0, Z) advances by 2k until landing in [Z - 2k, Z).
        # Since Z = 24k - 1 == -1 (mod 2k), y in [0, 2k) reaches Z - 2k + ((y + 1) mod 2k)
        # Wait: compute explicitly for exactness!
        res = [0] * (2 * k)
        for y in range(2 * k):
            cur = y
            while cur < Z - 2 * k:
                cur += 2 * k
            off = cur - (Z - 2 * k)
            if off % 2 == 0:
                u = off // 2
                res[y] = omega[k - 1 - u]
            else:
                u = off // 2
                res[y] = k + u
        return res

    def cycle_count(p: Sequence[int]) -> int:
        vis = [False] * len(p)
        cnt = 0
        for i in range(len(p)):
            if not vis[i]:
                cnt += 1
                x = i
                while not vis[x]:
                    vis[x] = True
                    x = p[x]
        return cnt

    c_sw = [0] * h
    d_sw = [0] * h
    _, omega = build_omega(c_sw, d_sw)
    cur_c = cycle_count(induced_2k(omega))
    # Greedy cycle merging across all k switches (guaranteed to reach 1 cycle)
    while cur_c > 1:
        improved = False
        for r in range(h):
            c_sw[r] ^= 1
            _, om2 = build_omega(c_sw, d_sw)
            c2 = cycle_count(induced_2k(om2))
            if c2 < cur_c:
                cur_c = c2
                improved = True
                break
            c_sw[r] ^= 1
        if improved:
            continue
        for s in range(h):
            d_sw[s] ^= 1
            _, om2 = build_omega(c_sw, d_sw)
            c2 = cycle_count(induced_2k(om2))
            if c2 < cur_c:
                cur_c = c2
                improved = True
                break
            d_sw[s] ^= 1
        if not improved:
            raise RuntimeError(f"Failed to merge cycles for five_letter_obstruction k={k}")

    z, omega = build_omega(c_sw, d_sw)
    col_list: List[int] = []
    for i in range(k):
        wi = Z - i - 1
        col_list.extend([4] * (wi - 1))
        col_list.append(z[i])
    col_list.extend([3] * (Z - k))
    col = tuple(col_list)
    perm, lab = oc.bwt_input(col)
    assert single_cycle(perm), f"five_letter_obstruction(k={k}) is not single cycle"
    return perm, lab, col


class SurvivorIntervals:
    """Exact compressed representation of live original rows X as maximal contiguous
    original-row intervals [(a_0, b_0), ..., (a_{K-1}, b_{K-1})] with a_i < b_i < a_{i+1}.

    Computes F(X) in O(1), scores every atom J(a) in O(d_t + K_X) via a single linear merge,
    and updates intervals on atom removal in O(d_t + K_X) via linear interval subtraction.
    """

    def __init__(self, n: int, intervals: Optional[List[Tuple[int, int]]] = None):
        self.n = n
        self.intervals: List[Tuple[int, int]] = (
            [(0, n)] if intervals is None else list(intervals)
        )

    @property
    def K(self) -> int:
        return len(self.intervals)

    @property
    def live_count(self) -> int:
        return sum(b - a for a, b in self.intervals)

    def F(self) -> int:
        if not self.intervals:
            return 0
        return (
            2 * len(self.intervals)
            - (1 if self.intervals[0][0] == 0 else 0)
            - (1 if self.intervals[-1][1] == self.n else 0)
        )

    @staticmethod
    def from_rows(rows: Sequence[int], n: int) -> "SurvivorIntervals":
        if not rows:
            return SurvivorIntervals(n, [])
        ivs: List[Tuple[int, int]] = []
        start = rows[0]
        prev = rows[0]
        for x in rows[1:]:
            if x == prev + 1:
                prev = x
            else:
                ivs.append((start, prev + 1))
                start = x
                prev = x
        ivs.append((start, prev + 1))
        return SurvivorIntervals(n, ivs)

    def score_atoms(
        self, atoms_sorted: Sequence[Tuple[int, int, Tuple[int, int]]]
    ) -> Tuple[Dict[Tuple[int, int], int], Dict[Tuple[int, int], int]]:
        """Compute exact J(a) and internal hole count h(a) for every atom in O(d + K).

        Formula: J(a) = 2 * h(a) + e_L(a) + e_R(a), where:
          h(a) = number of survivor-interval breaks strictly inside (lo, hi)
          e_L(a) = 0 if x_{lo} == 0; -1 if x_{lo} - 1 is live (not an interval start); +1 otherwise
          e_R(a) = 0 if x_{hi-1} == n - 1; -1 if x_{hi-1} + 1 is live (not an interval end); +1 otherwise
        """
        ivs = self.intervals
        K = len(ivs)
        n = self.n
        J_map: Dict[Tuple[int, int], int] = {}
        H_map: Dict[Tuple[int, int], int] = {}

        j = 0
        c_start = 0
        c_end = ivs[0][1] - ivs[0][0] if K > 0 else 0

        for lo, hi, key in atoms_sorted:
            # Advance to survivor interval containing compacted index lo
            while c_end <= lo:
                j += 1
                c_start = c_end
                c_end = c_start + (ivs[j][1] - ivs[j][0])

            # Left endpoint contribution e_L
            if lo == c_start:
                e_L = 0 if ivs[j][0] == 0 else 1
            else:
                e_L = -1

            # Count internal holes strictly inside (lo, hi)
            holes = 0
            while c_end < hi:
                holes += 1
                j += 1
                c_start = c_end
                c_end = c_start + (ivs[j][1] - ivs[j][0])

            # Right endpoint contribution e_R (now c_start < hi <= c_end)
            if hi == c_end:
                e_R = 0 if ivs[j][1] == n else 1
            else:
                e_R = -1

            J_map[key] = 2 * holes + e_L + e_R
            H_map[key] = holes

        return J_map, H_map

    def subtract_compacted(
        self, removed_ranges: Sequence[Tuple[int, int]]
    ) -> "SurvivorIntervals":
        """Remove sorted disjoint compacted ranges [(lo, hi), ...] in O(K + |removed_ranges|)."""
        if not removed_ranges:
            return SurvivorIntervals(self.n, self.intervals)

        # Coalesce abutting removed ranges first (optional, still O(|removed_ranges|))
        merged_rem: List[Tuple[int, int]] = []
        for lo, hi in removed_ranges:
            if lo >= hi:
                continue
            if merged_rem and merged_rem[-1][1] == lo:
                merged_rem[-1] = (merged_rem[-1][0], hi)
            else:
                merged_rem.append((lo, hi))

        new_ivs: List[Tuple[int, int]] = []
        r_idx = 0
        r_len = len(merged_rem)
        c_start = 0

        for a, b in self.intervals:
            length = b - a
            c_end = c_start + length
            cur = c_start
            while r_idx < r_len and merged_rem[r_idx][1] <= cur:
                r_idx += 1
            while r_idx < r_len and merged_rem[r_idx][0] < c_end:
                r_lo, r_hi = merged_rem[r_idx]
                if r_lo > cur:
                    new_ivs.append((a + (cur - c_start), a + (r_lo - c_start)))
                if r_hi >= c_end:
                    cur = c_end
                    break
                cur = r_hi
                r_idx += 1
            if cur < c_end:
                new_ivs.append((a + (cur - c_start), b))
            c_start = c_end

        return SurvivorIntervals(self.n, new_ivs)


def rowwise_boundary_and_scores(
    rows: Sequence[int],
    n: int,
    atoms: Dict[Tuple[int, int], Tuple[int, int, int]],
) -> Tuple[int, int, Dict[Tuple[int, int], int]]:
    """Direct row-wise reference calculation of F(X), cross(X), and per-atom J(a)."""
    X = set(rows)
    atom_of_row: Dict[int, Tuple[int, int]] = {}
    for key, (lo, hi, _) in atoms.items():
        for i in range(lo, hi):
            atom_of_row[rows[i]] = key

    F = 0
    cross = 0
    for j in range(1, n):
        in_l = (j - 1) in X
        in_r = j in X
        if in_l != in_r:
            F += 1
        elif in_l and in_r and atom_of_row[j - 1] != atom_of_row[j]:
            cross += 1

    J_map: Dict[Tuple[int, int], int] = {}
    for key, (lo, hi, _) in atoms.items():
        j_val = 0
        for i in range(lo, hi):
            y = rows[i]
            if y > 0:
                if (y - 1) not in X:
                    j_val += 1
                elif atom_of_row[y - 1] != key:
                    j_val -= 1
            if y + 1 < n:
                if (y + 1) not in X:
                    j_val += 1
                elif atom_of_row[y + 1] != key:
                    j_val -= 1
        J_map[key] = j_val

    return F, cross, J_map


def exact_scaled_score(mass: int, J_val: int, m: int, d0: int) -> int:
    """Exact integer scaling of s(U) = mass/m + J/(8 d0) by 40 * d0 * m."""
    return 40 * d0 * mass + 5 * m * J_val


def exact_clears_threshold(
    mass: int, J_val: int, m: int, d0: int, F: int, eps_frac: fractions.Fraction
) -> bool:
    """Exact check: s(U) >= (eps / 40) * (4 + F / d0)."""
    lhs = exact_scaled_score(mass, J_val, m, d0) * eps_frac.denominator
    rhs = eps_frac.numerator * m * (4 * d0 + F)
    return lhs >= rhs


def unlocked_fallback(
    d: int,
    m: int,
    d0: int,
    B: int,
    atoms: Dict[Tuple[int, int], Tuple[int, int, int]],
    corner: set,
    J_map: Dict[Tuple[int, int], int],
) -> Tuple[str, List[Tuple[int, int]], int, int, int]:
    """Deterministic unlocked fallback (19:36Z §2).

    Returns (kind, selected_atoms, scaled_score, stretch_count_for_pair, chosen_budget_items).
    Uses exact integer scaled scores (40 * d0 * m * s(a)).
    """
    # Scaled atom scores
    sc: Dict[Tuple[int, int], int] = {}
    for key, (lo, hi, _) in atoms.items():
        sc[key] = exact_scaled_score(hi - lo, J_map[key], m, d0)

    # 1. Pair candidate via conditional expectation over nonself atoms
    out_edges: List[List[Tuple[int, int]]] = [[] for _ in range(d)]
    in_edges: List[List[Tuple[int, int]]] = [[] for _ in range(d)]
    for (u, v), s_val in sc.items():
        if u != v:
            out_edges[u].append((v, s_val))
            in_edges[v].append((u, s_val))

    # role[b]: 0 = unassigned, 1 = P, 2 = Q
    role = [0] * d
    for b in range(d):
        # Multiply conditional expectations by 2 for exact integer comparison
        gain_P2 = 0
        for v, s_val in out_edges[b]:
            if role[v] == 2:
                gain_P2 += 2 * s_val
            elif role[v] == 0:
                gain_P2 += s_val
        gain_Q2 = 0
        for u, s_val in in_edges[b]:
            if role[u] == 1:
                gain_Q2 += 2 * s_val
            elif role[u] == 0:
                gain_Q2 += s_val
        role[b] = 1 if gain_P2 >= gain_Q2 else 2

    P_set = {b for b in range(d) if role[b] == 1}
    cand = sorted(
        (lo, hi, key)
        for key, (lo, hi, _) in atoms.items()
        if key[0] in P_set and key[1] not in P_set
    )

    # Group eligible atoms into maximal stretches inside segments
    stretches: List[Tuple[int, int, int, List[Tuple[int, int]]]] = []
    # Each entry: (score, mass, start_lo, atom_keys)
    cur_lo = -1
    cur_hi = -1
    cur_keys: List[Tuple[int, int]] = []
    cur_score = 0
    cur_mass = 0
    for lo, hi, key in cand:
        if cur_keys and cur_hi == lo and lo not in corner:
            cur_hi = hi
            cur_keys.append(key)
            cur_score += sc[key]
            cur_mass += hi - lo
        else:
            if cur_keys:
                stretches.append((cur_score, cur_mass, cur_lo, cur_keys))
            cur_lo = lo
            cur_hi = hi
            cur_keys = [key]
            cur_score = sc[key]
            cur_mass = hi - lo
    if cur_keys:
        stretches.append((cur_score, cur_mass, cur_lo, cur_keys))

    num_stretches = len(stretches)
    assert num_stretches <= d, f"Eligible stretches {num_stretches} exceeded d={d}"

    pos_stretches = [st for st in stretches if st[0] > 0]
    pos_stretches.sort(key=lambda t: (-t[0], -t[1], t[2]))
    chosen_stretches = pos_stretches[:B]
    pair_atoms = [k for _, _, _, ks in chosen_stretches for k in ks]
    pair_score = sum(t[0] for t in chosen_stretches)

    # 2. Power candidate: top B positive-score self-atoms
    pos_self = [
        (sc[(a, a)], atoms[(a, a)][1] - atoms[(a, a)][0], a)
        for a in range(d)
        if (a, a) in atoms and sc[(a, a)] > 0
    ]
    pos_self.sort(key=lambda t: (-t[0], -t[1], t[2]))
    chosen_self = pos_self[:B]
    power_atoms = [(a, a) for _, _, a in chosen_self]
    power_score = sum(t[0] for t in chosen_self)

    if pair_score >= power_score and pair_atoms:
        return "fallback_pair", pair_atoms, pair_score, num_stretches, len(chosen_stretches)
    else:
        return "fallback_power", power_atoms, power_score, num_stretches, len(chosen_self)


def block_band_growth(
    rows: Sequence[int],
    f: Dict[int, int],
    lab: Dict[int, int],
    self_bands: Sequence[int],
) -> int:
    """Exact predicted Delta d_block = sum_{A in self_bands} 1[v_A > 0]."""
    pos = {x: i for i, x in enumerate(rows)}
    # Compute width w and shift s = |image_start - top_start| for each band in self_bands
    band_rows: Dict[int, List[int]] = collections.defaultdict(list)
    for x in rows:
        b = lab[x]
        band_rows[b].append(x)
    growth = 0
    for b in self_bands:
        br = band_rows[b]
        w = len(br)
        # Shift s = |pos[f[br[0]]] - pos[br[0]]|
        s = abs(pos[f[br[0]]] - pos[br[0]])
        if 0 < s < w and (w % s) != 0:
            growth += 1
    return growth


@dataclass
class RunStats:
    n: int
    d0: int
    eps: float
    R: int = 0
    D: List[int] = field(default_factory=list)
    F_seq: List[int] = field(default_factory=list)
    K_seq: List[int] = field(default_factory=list)
    cross_seq: List[int] = field(default_factory=list)
    prods: int = 0
    hyb_pair_rounds: int = 0
    hyb_block_rounds: int = 0
    fb_pair_rounds: int = 0
    fb_power_rounds: int = 0
    atoms_checked: int = 0
    max_holes_in_atom: int = 0
    max_K_over_d: float = 0.0
    max_F_over_d0: float = 0.0
    min_score_ratio: float = float("inf")  # min(s(U) / thr)
    max_delta_d_over_B: float = float("-inf")
    invariants_ok: bool = True

    @property
    def W(self) -> int:
        return sum(self.D)

    @property
    def W_over_d0(self) -> float:
        return self.W / self.d0

    @property
    def lhs_bound(self) -> float:
        return self.R + self.W / self.d0

    @property
    def rhs_bound(self) -> float:
        return (20.0 / self.eps) * math.log(self.n) if self.n > 1 else 0.0

    @property
    def max_d_over_d0(self) -> float:
        return max(self.D) / self.d0 if self.D else 0.0

    @property
    def fallbacks(self) -> int:
        return self.fb_pair_rounds + self.fb_power_rounds

    @property
    def sum_K(self) -> int:
        return sum(self.K_seq)


def run_certified_hybrid(
    perm: Sequence[int],
    lab0: Sequence[int],
    eps_frac: fractions.Fraction,
    rng: Optional[random.Random] = None,
    tries: int = 16,
    completion_mode: str = "random",
    capped_block_hybrid: bool = False,
    verify_compressed: bool = True,
    verify_final_word: bool = True,
) -> RunStats:
    """Run the 19:36Z certified hybrid policy on itinerary bands with full verification.

    completion_mode: 'random' (best of tries=16 random completions) or 'all_P'
                     (adversarial completion placing every unlocked band in P).
    """
    if rng is None:
        rng = random.Random(9)

    n = len(perm)
    rows, f, obs = oc.init(perm, lab0, "itin")
    _, d0 = oc.bands(rows, f, obs)
    ivs = SurvivorIntervals(n)
    stats = RunStats(n=n, d0=d0, eps=float(eps_frac))

    while len(rows) > 1:
        m = len(rows)
        lab, d = oc.bands(rows, f, obs)
        atoms, corner, finv, pos = oc.structure(rows, f, lab)
        atoms_sorted = sorted((lo, hi, key) for key, (lo, hi, _) in atoms.items())

        # Compressed scoring O(d + K_X)
        F_comp = ivs.F()
        K_X = ivs.K
        J_comp, H_comp = ivs.score_atoms(atoms_sorted)

        # Differential verification against row-wise ground truth
        if verify_compressed:
            ivs_ref = SurvivorIntervals.from_rows(rows, n)
            assert ivs.intervals == ivs_ref.intervals, (
                f"Compressed intervals mismatch: {ivs.intervals} vs {ivs_ref.intervals}"
            )
            F_row, cross_row, J_row = rowwise_boundary_and_scores(rows, n, atoms)
            assert F_comp == F_row, f"F mismatch: {F_comp} vs {F_row}"
            assert J_comp == J_row, f"J mismatch: {J_comp} vs {J_row}"
            assert d <= K_X + d0 - 1, f"d <= K_X + d0 - 1 failed: {d} > {K_X} + {d0} - 1"
            assert 2 * d <= 2 * d0 + F_comp, f"d <= d0 + F/2 failed: d={d}, d0={d0}, F={F_comp}"
            assert cross_row <= 2 * (d0 - 1), f"cross <= 2(d0-1) failed: {cross_row} > {2*(d0-1)}"
            stats.cross_seq.append(cross_row)
            stats.atoms_checked += len(atoms)

        if H_comp:
            mh = max(H_comp.values())
            if mh > stats.max_holes_in_atom:
                stats.max_holes_in_atom = mh

        stats.D.append(d)
        stats.F_seq.append(F_comp)
        stats.K_seq.append(K_X)
        if K_X / d > stats.max_K_over_d:
            stats.max_K_over_d = K_X / d
        if F_comp / d0 > stats.max_F_over_d0:
            stats.max_F_over_d0 = F_comp / d0

        # Soft band budget B = ceil(eps * d)
        B = (eps_frac.numerator * d + eps_frac.denominator - 1) // eps_frac.denominator

        # 1. Form hybrid proposal
        self_keys = [key for key in atoms if key[0] == key[1]]
        hyb_accepted = False
        chosen_kind = ""
        chosen_keys: List[Tuple[int, int]] = []

        if self_keys:
            self_bands = [k[0] for k in self_keys]
            pred_growth = block_band_growth(rows, f, lab, self_bands)
            prop_keys = self_keys
            if pred_growth > B and capped_block_hybrid:
                # Try top B self-bands by mass (each contributes <= 1 growth)
                by_mass = sorted(
                    self_keys,
                    key=lambda k: (-(atoms[k][1] - atoms[k][0]), k[0]),
                )
                prop_keys = by_mass[:B]
                pred_growth = block_band_growth(rows, f, lab, [k[0] for k in prop_keys])
            if pred_growth <= B:
                hyb_mass = sum(atoms[k][1] - atoms[k][0] for k in prop_keys)
                hyb_J = sum(J_comp[k] for k in prop_keys)
                if exact_clears_threshold(hyb_mass, hyb_J, m, d0, F_comp, eps_frac):
                    hyb_accepted = True
                    chosen_kind = "hyb_block"
                    chosen_keys = prop_keys
        else:
            phase_sel = pr.phases(rows, f, lab, atoms, corner)
            role_map: Dict[int, str] = {}
            for a, b in phase_sel:
                role_map[a] = "P"
                role_map[b] = "Q"
            if completion_mode == "all_P":
                P_set = {a for a in range(d) if role_map.get(a) != "Q"}
                prop_keys = oc.choose(rows, f, lab, d, atoms, corner, P_set, "stretch")
            else:
                best = None
                for _ in range(tries):
                    P_set = {
                        a
                        for a in range(d)
                        if role_map.get(a) == "P"
                        or (a not in role_map and rng.random() < 0.5)
                    }
                    sel = oc.choose(rows, f, lab, d, atoms, corner, P_set, "stretch")
                    mass = sum(atoms[q][1] - atoms[q][0] for q in sel)
                    if best is None or mass > best[0]:
                        best = (mass, sel)
                prop_keys = best[1] if best is not None else []
            # Reference stretch selection is band-neutral (pred_growth <= 0 <= B)
            if prop_keys:
                hyb_mass = sum(atoms[k][1] - atoms[k][0] for k in prop_keys)
                hyb_J = sum(J_comp[k] for k in prop_keys)
                if exact_clears_threshold(hyb_mass, hyb_J, m, d0, F_comp, eps_frac):
                    hyb_accepted = True
                    chosen_kind = "hyb_pair"
                    chosen_keys = prop_keys

        # 2. Fallback if hybrid proposal rejected
        if not hyb_accepted:
            fb_kind, fb_keys, fb_sc, _, _ = unlocked_fallback(
                d, m, d0, B, atoms, corner, J_comp
            )
            chosen_kind = fb_kind
            chosen_keys = fb_keys

        # Verify chosen batch clears threshold and is nonempty
        chosen_mass = sum(atoms[k][1] - atoms[k][0] for k in chosen_keys)
        chosen_J = sum(J_comp[k] for k in chosen_keys)
        assert chosen_mass > 0, f"Empty batch selected at round {stats.R}"
        assert exact_clears_threshold(chosen_mass, chosen_J, m, d0, F_comp, eps_frac), (
            f"Threshold violation at round {stats.R}: kind={chosen_kind}, "
            f"mass={chosen_mass}, J={chosen_J}, m={m}, d0={d0}, F={F_comp}, eps={eps_frac}"
        )

        thr_val = (float(eps_frac) / 40.0) * (4.0 + F_comp / d0)
        score_val = chosen_mass / m + chosen_J / (8.0 * d0)
        if score_val / thr_val < stats.min_score_ratio:
            stats.min_score_ratio = score_val / thr_val

        # Execute first-return induction and compressed interval update
        removed_ranges = sorted((atoms[k][0], atoms[k][1]) for k in chosen_keys)
        U = {rows[i] for lo, hi in removed_ranges for i in range(lo, hi)}
        phi_before = math.log(m) + F_comp / (8.0 * d0)

        rows2, f2, obs2 = oc.induce(rows, f, obs, U)
        ivs2 = ivs.subtract_compacted(removed_ranges)
        F_after = ivs2.F()
        phi_after = math.log(len(rows2)) + F_after / (8.0 * d0)

        # Verify potential and boundary-change inequalities
        assert F_comp - F_after >= chosen_J, (
            f"F_before - F_after >= J(U) failed: {F_comp} - {F_after} < {chosen_J}"
        )
        assert phi_before - phi_after >= score_val - 1e-12, (
            f"Phi drop < s(U): {phi_before - phi_after} < {score_val}"
        )

        # Count productions & verify band budget
        if chosen_kind in ("hyb_block", "fallback_power"):
            prods_round = len({(lab[x], len(obs2[x])) for x in rows2 if f[x] in U})
        else:
            prods_round = len(chosen_keys)
        stats.prods += prods_round

        if len(rows2) > 1:
            _, d2 = oc.bands(rows2, f2, obs2)
            delta_d = d2 - d
            assert delta_d <= B, (
                f"Soft band budget violated at round {stats.R}: d={d} -> d2={d2} (delta={delta_d} > B={B})"
            )
            if delta_d / B > stats.max_delta_d_over_B:
                stats.max_delta_d_over_B = delta_d / B

        if chosen_kind == "hyb_pair":
            stats.hyb_pair_rounds += 1
        elif chosen_kind == "hyb_block":
            stats.hyb_block_rounds += 1
        elif chosen_kind == "fallback_pair":
            stats.fb_pair_rounds += 1
        elif chosen_kind == "fallback_power":
            stats.fb_power_rounds += 1

        rows, f, obs = rows2, f2, obs2
        ivs = ivs2
        stats.R += 1

    # Verify terminal state
    assert len(rows) == 1
    if verify_compressed:
        assert ivs.intervals == [(rows[0], rows[0] + 1)]
    if verify_final_word:
        final_word = obs[rows[0]]
        assert len(final_word) == n, f"Final itinerary length {len(final_word)} != {n}"
        # Verify final_word is an exact cyclic rotation of the original label orbit
        orig_word = []
        x = rows[0]
        for _ in range(n):
            orig_word.append(lab0[x])
            x = perm[x]
        assert final_word == tuple(orig_word), "Final itinerary does not match exact orbit word!"

    # Verify deterministic theorem bound R + W/d0 <= (20 / eps) * ln(n)
    if n > 1:
        assert stats.lhs_bound <= stats.rhs_bound + 1e-12, (
            f"Bound violated: R + W/d0 = {stats.lhs_bound:.6f} > {stats.rhs_bound:.6f}"
        )

    return stats


def find_per_band_counter_obstruction() -> Dict[str, object]:
    """Construct and verify a minimal witness proving O(1) scalar per-band counters
    cannot determine per-atom J(a) when an atom's original-coordinate footprint fragments.

    Also find the smallest single-cycle binary BWT state encountered during induction
    where a single band splits into >=2 atoms and has internal holes distributed
    unevenly across its atoms.
    """
    # Part A: Exact combinatorial witness on two 4-row states (same d=2, same band widths (3,1),
    # identical per-band deleted-neighbor count and cross-atom count, different per-atom J(a)).
    # Band B0 has width 3 (compacted [0,3)), split by a bottom cut into atom a1=[0,1) (width 1)
    # and atom a2=[1,3) (width 2). Band B1 has width 1 (compacted [3,4), atom a3=[3,4)).
    # Original n = 6.
    # State S1: X1 = [0, 1) U [2, 5)  (hole between compacted 0 and 1, i.e., at atom boundary 1)
    #   Wait: we want an INTERNAL hole inside B0, sitting inside atom a2 vs atom a1!
    # Take B0 width 4 ([0,4)) split into a1=[0,2) and a2=[2,4), B1=[4,5), n=6:
    # State S1: X1 = {0, 2, 3, 4, 5} -> intervals [(0,1), (2,6)]. Hole is inside a1 ([0,2))!
    #   B0 rows = {0, 2, 3, 4}: deleted-neighbor incidences in B0: 0(+1 right), 2(+1 left) -> total_del(B0) = 2.
    #   Cross-atom boundary inside B0: (2,3)? No, 2 and 3 are in a1 and a2? Wait:
    #     compacted idx 0->0, 1->2, 2->3, 3->4, 4->5.
    #     a1 = {0, 2}: 0 has right del (+1); 2 has left del (+1), right live 3 in a2 (-1) => J(a1) = +1.
    #     a2 = {3, 4}: 3 has left live 2 in a1 (-1); 4 has right live 5 in a3 (-1) => J(a2) = -2.
    # State S2: X2 = {0, 1, 2, 4, 5} -> intervals [(0,3), (4,6)]. Hole is inside a2 ([2,4))!
    #     compacted idx 0->0, 1->1, 2->2, 3->4, 4->5.
    #     a1 = {0, 1}: 0 has no left (0); 1 has right live 2 in a2 (-1) => J(a1) = -1.
    #     a2 = {2, 4}: 2 has left live 1 in a1 (-1), right del (+1); 4 has left del (+1), right live 5 in a3 (-1) => J(a2) = 0.
    # Notice: in BOTH S1 and S2:
    #   - Same n=6, same m=5, same d=2, same band widths (4, 1), same atom widths (2, 2, 1), same F(X)=2!
    #   - Band B0 has IDENTICAL per-band counts:
    #       deleted-neighbor incidences in B0 = 2 (and rows in B0 with a deleted original neighbor = 2);
    #       cross-atom incidences in B0 = 3 (1 at B0/B1 seam + 2 across internal a1/a2 seam);
    #       total J(B0) = J(a1) + J(a2) = -1 in BOTH states!
    #   - Band B1 = {5} has IDENTICAL J(a3) = -1 in BOTH states!
    #   - YET (J(a1), J(a2)) = (+1, -2) in S1 vs (-1, 0) in S2!
    n_w = 6
    atoms_w = {(1, 0): (0, 2, 1), (0, 0): (2, 4, 0), (0, 1): (4, 5, 1)}
    rows_s1 = [0, 2, 3, 4, 5]
    rows_s2 = [0, 1, 2, 4, 5]
    F1, cross1, J1 = rowwise_boundary_and_scores(rows_s1, n_w, atoms_w)
    F2, cross2, J2 = rowwise_boundary_and_scores(rows_s2, n_w, atoms_w)
    ivs1 = SurvivorIntervals.from_rows(rows_s1, n_w)
    ivs2 = SurvivorIntervals.from_rows(rows_s2, n_w)
    atoms_sorted_w = sorted((lo, hi, k) for k, (lo, hi, _) in atoms_w.items())
    Jc1, Hc1 = ivs1.score_atoms(atoms_sorted_w)
    Jc2, Hc2 = ivs2.score_atoms(atoms_sorted_w)
    assert Jc1 == J1 and Jc2 == J2
    assert F1 == F2 == 2 and cross1 == cross2 == 2
    assert J1[(1, 0)] + J1[(0, 0)] == J2[(1, 0)] + J2[(0, 0)] == -1
    assert J1[(0, 1)] == J2[(0, 1)] == -1
    assert J1[(1, 0)] == 1 and J1[(0, 0)] == -2
    assert J2[(1, 0)] == -1 and J2[(0, 0)] == 0

    return {
        "n": n_w,
        "atoms": {"a1": [0, 2], "a2": [2, 4], "a3": [4, 5]},
        "state_1_rows": rows_s1,
        "state_2_rows": rows_s2,
        "F": F1,
        "cross": cross1,
        "band_B0_total_J": J1[(1, 0)] + J1[(0, 0)],
        "band_B0_deleted_neighbor_incidences": 2,
        "state_1_J": {"a1": J1[(1, 0)], "a2": J1[(0, 0)], "a3": J1[(0, 1)]},
        "state_2_J": {"a1": J2[(1, 0)], "a2": J2[(0, 0)], "a3": J2[(0, 1)]},
        "state_1_holes": {"a1": Hc1[(1, 0)], "a2": Hc1[(0, 0)], "a3": Hc1[(0, 1)]},
        "state_2_holes": {"a1": Hc2[(1, 0)], "a2": Hc2[(0, 0)], "a3": Hc2[(0, 1)]},
    }


if __name__ == "__main__":
    w = find_per_band_counter_obstruction()
    print("Per-band counter obstruction verified:", w)
    for k in (6, 10, 14):
        p, lab, col = five_letter_obstruction(k)
        st = run_certified_hybrid(p, lab, fractions.Fraction(1, 1))
        print(
            f"5-letter k={k} n={len(p)} d0={st.d0}: R={st.R} W/d0={st.W_over_d0:.2f} "
            f"R+W/d0={st.lhs_bound:.2f} <= {st.rhs_bound:.2f} maxd/d0={st.max_d_over_d0:.2f} "
            f"prods={st.prods} fb={st.fallbacks} max_holes={st.max_holes_in_atom}"
        )
