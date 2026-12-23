"""Small-block suite, exhaustive n<=8 oracle, and real Wikidata Open block loader.

Follows Pass1Induction.lean and RankGaps.lean:
- Blocks are maximal-run sequences ((byte, width), ...) with primary row index and limit.
- Primary retention guarantees m >= 1 on every valid block (even if every run is thick).
"""
from __future__ import annotations

import itertools
import json
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class BlockInput:
    runs: tuple[tuple[int, int], ...]
    primary: int
    limit: int
    name: str = ""

    @property
    def n(self) -> int:
        return sum(w for _, w in self.runs)

    @property
    def col(self) -> tuple[int, ...]:
        out: list[int] = []
        for c, w in self.runs:
            out.extend([c] * w)
        return tuple(out)


def runs_of(col: tuple[int, ...] | list[int]) -> tuple[tuple[int, int], ...]:
    if not col:
        return ()
    out: list[tuple[int, int]] = []
    c, w = int(col[0]), 1
    for x in col[1:]:
        xi = int(x)
        if xi == c:
            w += 1
        else:
            out.append((c, w))
            c, w = xi, 1
    out.append((c, w))
    return tuple(out)


def bwt_last_and_orig(text: tuple[int, ...]) -> tuple[tuple[int, ...], int]:
    n = len(text)
    rots = sorted((text[k:] + text[:k], k) for k in range(n))
    last = tuple(text[(k - 1) % n] for _, k in rots)
    orig = next(i for i, (_, k) in enumerate(rots) if k == 0)
    return last, orig


def fixed_suite() -> list[BlockInput]:
    """40 diverse small blocks (n <= 8) for observational-equivalence deduplication.

    Includes Pass1Induction.lean's exact dropped-zero-gap witnesses, primary splits
    at start/interior/end of thick runs, same-byte multiple thick strips (stable sort),
    multi-alphabet q=2,3,4, and all WordIET step kinds (botWins, topWins, equal, selfClose).
    """
    specs: list[tuple[str, tuple[int, ...], int, int]] = [
        # Exact Lean sharpness witnesses (B3a dropped_zero_gaps_not_sound)
        ("lean_witness_L1", (0, 0, 1, 0, 1, 1, 0, 0), 2, 1),
        ("lean_witness_L2", (0, 0, 1, 1, 0, 0, 1, 0), 7, 1),
        # Also the same columns with primary=0 (exercises different primary placement)
        ("lean_L1_p0", (0, 0, 1, 0, 1, 1, 0, 0), 0, 1),
        ("lean_L2_p0", (0, 0, 1, 1, 0, 0, 1, 0), 0, 1),
        # All-thick single run with primary at start, interior, end
        ("single_thick_p0", (0, 0, 0, 0), 0, 1),
        ("single_thick_pmid", (0, 0, 0, 0, 0), 2, 1),
        ("single_thick_pend", (0, 0, 0, 0), 3, 1),
        ("single_thick_lim2_p2", (1, 1, 1, 1, 1, 1), 2, 2),
        # All-thin blocks (no thick strips)
        ("all_thin_q2", (0, 1, 0, 1, 0, 1), 0, 1),
        ("all_thin_q3", (2, 0, 1, 2, 1, 0), 3, 1),
        ("all_thin_lim2", (0, 0, 1, 1, 2, 2), 1, 2),
        # Multiple thick strips of the SAME byte (breaks unstable sort!)
        ("same_byte_2strips", (0, 0, 1, 0, 0, 1, 1), 2, 1),
        ("same_byte_3strips", (0, 0, 1, 0, 0, 2, 0, 0), 2, 1),
        ("same_byte_diff_w", (0, 0, 0, 1, 0, 0, 2, 0), 3, 1),
        ("same_byte_ties_q3", (1, 1, 0, 1, 1, 1, 2, 1), 2, 1),
        ("same_byte_thin_between", (0, 0, 1, 0, 0, 0, 0, 1), 4, 1),
        # Zero-width domain and image gaps
        ("zero_dom_gap_start", (0, 0, 1, 1, 0, 0, 1, 1), 0, 1),
        ("zero_dom_gap_mid", (0, 0, 1, 1, 1, 0, 0, 2), 7, 1),
        ("zero_img_gap", (1, 1, 0, 0, 2, 2, 0, 1), 7, 1),
        ("adjacent_thick_split", (0, 0, 0, 0, 1, 1, 1, 1), 2, 1),
        ("adjacent_thick_split2", (0, 0, 0, 0, 1, 1, 1, 1), 4, 1),
        ("adjacent_thick_split3", (0, 0, 0, 0, 1, 1, 1, 1), 5, 1),
        # Limit=2 edge cases (runs of width 2 stay thin, width 3+ thick)
        ("lim2_mix_a", (0, 0, 0, 1, 1, 2, 2, 2), 3, 2),
        ("lim2_mix_b", (1, 1, 1, 0, 0, 0, 1, 1), 1, 2),
        ("lim2_primary_cuts_thick", (2, 2, 2, 2, 2, 0, 1, 1), 2, 2),
        ("lim2_primary_leaves_thin", (0, 0, 0, 0, 1, 1, 1, 0), 3, 2),
        # Multi-alphabet q=4 blocks
        ("q4_perm_strips", (3, 3, 1, 1, 0, 2, 2, 0), 4, 1),
        ("q4_sparse_hi", (0, 0, 255, 255, 10, 10, 5, 255), 6, 1),
        ("q4_mixed_gaps", (2, 0, 0, 3, 1, 1, 0, 3), 0, 1),
        ("q4_same_byte", (2, 2, 3, 2, 2, 1, 0, 2), 5, 1),
        # Small edge sizes n=2..5
        ("n2_thin", (1, 0), 0, 1),
        ("n2_thick", (0, 0), 1, 1),
        ("n3_split", (1, 1, 1), 1, 1),
        ("n3_mix", (0, 0, 1), 2, 1),
        ("n4_selfclose", (0, 0, 1, 1), 0, 1),
        ("n5_equal", (1, 0, 0, 1, 1), 0, 1),
        # Real-style BWT columns of short words
        ("bwt_banana_like", *bwt_last_and_orig((1, 0, 2, 0, 2, 0)), 1),
        ("bwt_abracad", *bwt_last_and_orig((0, 1, 2, 0, 3, 0, 4)), 1),
        ("bwt_periodic", *bwt_last_and_orig((0, 1, 0, 1, 0, 1, 0, 1)), 1),
        ("bwt_runs_word", *bwt_last_and_orig((0, 0, 0, 1, 1, 0, 0, 1)), 1),
    ]
    out = [BlockInput(runs=runs_of(col), primary=p, limit=lim, name=name) for name, col, p, lim in specs]
    assert len(out) == 40
    return out


