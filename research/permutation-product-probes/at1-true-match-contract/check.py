#!/usr/bin/env python3
"""Run-record oracle and exact terminal-byte certificate for AT-1.

Input JSON: {"runs": [["y", 1], ...], "primary": 0, "selected": [1]}.
Only one-character string symbols and positive integer widths are accepted.
Single-cycle psi is required; periodic/multicycle placement is rejected.
"""

import argparse
import itertools
import json
from collections import Counter
from pathlib import Path


def from_text(text):
    """Independent cyclic-rotation SA oracle, used only in differential checks."""
    sa = sorted(range(len(text)), key=lambda q: text[q:] + text[:q])
    last = [text[(q - 1) % len(text)] for q in sa]
    runs = []
    for c in last:
        if not runs or runs[-1][0] != c:
            runs.append([c, 0])
        runs[-1][1] += 1
    return runs, sa.index(0), sa


def primitive(text):
    """Return whether all cyclic rotations are distinct."""
    return all(text != text[k:] + text[:k] for k in range(1, len(text)) if len(text) % k == 0)


def analyse(runs, primary, selected=None, oracle_sa=None):
    """Build the charged scalar oracle and certify selected span terminals."""
    if not runs:
        raise ValueError("runs must be nonempty")
    totals = Counter()
    starts, n = [], 0
    previous = None
    for c, width in runs:
        if not isinstance(c, str) or len(c) != 1:
            raise ValueError("symbols must be single-character strings")
        if type(width) is not int or width <= 0:
            raise ValueError("widths must be positive integers")
        if c == previous:
            raise ValueError("adjacent runs must have different symbols")
        previous = c
        starts.append(n)
        n += width
        totals[c] += width
    if type(primary) is not int or not 0 <= primary < n:
        raise ValueError("primary must be a row")
    heads = set(starts)
    selected = starts if selected is None else selected
    if any(type(b) is not int or b not in heads for b in selected):
        raise ValueError("selected entries must be run heads")
    bucket, total = {}, 0
    for c in sorted(totals):
        bucket[c] = total
        total += totals[c]
    bucket_starts = set(bucket.values())
    seen = Counter()
    lf, psi, last, first = [0] * n, [0] * n, [], [None] * n
    terminal_by_next_head = {}
    for (c, width), start in zip(runs, starts):
        base = bucket[c] + seen[c]
        terminal_by_next_head[start] = base
        for j in range(width):
            lf[start + j] = base + j
            psi[base + j] = start + j
            first[base + j] = c
        last.extend([c] * width)
        seen[c] += width

    # Placement oracle: n dependent steps, separately charged and never hidden.
    sa, row = [-1] * n, primary
    for position in range(n):
        if sa[row] != -1:
            raise ValueError(
                "psi is not one cycle; absolute-placement contract requires primitive input"
            )
        sa[row] = position
        row = psi[row]
    if row != primary:
        raise ValueError("psi does not return to primary")
    if oracle_sa is not None:
        assert sa == oracle_sa
    text = [None] * n
    for row, position in enumerate(sa):
        text[position] = first[row]

    # Scalar all-head partition: each psi edge is visited exactly once.
    member, spans = {}, {}
    for b in starts:
        row, chain = b, []
        while True:
            assert row not in member
            member[row] = (b, len(chain))
            chain.append(row)
            next_row = psi[row]
            if next_row in heads:
                break
            row = next_row
        spans[b] = (chain, next_row)
    assert len(member) == n
    assert sum(len(chain) for chain, _ in spans.values()) == n

    assert sum(terminal_by_next_head[h] in bucket_starts for h in starts) == len(totals)
    results = []
    validation_lcp_pairs = validation_adjacency_iterations = validation_alignment_steps = 0
    for b in selected:
        chain, next_head = spans[b]
        length = len(chain)
        terminal = terminal_by_next_head[next_head]
        assert terminal == chain[-1] == lf[next_head]
        if b == 0:
            assert length == 1
            results.append(
                dict(
                    head=b,
                    ell=length,
                    next_head=next_head,
                    source_head=None,
                    source_offset=None,
                    sa=sa[b],
                    source_sa=None,
                    copy_length=0,
                    terminal=terminal,
                    terminal_literal=first[terminal],
                )
            )
            continue
        h, j = member[b - 1]
        assert (sa[h] + j) % n == sa[b - 1]
        source_row = b - 1
        for k, row in enumerate(chain):
            assert source_row == row - 1
            if k < length - 1:
                assert first[source_row] == first[row]
                assert psi[source_row] + 1 == psi[row]
            source_row = psi[source_row]
            validation_alignment_steps += 1
        # Run-record-only guard after (ell,N) is supplied: no psi calls.
        mismatch = terminal in bucket_starts
        copy_length = length - int(mismatch)
        lcp = 0
        while lcp < n and text[(sa[b] + lcp) % n] == text[(sa[b - 1] + lcp) % n]:
            lcp += 1
        validation_lcp_pairs += min(lcp + 1, n)
        assert copy_length == min(length, lcp)
        assert mismatch == (first[terminal] != first[terminal - 1])
        if mismatch:
            assert lcp == length - 1
        # Frozen source trace predicate: adjacent psi images, without byte labels.
        row, adjacency_span = b, 0
        while True:
            adjacency_span += 1
            validation_adjacency_iterations += 1
            nxt = psi[row]
            if nxt == 0 or psi[row - 1] + 1 != nxt:
                break
            row = nxt
            assert adjacency_span <= n
        results.append(
            dict(
                head=b,
                ell=length,
                next_head=next_head,
                source_head=h,
                source_offset=j,
                sa=sa[b],
                source_sa=sa[b - 1],
                copy_length=copy_length,
                terminal=terminal,
                terminal_literal=first[terminal] if mismatch else None,
                true_cyclic_lcp=lcp,
                adjacency_only_span=adjacency_span,
            )
        )
    return dict(
        n=n,
        r=len(runs),
        primary=primary,
        runs=runs,
        decoded="".join(text),
        rows=results,
        counts=dict(
            run_records_preprocessed=len(runs),
            alphabet_symbols=len(totals),
            scalar_rows_materialized=n,
            scalar_partition_psi_steps=n,
            absolute_position_psi_steps=n,
            selected_span_psi_steps=sum(len(spans[b][0]) for b in selected),
            unselected_partition_psi_steps=sum(
                len(spans[b][0]) for b in starts if b not in selected
            ),
            terminal_guard_queries=sum(b != 0 for b in selected),
            terminal_guard_psi_steps=0,
            validation_true_lcp_symbol_pairs=validation_lcp_pairs,
            validation_adjacency_only_iterations=validation_adjacency_iterations,
            validation_source_alignment_psi_steps=validation_alignment_steps,
        ),
    )


