#!/usr/bin/env python3
"""Exact scalar threshold-selection ledger; stdlib, run records are the input.

All dense arrays and explicit cyclic SA are validation-only and separately
charged. The candidate uses an O(r)-space run-native psi index, binary search
per step, and no oracle lengths or positions.
"""
import argparse
from bisect import bisect_right
from collections import Counter
import itertools
import json
from pathlib import Path


class Runs:
    def __init__(self, records):
        if not records or any(not isinstance(w, int) or w <= 0 for _, w in records):
            raise ValueError("nonempty positive-width run records required")
        if any(a[0] == b[0] for a, b in zip(records, records[1:])):
            raise ValueError("adjacent equal symbols are not maximal runs")
        self.records = records
        counts = Counter()
        for c, w in records:
            counts[c] += w
        offsets = {}
        at = 0
        for c in sorted(counts):
            offsets[c] = at
            at += counts[c]
        self.n = at
        seen = Counter()
        self.heads, self.dest, self.widths, self.chars = [], [], [], []
        at = 0
        for c, w in records:
            self.heads.append(at)
            self.dest.append(offsets[c] + seen[c])
            self.widths.append(w)
            self.chars.append(c)
            seen[c] += w
            at += w
        self.headset = set(self.heads)
        by_symbol = {c: [] for c in counts}
        for i, c in enumerate(self.chars):
            by_symbol[c].append(i)
        self.order = [i for c in sorted(counts) for i in by_symbol[c]]
        self.fstarts = [self.dest[i] for i in self.order]

    def psi(self, row):
        i = self.order[bisect_right(self.fstarts, row) - 1]
        return self.heads[i] + row - self.dest[i]

    def lf(self, row):
        i = bisect_right(self.heads, row) - 1
        return self.dest[i] + row - self.heads[i]

    def first(self, row):
        return self.chars[self.order[bisect_right(self.fstarts, row) - 1]]


def scalar_oracle(index, primary):
    n = index.n
    if not 0 <= primary < n:
        raise ValueError("primary outside column")
    sa, text, row = [None] * n, [], primary
    for position in range(n):
        if sa[row] is not None:
            raise ValueError("psi is not one primitive cycle")
        sa[row] = position
        text.append(index.first(row))
        row = index.psi(row)
    if row != primary:
        raise ValueError("psi cycle does not close")
    chains, membership = {}, {}
    for b in index.heads:
        row, length = b, 0
        while True:
            membership[row] = (b, length)
            row = index.psi(row)
            length += 1
            if row in index.headset:
                chains[b] = (length, row)
                break
    assert len(membership) == n
    assert sum(length for length, _ in chains.values()) == n
    return sa, text, chains, membership


def discover(index, threshold):
    """Classify by L-1 prefix steps, retain cursor, finish only selected heads."""
    if threshold < 1:
        raise ValueError("threshold must be positive")
    output = {}
    classification = continuation = short_steps = short_heads = 0
    for b in index.heads[1:]:
        row, length, stopped = b, 0, False
        while length < threshold - 1:
            row = index.psi(row)
            length += 1
            classification += 1
            if row in index.headset:
                stopped = True
                break
        if stopped:
            short_heads += 1
            short_steps += length
            continue
        while True:
            row = index.psi(row)
            length += 1
            continuation += 1
            if row in index.headset:
                output[b] = (length, row)
                break
    return output, dict(classification=classification, continuation=continuation,
                        short_steps=short_steps, short_heads=short_heads,
                        total=classification + continuation)


def supplied(index, heads):
    out, steps, source_steps = {}, 0, 0
    for b in heads:
        if b not in index.headset or b == 0:
            raise ValueError("selected rows must be nonzero run heads")
        row, length = b, 0
        while True:
            row = index.psi(row)
            length += 1
            steps += 1
            if row in index.headset:
                break
        h, offset = b - 1, 0
        while h not in index.headset:
            h = index.lf(h)
            offset += 1
            source_steps += 1
        out[b] = dict(ell=length, next_head=row, source_head=h, source_offset=offset)
    return out, dict(next_head_psi_steps=steps, source_membership_lf_steps=source_steps)


