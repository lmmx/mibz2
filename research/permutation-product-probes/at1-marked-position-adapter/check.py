#!/usr/bin/env python3
"""AT-1 marked-position adapter; stdlib only. See README for the cost contract."""
import argparse
import hashlib
import importlib.util
import itertools
import json
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BASELINE = ROOT / 'docs/journal/2026-12-08-routing-and-spelling/rauzy_sample_check.py'
EXPECTED_BASELINE_SHA256 = '460ca64a43dc13088f9e95b98a2a0bb09d41f509577cce05d896360e92e64746'
if hashlib.sha256(BASELINE.read_bytes()).hexdigest() != EXPECTED_BASELINE_SHA256:
    raise RuntimeError('marked-induction baseline differs from the pinned source')
spec = importlib.util.spec_from_file_location('rauzy_reference', BASELINE)
ref = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = ref
spec.loader.exec_module(ref)
ORIGINAL_JOIN = ref.join


def records_from_text(text):
    n = len(text)
    sa = sorted(range(n), key=lambda p: text[p:] + text[:p])
    if any(text == text[k:] + text[:k] for k in range(1, n) if n % k == 0):
        return None
    column = [text[(p - 1) % n] for p in sa]
    records = []
    for c, group in itertools.groupby(column):
        records.append((c, len(list(group))))
    return records, sa.index(0), sa


def prepare(records):
    if not records or any(not isinstance(c, int) or not isinstance(w, int) or w <= 0
                          for c, w in records):
        raise ValueError('nonempty integer-letter runs of positive width required')
    if any(a[0] == b[0] for a, b in zip(records, records[1:])):
        raise ValueError('adjacent equal letters must be one maximal run')
    n = sum(w for _, w in records)
    heads, runs, counts = [], [], Counter()
    row = 0
    for c, w in records:
        heads.append(row)
        runs.append((c, row, w))
        counts[c] += w
        row += w
    start, offset = {}, 0
    for c in sorted(counts):
        start[c] = offset
        offset += counts[c]
    seen, psi = Counter(), [None] * n
    for c, row, width in runs:
        for k in range(width):
            psi[start[c] + seen[c] + k] = row + k
        seen[c] += width
    return heads, runs, psi


def scalar_oracle(psi, heads, primary):
    n = len(psi)
    if not 0 <= primary < n:
        raise ValueError('primary row outside block')
    sa, row = [None] * n, primary
    for p in range(n):
        if sa[row] is not None:
            raise ValueError('input must be a primitive single-cycle cyclic BWT')
        sa[row] = p
        row = psi[row]
    if row != primary:
        raise ValueError('psi does not close at the primary')
    headset, chains, owner = set(heads), {}, {}
    for head in heads:
        row, length = head, 0
        while True:
            owner[row] = (head, length)
            length += 1
            row = psi[row]
            if row in headset:
                break
        chains[head] = (length, row)
    assert len(owner) == n and sum(x[0] for x in chains.values()) == n
    tuples = {b: (*chains[b], *owner[b - 1], sa[b]) for b in heads if b}
    return sa, chains, tuples


def marked_positions(runs, heads, primary, selected, short_heads):
    """Existing batched Rauzy induction, scalar length action; no SA input."""
    n = sum(w for _, _, w in runs)
    marks = sorted(set(heads) | {b - 1 for b in selected} | {primary})
    bits = {row: 1 << j for j, row in enumerate(marks)}
    short_bits = sum(bits[h] for h in short_heads)
    costs = Counter(run_records=len(runs), mark_rows=len(marks),
                    head_marks=len(heads), short_head_marks=len(short_heads),
                    position_queries=len(marks), mark_bitmap_bits=len(marks))

    def counted_join(a, b):
        costs['grammar_joins'] += 1
        costs['joins_carrying_short_head_mark'] += bool((a.marks | b.marks) & short_bits)
        return ORIGINAL_JOIN(a, b)

    ref.join = counted_join
    # Position acquisition needs only the scalar length monoid, not RLE1 states.
    old_table = ref.state_table
    ref.state_table = lambda alphabet: {c: ((0, 1),) for c in alphabet}
    try:
        bands = ref.psi_bands(runs, bits)
        costs['initial_bands'] = len(bands[0])
        root, (phases, ties, rotations) = ref.induce(*bands)
    finally:
        ref.join = ORIGINAL_JOIN
        ref.state_table = old_table
    assert root.size == n
    costs.update(strict_phases=phases, ties=ties, full_loser_rotations=rotations)

    def locate(row):
        word, index, mark = root, 0, bits[row]
        while word.left is not None:
            costs['grammar_descent_edges'] += 1
            costs['short_head_query_edges'] += row in short_heads
            if word.left.marks & mark:
                assert not word.right.marks & mark
                word = word.left
            else:
                index += word.left.size
                word = word.right
        return index

    raw = {row: locate(row) for row in marks}
    positions = {row: (p - raw[primary]) % n for row, p in raw.items()}
    bit_row = {bit: row for row, bit in bits.items()}
    ordered, ordered_raw, stack = [], {}, [(root, 0)]
    while stack:
        word, offset = stack.pop()
        costs['ordered_mark_nodes'] += 1
        if word.left is None:
            row = bit_row[word.marks]
            ordered_raw[row] = offset
            assert raw[row] == offset
            ordered.append(row)
        else:
            if word.right.marks:
                stack.append((word.right, offset + word.left.size))
            if word.left.marks:
                stack.append((word.left, offset))
    costs['ordered_mark_leaves'] = len(ordered)
    anchor_index = ordered.index(primary)
    ordered = ordered[anchor_index:] + ordered[:anchor_index]
    assert [positions[row] for row in ordered] == sorted(positions.values())
    ordered_positions = {row: (p - ordered_raw[primary]) % n
                         for row, p in ordered_raw.items()}
    assert positions == ordered_positions
    return positions, dict(costs), ordered, ordered_positions


