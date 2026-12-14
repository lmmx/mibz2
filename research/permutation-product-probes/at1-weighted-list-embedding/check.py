#!/usr/bin/env python3
"""Compressed weighted-list -> cyclic RLBWT, with deliberately scalar oracles."""
import argparse
import itertools
import json
from bisect import bisect_right
from collections import Counter
from pathlib import Path


def encode(weights, successor, start):
    """Linear compressed encoder. No orbit walk or weighted ranks are computed.

    Precondition: successor is a single cyclic permutation, positive int weights.
    Single-cycle validation is separately charged by the caller.
    """
    m = len(weights)
    if m < 2 or len(successor) != m:
        raise ValueError("at least two nodes and a successor permutation required")
    occupied = [False] * m
    for nxt in successor:
        if type(nxt) is not int or not 0 <= nxt < m or occupied[nxt]:
            raise ValueError("successor must be a permutation")
        occupied[nxt] = True
    if any(type(w) is not int or w <= 0 for w in weights):
        raise ValueError("weights must be positive integers")
    if not 0 <= start < m:
        raise ValueError("invalid primary node")
    predecessor = [0] * m
    for i, nxt in enumerate(successor):
        predecessor[nxt] = i
    runs = []
    starts = []
    row = 0

    def emit(symbol, width):
        if not width:
            return
        if runs and runs[-1][0] == symbol:
            runs[-1][1] += width
        else:
            runs.append([symbol, width])

    # Alphabet: a_i=i < d_j=m+j. In the a_i group, the earliest
    # text position sorts first because the following delimiter exceeds a_i.
    for i, weight in enumerate(weights):
        starts.append(row)
        previous = predecessor[i]
        emit(previous if weights[previous] == 1 else m + previous, 1)
        emit(i, max(0, weight - 2))
        row += max(1, weight - 1)
    # Each present unique d_i rotation is preceded by a_i.
    for i, weight in enumerate(weights):
        if weight > 1:
            emit(i, 1)
    nonunit = sum(w > 1 for w in weights)
    return {"runs": runs, "primary": starts[start], "node_heads": starts,
            "n": sum(weights), "r": len(runs),
            "alphabet": m + nonunit,
            "encoder_counts": {"permutation_validation_entries": m,
                               "weight_validation_entries": m,
                               "predecessor_entries": m,
                               "alphabet_prefix_entries": m,
                               "run_emit_calls": 2 * m + nonunit,
                               "alphabet_count_entries": m,
                               "total_weight_entries": m,
                               "text_order_dependent_hops": 0}}


def list_oracle(weights, successor, start):
    ranks = {}
    node, rank = start, 0
    while node not in ranks:
        ranks[node] = rank
        rank += weights[node]
        node = successor[node]
    if node != start or len(ranks) != len(weights):
        raise ValueError("successor must be one cycle")
    return ranks


def rle(values):
    out = []
    for value in values:
        if out and out[-1][0] == value:
            out[-1][1] += 1
        else:
            out.append([value, 1])
    return out


def rotation_oracle(text):
    sa = sorted(range(len(text)), key=lambda q: text[q:] + text[:q])
    return sa, [text[(q - 1) % len(text)] for q in sa]


def scalar_contract(runs, primary, selected=None):
    """AT-1 tuple oracle from runs. Materializes n rows and charges this explicitly.

    Heads include row 0. Source for b>0 is row b-1; row 0 uses cyclic n-1
    only for complete oracle output and is not in the specification's S.
    """
    last = [c for c, width in runs for _ in range(width)]
    n = len(last)
    totals, seen, cumulative = Counter(last), Counter(), {}
    offset = 0
    for c in sorted(totals):
        cumulative[c] = offset
        offset += totals[c]
    psi = [None] * n
    for row, c in enumerate(last):
        lf = cumulative[c] + seen[c]
        seen[c] += 1
        psi[lf] = row
    sa = [None] * n
    row = primary
    for q in range(n):
        if sa[row] is not None:
            raise ValueError("BWT is not one primitive cycle")
        sa[row] = q
        row = psi[row]
    if row != primary:
        raise ValueError("BWT orbit does not close")
    heads = {0} | {i for i in range(1, n) if last[i] != last[i - 1]}
    membership, chains = {}, {}
    for h in sorted(heads):
        row, length = h, 0
        while True:
            membership[row] = [h, length]
            length += 1
            row = psi[row]
            if row in heads:
                break
        chains[h] = [length, row]
    chosen = sorted(heads if selected is None else selected)
    if any(h not in heads for h in chosen):
        raise ValueError("selected rows must be run heads")
    result = {}
    for b in chosen:
        h, j = membership[(b - 1) % n]
        length, nxt = chains[b]
        result[b] = {"ell": length, "next": nxt, "source_head": h,
                     "source_offset": j, "sa": sa[b]}
        assert sa[(b - 1) % n] == (sa[h] + j) % n
    return {"tuples": result, "sa": sa, "psi": psi,
            "counts": {"expanded_rows": n, "psi_build_rows": n,
                       "primary_dependent_steps": n,
                       "all_chain_dependent_steps": n,
                       "selected_tuple_lookups": len(chosen)}}