def solve(records, primary, threshold, heads=None):
    index = Runs(records)
    sa, text, chains, membership = scalar_oracle(index, primary)
    selected, ledger = discover(index, threshold)
    expected = {b: value for b, value in chains.items() if b and value[0] >= threshold}
    assert selected == expected
    total = sum(v[0] for b, v in chains.items() if b)
    assert ledger['total'] == total
    assert ledger['classification'] == sum(min(v[0], threshold - 1)
                                           for b, v in chains.items() if b)
    assert ledger['short_steps'] == sum(v[0] for b, v in chains.items()
                                      if b and v[0] < threshold)
    requested = sorted(selected if heads is None else heads)
    out, supplied_ledger = supplied(index, requested)
    for b, item in out.items():
        assert (item['ell'], item['next_head']) == chains[b]
        assert (item['source_head'], item['source_offset']) == membership[b - 1]
        assert (sa[item['source_head']] + item['source_offset']) % index.n == sa[b - 1]
        item['SA'] = sa[b]
        item['source_SA'] = sa[b - 1]
        # True cyclic match is a validator, not the chain-span answer.
        match = 0
        while match < index.n and text[(sa[b] + match) % index.n] == text[(sa[b - 1] + match) % index.n]:
            match += 1
        item['true_match'] = match
    return dict(n=index.n, r=len(records), primary=primary, threshold=threshold,
                selected=sorted(selected), answers=out, discover=ledger,
                supplied=supplied_ledger, anchor_chain_length=chains[0][0],
                preprocessing=dict(run_records=len(records), space_words_O_r=True,
                                   ordering='three run scans and symbol sorting: O(r + sigma log sigma)'),
                validation=dict(psi_lap=index.n, all_chain_steps=index.n,
                                position_answers='supplied by validation lap, not by next-head queries'))


def encode(word):
    n = len(word)
    sa = sorted(range(n), key=lambda p: word[p:] + word[:p])
    records = []
    for p in sa:
        c = word[(p - 1) % n]
        if records and records[-1][0] == c:
            records[-1][1] += 1
        else:
            records.append([c, 1])
    return records, sa.index(0), sa


def primitive(word):
    n = len(word)
    return all(word != word[k:] + word[:k] for k in range(1, n) if n % k == 0)


def exhaustive(alphabet, limit):
    rows = []
    for n in range(1, limit + 1):
        row = dict(n=n, words=0, thresholds=0, total_steps=0, classification=0,
                   continuation=0, short_steps=0, supplied_selected_steps=0)
        for word in itertools.product(range(alphabet), repeat=n):
            if not primitive(word):
                continue
            records, primary, explicit_sa = encode(word)
            index = Runs(records)
            sa, decoded, chains, membership = scalar_oracle(index, primary)
            assert sa == explicit_sa and tuple(decoded) == word
            row['words'] += 1
            for threshold in range(1, n + 2):
                selected, ledger = discover(index, threshold)
                assert selected == {b: v for b, v in chains.items() if b and v[0] >= threshold}
                assert ledger['total'] == n - chains[0][0]
                assert ledger['classification'] == sum(min(v[0], threshold - 1) for b, v in chains.items() if b)
                assert ledger['short_steps'] == sum(v[0] for b, v in chains.items() if b and v[0] < threshold)
                answers, cost = supplied(index, selected)
                for b, answer in answers.items():
                    assert (answer['source_head'], answer['source_offset']) == membership[b - 1]
                    assert (answer['ell'], answer['next_head']) == chains[b]
                    assert (sa[answer['source_head']] + answer['source_offset']) % n == sa[b - 1]
                row['thresholds'] += 1
                row['total_steps'] += ledger['total']
                for key in ('classification', 'continuation', 'short_steps'):
                    row[key] += ledger[key]
                row['supplied_selected_steps'] += cost['next_head_psi_steps']
        rows.append(row)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--input', type=Path, help='JSON {runs:[[symbol,width],...], primary:int, selected:[heads], threshold:int}')
    parser.add_argument('--exhaustive', action='store_true')
    args = parser.parse_args()
    if args.input:
        value = json.loads(args.input.read_text())
        result = solve(value['runs'], value['primary'], value.get('threshold', 1), value.get('selected'))
    elif args.exhaustive:
        result = dict(binary=exhaustive(2, 14), ternary=exhaustive(3, 9))
    else:
        records, primary, _ = encode(tuple('abcabcxabcabcy'))
        result = dict(runs=records, cases=[solve(records, primary, l) for l in (1, 2, 3, 4, 7, 8)])
        chosen = result['cases'][4]['answers'][1]
        assert chosen == dict(ell=7, next_head=0, source_head=0, source_offset=0, SA=7, source_SA=0, true_match=6)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == '__main__':
    main()