def adapt(n, heads, selected, positions):
    """The adapter consumes positions, never psi or a hidden row transcript."""
    costs = Counter(head_order_scan=len(heads), selected_outputs=len(selected))

    class Key:
        def __init__(self, row):
            self.row = row

        def __lt__(self, other):
            costs['head_sort_comparisons'] += 1
            return positions[self.row] < positions[other.row]

    ordered = [key.row for key in sorted(Key(h) for h in heads)]
    order_positions = [positions[h] for h in ordered]
    successor = {h: ordered[(i + 1) % len(heads)] for i, h in enumerate(ordered)}
    output = {}
    for b in selected:
        q, source = positions[b], positions[b - 1]
        lo, hi = 0, len(heads)
        while lo < hi:
            mid = (lo + hi) // 2
            costs['source_predecessor_comparisons'] += 1
            if order_positions[mid] <= source:
                lo = mid + 1
            else:
                hi = mid
        h = ordered[(lo - 1) % len(heads)]
        nxt = successor[b]
        length = (positions[nxt] - q) % n or n
        output[b] = (length, nxt, h, (source - positions[h]) % n, q)
    return output, dict(costs)


def adapt_ordered(n, heads, selected, positions, ordered_marks):
    """Linear adapter when acquisition returns the marked orbit in order."""
    headset = set(heads)
    ordered_heads = [row for row in ordered_marks if row in headset]
    successors = {h: ordered_heads[(i + 1) % len(heads)]
                  for i, h in enumerate(ordered_heads)}
    needed_sources, owners = {b - 1 for b in selected}, {}
    h = ordered_heads[-1]
    for row in ordered_marks:
        if row in headset:
            h = row
        if row in needed_sources:
            owners[row] = (h, (positions[row] - positions[h]) % n)
    output = {b: ((positions[successors[b]] - positions[b]) % n or n,
                  successors[b], *owners[b - 1], positions[b]) for b in selected}
    return output, {'mark_scan_visits': 2 * len(ordered_marks),
                    'head_successor_records': len(heads),
                    'selected_outputs': len(selected)}


def solve(records, primary, selected=None, threshold=4):
    heads, runs, psi = prepare(records)
    selected = sorted(heads[1:] if selected is None else set(selected))
    if not set(selected) <= set(heads[1:]):
        raise ValueError('S must contain nonzero run heads only')
    sa, chains, expected = scalar_oracle(psi, heads, primary)
    short = {h for h in heads if chains[h][0] < threshold}
    positions, acquisition, ordered, ordered_positions = marked_positions(runs, heads, primary, selected, short)
    actual, adapter = adapt(len(psi), heads, selected, positions)
    linear, ordered_cost = adapt_ordered(len(psi), heads, selected, ordered_positions, ordered)
    assert linear == actual
    assert actual == {b: expected[b] for b in selected}
    assert all(p == sa[row] for row, p in positions.items())
    # Independent byte check from the original run records and scalar psi orbit.
    first = sorted(c for c, w in records for _ in range(w))
    text, row = [], primary
    for _ in psi:
        text.append(first[row])
        row = psi[row]
    true_match = {}
    for b in selected:
        q, s, length = sa[b], sa[b - 1], 0
        while length < len(psi) and text[(q + length) % len(psi)] == text[(s + length) % len(psi)]:
            length += 1
        assert length >= actual[b][0] - 1
        true_match[b] = length
    return {
        'n': len(psi), 'r': len(heads), 'primary': primary, 'heads': heads,
        'selected': selected, 'tuples': actual, 'sa': sa, 'psi': psi,
        'true_circular_lce': true_match, 'marked_acquisition': acquisition,
        'adapter': adapter, 'ordered_adapter': ordered_cost, 'scalar_validation': {
            'psi_materialization_writes': len(psi), 'orbit_steps': len(psi),
            'all_chain_steps': len(psi),
            'selected_chain_steps': sum(chains[b][0] for b in selected),
            'short_chain_steps': sum(length for length, _ in chains.values() if length < threshold),
        },
    }