def exhaustive_suite(include_ternary: bool = True) -> list[BlockInput]:
    """Exhaustive small-block verification suite:
    - Every binary column L in {0,1}^n for n=1..8 (limit=1, p=0 and p=n//2; limit=2, p=0)
    - Every binary column n=1..6 with ALL valid primaries p in 0..n-1 (limit=1)
    - Every ternary column L in {0,1,2}^n for n=1..6 (limit=1, p=0 and p=n//2)
    """
    blocks: list[BlockInput] = []
    # Binary n=1..8
    for n in range(1, 9):
        for col in itertools.product((0, 1), repeat=n):
            rs = runs_of(col)
            if n <= 6:
                for p in range(n):
                    blocks.append(BlockInput(rs, p, 1, f"bin_n{n}_p{p}_l1"))
            else:
                blocks.append(BlockInput(rs, 0, 1, f"bin_n{n}_p0_l1"))
                blocks.append(BlockInput(rs, n // 2, 1, f"bin_n{n}_pm_l1"))
                blocks.append(BlockInput(rs, n - 1, 1, f"bin_n{n}_pe_l1"))
            blocks.append(BlockInput(rs, 0, 2, f"bin_n{n}_p0_l2"))
    # Ternary n=1..6
    if include_ternary:
        for n in range(1, 7):
            for col in itertools.product((0, 1, 2), repeat=n):
                rs = runs_of(col)
                blocks.append(BlockInput(rs, 0, 1, f"tri_n{n}_p0_l1"))
                if n >= 3:
                    blocks.append(BlockInput(rs, n // 2, 1, f"tri_n{n}_pm_l1"))
    return blocks


def load_wikidata_sample(path: str | Path = "/tmp/mibz2-corpora/sample-20.json") -> list[BlockInput]:
    p = Path(path)
    if not p.exists():
        return []
    raw = json.loads(p.read_text())
    return [
        BlockInput(
            runs=tuple((int(c), int(w)) for c, w in item["runs"]),
            primary=int(item["p"]),
            limit=16,
            name=f"wd_blk_{item['id']}",
        )
        for item in raw
    ]
