"""Count encoded text bytes needed by clipped residual windows on cyclic BWTs.

Usage: python context_union_census.py --repo /path/to/mibz2 --price-grammar
or:    python context_union_census.py --files FILE [FILE ...]
Reads the first 200,000 decoded bytes per proxy, as in the journal.
Requires NumPy. Uses explicit cyclic rotations by prefix doubling as an oracle.
"""

import argparse
import bz2
from pathlib import Path

import numpy as np


def rle1(data):
    result = bytearray()
    p = 0
    while p < len(data):
        end = p + 1
        while end < min(len(data), p + 259) and data[end] == data[p]:
            end += 1
        length = end - p
        result.extend(bytes([data[p]]) * min(length, 4))
        if length >= 4:
            result.append(length - 4)
        p = end
    return bytes(result)


def cyclic_sa(text):
    n = len(text)
    index = np.arange(n)
    rank = text.astype(np.int64)
    step = 1
    while step < 2 * n:
        second = rank[(index + step) % n]
        order = np.lexsort((second, rank))
        changes = (rank[order[1:]] != rank[order[:-1]]) | (second[order[1:]] != second[order[:-1]])
        rank[order] = np.cumsum(np.r_[0, changes])
        if rank.max() + 1 == n:
            return order
        step *= 2
    raise ValueError("this census assumes a primitive cyclic text")


def residual_ends(text):
    sa = cyclic_sa(text)
    column = text[(sa - 1) % len(text)]
    joins = np.flatnonzero(column[1:] != column[:-1]) + 1
    runs = np.r_[0, joins, len(text)]
    last_end = {}
    pairs = []
    for a, b in zip(runs[:-1], runs[1:]):
        c = int(column[a])
        if c in last_end:
            pairs.append((sa[last_end[c]], sa[a]))
        last_end[c] = b - 1
    p, q = np.array(pairs, dtype=int).reshape(-1, 2).T
    return len(runs) - 1, p, q, sa, column


def union(starts, width, n):
    if not len(starts) or not width:
        return 0
    starts = np.unique(starts)
    gaps = np.diff(np.r_[starts, starts[0] + n])
    return int(np.minimum(gaps, width).sum())


def pool_bitmap(marks, width, n):
    result = np.zeros(n, dtype=bool)
    for p in marks:
        end = p + width
        result[p : min(end, n)] = True
        if end > n:
            result[: end - n] = True
    return result


def adjacent_limits(text, sa, last, clip, available=None):
    """Return capped-residual adjacent LCP values by walking each gap chain once."""
    n = len(text)
    inverse = np.empty(n, dtype=int)
    inverse[sa] = np.arange(n)
    psi = inverse[(sa + 1) % n]
    lf = inverse[(sa - 1) % n]
    first = text[sa]
    stops = np.flatnonzero((first[1:] != first[:-1]) | (psi[1:] != psi[:-1] + 1)) + 1
    ends = stops[first[stops] == first[stops - 1]]
    residual = np.zeros(n, dtype=int)
    residual[ends] = 1
    active = ends
    for d in range(1, clip):
        if available is not None:
            ready = available[(sa[active] + d) % n] & available[(sa[active - 1] + d) % n]
            active = active[ready]
        same = text[(sa[active] + d) % n] == text[(sa[active - 1] + d) % n]
        active = active[same]
        residual[active] += 1
        if not len(active):
            break
    heights = np.full(n, -1, dtype=int)
    heights[0] = 0
    for x in stops:
        h = residual[x]
        while True:
            assert heights[x] == -1
            heights[x] = h
            if last[x - 1] != last[x]:
                break
            x = lf[x]
            h += 1
    assert np.all(heights >= 0)
    return heights


def greedy_spell_mask(sa, h, threshold, ordinary, radius):
    n = len(sa)
    limits = np.zeros(n, dtype=int)
    sources = np.full(n, -1, dtype=int)
    extent = h[1:]
    for distance in range(1, min(radius + 1, n)):
        if distance > 1:
            extent = np.minimum(extent[:-1], h[distance:])
        a, b = sa[:-distance], sa[distance:]
        later = np.maximum(a, b)
        length = np.minimum(extent, n - later)
        if ordinary:
            length = np.minimum(length, np.abs(b - a))
        np.maximum.at(limits, later, length)
        attained = length == limits[later]
        sources[later[attained]] = np.minimum(a, b)[attained]
    spelled = np.ones(n, dtype=bool)
    p = 0
    plan = []
    while p < n:
        extent = limits[p]
        if extent >= threshold:
            spelled[p : p + extent] = False
            plan.append((p, sources[p], extent))
            p += extent
        else:
            p += 1
    return spelled, plan


def verify_hole_emission(text, pool, spelled, plan):
    """Overlay ready context bytes, direct spelling of residual gaps, and copies."""
    recovered = np.zeros_like(text)
    known = pool | spelled
    recovered[known] = text[known]
    for p, q, width in plan:
        assert 0 <= q < p
        for d in np.flatnonzero(~pool[p : p + width]):
            assert known[q + d]
            recovered[p + d] = recovered[q + d]
            known[p + d] = True
    assert np.all(known) and np.array_equal(recovered, text)