def exhaustive():
    """Check the frozen exhaustive sets and malformed-input guards."""
    report = {}
    for alphabet, limit in (("ab", 14), ("abc", 9)):
        counts = Counter()
        witness = None
        for n in range(1, limit + 1):
            for letters in itertools.product(alphabet, repeat=n):
                text = "".join(letters)
                if not primitive(text):
                    continue
                runs, primary, sa = from_text(text)
                out = analyse(runs, primary, oracle_sa=sa)
                counts["primitive_words"] += 1
                counts["rows"] += n
                counts["heads_including_zero"] += out["r"]
                for row in out["rows"]:
                    if row["head"] == 0:
                        continue
                    counts["nonzero_heads"] += 1
                    counts["terminal_mismatches"] += row["terminal_literal"] is not None
                    counts["adjacency_span_errors"] += row["adjacency_only_span"] != row["ell"]
                    counts["lcp_exceeds_span"] += row["true_cyclic_lcp"] > row["ell"]
                    if witness is None and row["adjacency_only_span"] != row["ell"]:
                        witness = dict(text=text, **row)
        report[alphabet] = dict(
            max_n=limit, counts=dict(counts), first_adjacency_counterexample=witness
        )
    trace = "abcabcxabcabcy"
    runs, primary, sa = from_text(trace)
    report["trace"] = analyse(runs, primary, oracle_sa=sa)
    runs, primary, sa = from_text("abc")
    report["abc_boundary_witness"] = analyse(runs, primary, oracle_sa=sa)
    for malformed in (
        dict(runs=[], primary=0),
        dict(runs=[["a", 0]], primary=0),
        dict(runs=[["a", 1], ["a", 1]], primary=0),
        dict(runs=[["a", 2]], primary=0),
        dict(runs=[["a", 1]], primary=1),
        dict(runs=[["b", 2], ["a", 1]], primary=0, selected=[1]),
    ):
        try:
            analyse(**malformed)
        except ValueError:
            pass
        else:
            raise AssertionError(malformed)
    report["malformed_rejections"] = 6
    return report


def main():
    """Print deterministic JSON from supplied runs or the frozen corpus."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", nargs="?", type=Path)
    parser.add_argument("--exhaustive", action="store_true")
    args = parser.parse_args()
    if args.exhaustive:
        result = exhaustive()
    elif args.input:
        result = analyse(**json.loads(args.input.read_text()))
    else:
        runs, primary, _ = from_text("abcabcxabcabcy")
        result = analyse(runs, primary, selected=[1])
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
