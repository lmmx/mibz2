#!/usr/bin/env python3
"""Exact Open retained-set/chain comparison; all constructors here are scalar oracles."""
import argparse
import itertools
import json
from collections import Counter
from pathlib import Path


def bwt(text):
    n = len(text)
    sa = sorted(range(n), key=lambda q: text[q:] + text[:q])
    column = [text[(q - 1) % n] for q in sa]
    runs = []
    for c in column:
        if runs and runs[-1][0] == c:
            runs[-1][1] += 1
        else:
            runs.append([c, 1])
    return runs, sa.index(0), sa


def primitive(text):
    return all(text != text[k:] + text[:k] for k in range(1, len(text)) if len(text) % k == 0)


def geometry(runs, primary):
    if not runs or any(not isinstance(w, int) or w <= 0 for _, w in runs):
        raise ValueError('nonempty positive-width runs required')
    if any(runs[i][0] == runs[i-1][0] for i in range(1, len(runs))):
        raise ValueError('runs must be maximal')
    column = [c for c, w in runs for _ in range(w)]
    n = len(column)
    if not 0 <= primary < n:
        raise ValueError('primary outside rows')
    counts = Counter(column)
    starts, total = {}, 0
    for c in sorted(counts):
        starts[c] = total
        total += counts[c]
    psi, seen, heads, row = [0] * n, Counter(), [], 0
    for c, w in runs:
        heads.append(row)
        for j in range(w):
            psi[starts[c] + seen[c] + j] = row + j
        seen[c] += w
        row += w
    sa, row, text = [-1] * n, primary, []
    first = sorted(column)
    for q in range(n):
        if sa[row] != -1:
            raise ValueError('primary psi orbit is not primitive/full length')
        sa[row] = q
        text.append(first[row])
        row = psi[row]
    assert row == primary
    expected_runs, expected_primary, expected_sa = bwt(text)
    assert (expected_runs, expected_primary, expected_sa) == (runs, primary, sa)
    return psi, sa, text, set(heads)


def returns(psi, marks):
    graph, steps = {}, 0
    for start in marks:
        row, length = psi[start], 1
        while row not in marks:
            row = psi[row]
            length += 1
        graph[start] = (row, length)
        steps += length
    assert steps == len(psi)  # Disjoint arcs partition the primitive cycle.
    return graph, steps


def project(graph, heads, primary):
    """One orbit pass over the refined graph, then O(r) nondependent lookups."""
    row = min(heads)
    head, offset, membership, chains, touches = row, 0, {}, {}, Counter()
    positions, q = {}, 0
    while row not in membership:
        positions[row] = q
        if row in heads:
            head, offset = row, 0
        membership[row] = (head, offset)
        touches[head] += 1
        nxt, length = graph[row]
        offset += length
        q += length
        if nxt in heads:
            chains[head] = (offset, nxt)
        row = nxt
    assert row == min(heads)
    n, primary_position = q, positions[primary]
    positions = {row: (q - primary_position) % n for row, q in positions.items()}
    return positions, membership, chains, touches, n