def census(name, raw):
    text = np.frombuffer(rle1(raw), dtype=np.uint8)
    n = len(text)
    r, p, q, sa, column = residual_ends(text)
    marks = np.unique(np.r_[p, q])
    gap = np.diff(np.r_[marks, marks[0] + n]) if len(marks) else np.array([], dtype=int)
    print(f"{name}: n={n}, r={r}, pairs={len(p)}, marks={len(marks)}")
    one_terminal_letter = adjacent_limits(text, sa, column, 1)
    spelled, plan = greedy_spell_mask(sa, one_terminal_letter, 8, True, 1)
    print(
        f"  no context pool, terminal first-letter credit, L=8, k=1, "
        f"ordinary copies={len(plan)}, coverage={1 - spelled.mean():.5f}"
    )
    for clip in (16, 64, 128):
        budget = min(clip - 1, n)
        active = np.ones(len(p), dtype=bool)
        probes = staged = 0
        for start in range(0, budget, 8):
            width = min(8, budget - start)
            a, b = p[active], q[active]
            probes += len(a)
            staged += union((np.r_[a, b] + start) % n, width, n)
            same = np.ones(len(a), dtype=bool)
            for s in range(start, start + width):
                same &= text[(a + s) % n] == text[(b + s) % n]
            active[active] = same
        retained = union(marks, budget, n)
        assert retained == np.minimum(gap, budget).sum()
        print(
            f"  clip={clip:3d}, uniform_U={retained}, U/n={retained / n:.4f}, "
            f"eight_byte_stage_union/n={staged / n:.4f}, word_pairs/n={probes / n:.4f}, "
            f"gaps_gt_B={np.count_nonzero(gap > budget)}"
        )
        pooled = pool_bitmap(marks, budget, n)
        assert pooled.sum() == retained
        heights = adjacent_limits(text, sa, column, clip)
        holes_before = np.r_[0, np.cumsum(~pooled)]
        hole_starts = np.flatnonzero((~pooled) & np.r_[True, pooled[:-1]])
        for start in (sa[:-1], sa[1:]):
            left = np.minimum(n, start + one_terminal_letter[1:])
            right = np.minimum(n, start + heights[1:])
            assert np.all(holes_before[left] == holes_before[right])
        for threshold in (8, 16):
            for ordinary in (False, True):
                for radius in (1, 2):
                    spelled, plan = greedy_spell_mask(sa, heights, threshold, ordinary, radius)
                    verify_hole_emission(text, pooled, spelled, plan)
                    if plan:
                        dest, _, widths = np.asarray(plan).T
                        starts_inside = np.searchsorted(
                            hole_starts, dest + widths
                        ) - np.searchsorted(hole_starts, dest, side="right")
                        hole_copies = int((starts_inside + ~pooled[dest]).sum())
                    else:
                        hole_copies = 0
                    print(
                        f"    L={threshold}, k={radius}, ordinary={ordinary}, copies={len(plan)}, "
                        f"hole_copy_fragments={hole_copies}, "
                        f"spelled/n={spelled.mean():.5f}, "
                        f"spelled_outside_pool/n={(spelled & ~pooled).mean():.5f}, "
                        f"copied_outside_pool/n={(~spelled & ~pooled).mean():.5f}"
                    )
        for max_clip in (64, 128):
            if max_clip <= clip:
                continue
            extended = adjacent_limits(text, sa, column, max_clip, available=pooled)
            for radius in (1, 2):
                spelled, plan = greedy_spell_mask(sa, extended, 8, False, radius)
                verify_hole_emission(text, pooled, spelled, plan)
                print(
                    f"    reuse pool {clip} up to {max_clip}, L=8, k={radius}, "
                    f"copies={len(plan)}, spelled/n={spelled.mean():.5f}, "
                    f"spelled_outside_pool/n={(spelled & ~pooled).mean():.5f}, "
                    f"copied_outside_pool/n={(~spelled & ~pooled).mean():.5f}"
                )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--repo", type=Path)
    group.add_argument("--files", nargs="+", type=Path)
    parser.add_argument(
        "--price-grammar",
        action="store_true",
        help="also reproduce the elementary right-end grammar and its pool cover",
    )
    args = parser.parse_args()
    if args.repo is not None:
        tests = [
            (
                "JSON",
                args.repo
                / "docs/journal/2026-10-29-cooperative-decoder/coop-decoder-20261029T174657Z.jsonl",
            ),
            (
                "JSONL",
                args.repo / "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl",
            ),
            ("Rust", args.repo / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"),
        ]
    else:
        tests = [(p.name, p) for p in args.files]
    for name, path in tests:
        opener = bz2.open if path.suffix == ".bz2" else open
        with opener(path, "rb") as file:
            raw = file.read(200_000)
        census(name, raw)
        if args.price_grammar:
            from grammar_prefix_price import price
            from context_hole_cover_check import price_text

            encoded = rle1(raw)
            order = cyclic_sa(np.frombuffer(encoded, dtype=np.uint8))
            r, g, terms = price(encoded, order, (15, 63), 8)
            for b, (compact, nonalias, joins) in terms.items():
                print(
                    f"  grammar B={b}, r={r}, g={g}, compact_words={compact}, "
                    f"nonalias_words={nonalias}, nonalias_joins={joins}"
                )
            price_text(encoded, name)


if __name__ == "__main__":
    main()