def de_bruijn(order):
    a, out = [0] * (2 * order), []

    def db(t, p):
        if t > order:
            if order % p == 0:
                out.extend(a[1:p + 1])
        else:
            a[t] = a[t - p]
            db(t + 1, p)
            for j in range(a[t - p] + 1, 2):
                a[t] = j
                db(t + 1, t)
    db(1, 1)
    return tuple(out)


def exhaustive():
    aggregate, rows, seam = Counter(), [], None
    query_seen, ambiguity = {}, None
    for alphabet, limit in ((2, 14), (3, 9)):
        for n in range(1, limit + 1):
            totals = Counter(alphabet=alphabet, n=n)
            for text in itertools.product(range(alphabet), repeat=n):
                fixture = records_from_text(text)
                if fixture is None:
                    continue
                records, primary, expected_sa = fixture
                result = solve(records, primary)
                assert result['sa'] == expected_sa
                totals['primitive_words'] += 1
                totals['heads_checked'] += len(result['tuples'])
                for b, record in result['tuples'].items():
                    # Restricting the position-adapter output cannot change an answer.
                    positions = {row: result['sa'][row] for row in set(result['heads']) | {b - 1}}
                    one, _ = adapt(n, result['heads'], [b], positions)
                    assert one[b] == record
                    totals['singleton_outputs_checked'] += 1
                    if ambiguity is None:
                        key = (n, tuple(result['heads']), primary, b,
                               result['sa'][b], result['sa'][b - 1])
                        old = query_seen.get(key)
                        if old is not None and old['tuple'] != record:
                            ambiguity = {'same_n_heads_primary_b_and_two_positions': key,
                                         'first': old,
                                         'second': {'text': text, 'runs': records, 'tuple': record}}
                            query_seen.clear()
                        else:
                            query_seen[key] = {'text': text, 'runs': records, 'tuple': record}
                    length, _, h, j, _ = record
                    totals['span_exceeds_true_match'] += length > result['true_circular_lce'][b]
                    if seam is None and result['sa'][h] + j >= n:
                        seam = {'text': text, 'row': b, 'tuple': record,
                                'source_position': result['sa'][b - 1],
                                'source_head_position': result['sa'][h]}
                for threshold in (1, 2, 4, 8):
                    selected = [b for b, value in result['tuples'].items() if value[0] >= threshold]
                    positions = {row: result['sa'][row] for row in set(result['heads']) | {b - 1 for b in selected}}
                    output, _ = adapt(n, result['heads'], selected, positions)
                    assert output == {b: result['tuples'][b] for b in selected}
                    totals['threshold_sets_checked'] += 1
                for category in ('marked_acquisition', 'adapter', 'ordered_adapter', 'scalar_validation'):
                    for key, value in result[category].items():
                        totals[category + '.' + key] += value
            rows.append(dict(totals))
            aggregate.update({key: value for key, value in totals.items() if key not in ('alphabet', 'n')})
    a, b = (0,), (0, 1)
    family = []
    for _ in range(11):
        fixture = records_from_text(b)
        if fixture:
            family.append({'family': 'fibonacci', 'result': solve(*fixture[:2])})
        a, b = b, b + a
    for order in range(2, 10):
        fixture = records_from_text(de_bruijn(order))
        family.append({'family': 'de_bruijn', 'order': order, 'result': solve(*fixture[:2])})
    return {'aggregate': dict(aggregate), 'by_length': rows, 'seam_witness': seam,
            'selected_position_ambiguity': ambiguity,
            'families': family, 'baseline_sha256': hashlib.sha256(BASELINE.read_bytes()).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--input', type=Path, help='JSON: runs [[letter,width],...], primary, selected (optional)')
    parser.add_argument('--exhaustive', action='store_true')
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    if args.exhaustive:
        result = exhaustive()
    elif args.input:
        data = json.loads(args.input.read_text())
        result = solve(data['runs'], data['primary'], data.get('selected'))
    else:
        records, primary, _ = records_from_text(tuple(map(ord, 'abcabcxabcabcy')))
        result = solve(records, primary, [1])
        result['runs'] = records
    encoded = json.dumps(result, indent=2, sort_keys=True) + '\n'
    if args.output:
        args.output.write_text(encoded)
    else:
        print(encoded, end='')


if __name__ == '__main__':
    main()