def analyse(runs, primary, selected=None, limit=16, threshold=4, two_pass=False):
    if limit < 0:
        raise ValueError("limit must be nonnegative")
    psi, sa, text, heads = geometry(runs, primary)
    n = len(psi)
    selected = heads - {0} if selected is None else set(selected)
    if not selected <= heads - {0}:
        raise ValueError('selected rows must be nonzero maximal run heads')
    exact, _ = returns(psi, heads)
    retained, row = {primary}, 0
    for _, width in runs:
        if width <= limit:
            retained.update(range(row, row + width))
        row += width
    sources = {b - 1 for b in selected}
    refined = retained | heads | sources
    original, open_steps = returns(psi, retained)
    graph, refined_steps = returns(psi, refined)
    pos, membership, chains, touches, size = project(graph, heads, primary)
    if two_pass:
        pos, row, q = {}, primary, 0
        while row not in pos:
            pos[row] = q
            row, length = graph[row]
            q += length
        assert row == primary and q == n
    assert size == n and all(pos[row] == sa[row] for row in refined)
    assert chains == {h: (length, nxt) for h, (nxt, length) in exact.items()}
    oracle_membership = {}
    for h, (_, length) in exact.items():
        row = h
        for j in range(length):
            oracle_membership[row] = (h, j)
            row = psi[row]
    assert all(membership[row] == oracle_membership[row] for row in refined)
    tuples = []
    for b in sorted(selected):
        length, nxt = chains[b]
        h, j = membership[b-1]
        assert (pos[h] + j) % n == sa[b-1]
        match = 0
        while match < n and text[(sa[b]+match) % n] == text[(sa[b-1]+match) % n]:
            match += 1
        assert match >= length - 1
        tuples.append(dict(head=b, length=length, next_head=nxt, source_head=h,
                           source_offset=j, sa=pos[b], source_sa=sa[b-1],
                           true_cyclic_match=match, copyable_within_span=min(match, length)))
    long_heads = {h for h, (length, _) in chains.items() if length >= threshold}
    counts = dict(n=n, r=len(heads), selected=len(selected),
                  retained=len(retained), refined=len(refined),
                  hidden_heads=len(heads-retained), hidden_sources=len(sources-retained),
                  direct_edge_wrong=sum(original.get(h) != exact[h] for h in selected),
                  scalar_psi_build_rows=n, scalar_validation_psi_steps=n,
                  scalar_head_walk_steps=n, scalar_open_oracle_steps=open_steps,
                  scalar_refined_oracle_steps=refined_steps,
                  refined_projection_dependent_edges=len(graph),
                  position_translation_records=len(graph),
                  short_chain_membership_edges=sum(v for h, v in touches.items() if h not in long_heads),
                  long_selected_scalar_steps=sum(chains[h][0] for h in selected & long_heads))
    if two_pass:
        counts['refined_position_dependent_edges'] = counts.pop('position_translation_records')
        counts['refined_membership_dependent_edges'] = counts.pop('refined_projection_dependent_edges')
    return dict(runs=runs, primary=primary, limit=limit, heads=sorted(heads),
                retained=sorted(retained), refined=sorted(refined),
                open_edges=[[h, *original[h]] for h in sorted(original)],
                tuples=tuples, counts=counts)


def census(two_pass=False):
    groups = []
    for alphabet, maximum in [('01', 14), ('012', 9)]:
        sums = {limit: Counter() for limit in (0, 1, 2, 4, 16)}
        words = 0
        for n in range(1, maximum+1):
            for word in itertools.product(alphabet, repeat=n):
                if not primitive(word):
                    continue
                words += 1
                runs, primary, _ = bwt(list(word))
                for limit, total in sums.items():
                    total.update(analyse(runs, primary, limit=limit, two_pass=two_pass)['counts'])
        groups.append(dict(alphabet=alphabet, maximum=maximum, words=words,
                           limits={str(k): dict(v) for k, v in sums.items()}))
    families = []
    for k in (1, 2, 4, 8, 16, 32, 64, 128):
        for name, word in [('unary_tail', 'a'*k+'b'),
                           ('repeated_prefix', 'abc'*k+'x'+'abc'*k+'y')]:
            runs, primary, _ = bwt(list(word))
            families.append(dict(name=name, k=k, limits={str(limit): analyse(runs, primary, limit=limit, two_pass=two_pass)['counts']
                            for limit in (0, 1, 2, 4, 16)}))
    runs, primary, _ = bwt(list('abcabcxabcabcy'))
    return dict(exhaustive=groups, families=families,
                trace=[analyse(runs, primary, limit=limit, two_pass=two_pass) for limit in (0, 1, 2, 4, 16)])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--input', type=Path, help='JSON: runs, primary, optional selected')
    p.add_argument('--text', default='abcabcxabcabcy')
    p.add_argument('--limit', type=int, default=16)
    p.add_argument('--census', action='store_true')
    p.add_argument('--two-pass', action='store_true', help='reproduce the initial dependent-work counters')
    a = p.parse_args()
    if a.census:
        result = census(a.two_pass)
    elif a.input:
        data = json.loads(a.input.read_text())
        result = analyse(data['runs'], data['primary'], data.get('selected'), a.limit, two_pass=a.two_pass)
    else:
        runs, primary, _ = bwt(list(a.text))
        result = analyse(runs, primary, limit=a.limit, two_pass=a.two_pass)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == '__main__':
    main()