def check_case(weights, successor, start):
    encoded = encode(weights, successor, start)
    ranks = list_oracle(weights, successor, start)
    order = sorted(ranks, key=ranks.get)
    m = len(weights)
    text = [c for i in order
            for c in ([i] if weights[i] == 1 else [i] * (weights[i] - 1) + [m + i])]
    sa, last = rotation_oracle(text)
    assert rle(last) == encoded["runs"]
    assert sa[encoded["primary"]] == 0
    oracle = scalar_contract(encoded["runs"], encoded["primary"])
    assert sa == oracle["sa"]
    # Independently obtain every tuple by sorting the explicit head positions.
    ordered_heads = sorted(oracle["tuples"], key=lambda h: sa[h])
    positions = [sa[h] for h in ordered_heads]
    for k, h in enumerate(ordered_heads):
        nxt = ordered_heads[(k + 1) % len(ordered_heads)]
        source_position = sa[(h - 1) % len(text)]
        source_index = bisect_right(positions, source_position) - 1
        source_head = ordered_heads[source_index]
        expected = {"ell": (sa[nxt] - sa[h]) % len(text) or len(text),
                    "next": nxt, "source_head": source_head,
                    "source_offset": (source_position - sa[source_head]) % len(text),
                    "sa": sa[h]}
        assert oracle["tuples"][h] == expected
    assert encoded["r"] <= 3 * m
    for i, head in enumerate(encoded["node_heads"]):
        assert head in oracle["tuples"]
        assert sa[head] == ranks[i]
    return encoded, oracle


def trace():
    text = list("abcabcxabcabcy")
    sa, last = rotation_oracle(text)
    result = scalar_contract(rle(last), sa.index(0), [1])
    assert result["tuples"][1] == {"ell": 7, "next": 0, "source_head": 0,
                                    "source_offset": 0, "sa": 7}
    q, source, lcp = 7, 0, 0
    while lcp < len(text) and text[(q + lcp) % len(text)] == text[(source + lcp) % len(text)]:
        lcp += 1
    assert lcp == 6
    return {"text": "".join(text), "runs": rle(last), "primary": sa.index(0),
            "tuple": result["tuples"][1], "true_cyclic_lcp": lcp,
            "destination_span": "".join(text[7:14]),
            "source_span": "".join(text[:7]), "scalar_counts": result["counts"]}


def suite():
    rows = []
    for m in range(2, 6):
        cases, max_runs = 0, 0
        for tail in itertools.permutations(range(1, m)):
            order = (0,) + tail
            successor = [None] * m
            for i, nxt in zip(order, order[1:] + order[:1]):
                successor[i] = nxt
            for weights in itertools.product(range(1, 4), repeat=m):
                for start in range(m):
                    encoded, _ = check_case(weights, successor, start)
                    max_runs = max(max_runs, encoded["r"])
                    cases += 1
        rows.append({"nodes": m, "cases": cases, "max_runs": max_runs})
    large = encode([10**30, 1, 10**30 + 1], [2, 0, 1], 2)
    assert large["r"] <= 9
    return {"status": "PASS", "enumeration": rows,
            "total_cases": sum(row["cases"] for row in rows),
            "trace": trace(), "large_compressed_only": large}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, help="JSON weights, successor, start")
    parser.add_argument("--runs", type=Path, help="JSON runs, primary, selected")
    args = parser.parse_args()
    if args.input and args.runs:
        parser.error("use either --input or --runs")
    if args.runs:
        data = json.loads(args.runs.read_text())
        out = scalar_contract(data["runs"], data["primary"], data["selected"])
    elif args.input:
        data = json.loads(args.input.read_text())
        out = encode(data["weights"], data["successor"], data["start"])
        out["validation_ranks"] = list_oracle(data["weights"], data["successor"], data["start"])
        out["validation_dependent_hops"] = len(data["weights"])
    else:
        out = suite()
    print(json.dumps(out, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
