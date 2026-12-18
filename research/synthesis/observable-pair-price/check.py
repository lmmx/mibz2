"""Interval-only pair-round predictor and row-wise differential checks."""

from __future__ import annotations

import argparse
import bisect
import collections
import contextlib
import hashlib
import io
import itertools
import json
from pathlib import Path
import random
import sys

ROOT = Path(__file__).resolve().parents[3]
JOURNAL = ROOT / 'docs/journal/2026-12-08-routing-and-spelling'
sys.path.insert(0, str(JOURNAL))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import phase_rounds as phase


def charts(rows, f, obs):
    """Reference adapter: row-wise cost, outside the interval predictor."""
    pos = {x: i for i, x in enumerate(rows)}
    out = []
    for i, x in enumerate(rows):
        if out and out[-1][1] == i and out[-1][2] + i - out[-1][0] == pos[f[x]] and out[-1][3] == obs[x]:
            lo, _, image, word = out[-1]
            out[-1] = (lo, i + 1, image, word)
        else:
            out.append((i, i + 1, pos[f[x]], obs[x]))
    return out


class Intervals:
    """Disjoint ordered half-open intervals with prefix measure."""

    def __init__(self, records):
        self.records = sorted(records)
        self.starts = [a for a, _, _ in self.records]
        self.ends = [b for _, b, _ in self.records]
        self.prefix = [0]
        for i, (a, b, _) in enumerate(self.records):
            assert a < b and (i == 0 or self.ends[i - 1] <= a)
            self.prefix.append(self.prefix[-1] + b - a)

    def at(self, x):
        i = bisect.bisect_right(self.starts, x) - 1
        return self.records[i][2] if i >= 0 and x < self.ends[i] else None

    def rank(self, x):
        """Position of an old boundary after deletion."""
        i = bisect.bisect_right(self.starts, x) - 1
        removed = 0 if i < 0 else self.prefix[i] + min(x - self.starts[i], self.ends[i] - self.starts[i])
        return x - removed


def predict(bands, atoms, selected):
    """Only d interval records and selected overlay atoms; no row permutation."""
    n = bands[-1][1]
    removed = Intervals((atoms[k][0], atoms[k][1], k) for k in selected)
    incoming = Intervals((atoms[k][0] - (bands[k[0]][2] - bands[k[0]][0]),
                          atoms[k][1] - (bands[k[0]][2] - bands[k[0]][0]), k)
                         for k in selected)
    sources = {a for a, _ in selected}
    targets = {b for _, b in selected}
    assert sources.isdisjoint(targets)
    assert removed.prefix[-1] < n
    edges = sorted(set(removed.starts + removed.ends + incoming.starts + incoming.ends))
    fragments = []
    contacts = 0
    for a, b, image, word in bands:
        delta = image - a
        cuts = [a] + edges[bisect.bisect_right(edges, a):bisect.bisect_left(edges, b)] + [b]
        previous = None
        for lo, hi in zip(cuts, cuts[1:]):
            deletion = removed.at(lo)
            pair = incoming.at(lo)
            assert deletion is None or pair is None
            marker = ('F', deletion) if deletion is not None else ('S', pair) if pair is not None else None
            contacts += previous is not None and marker is not None and previous != marker
            previous = marker
            if deletion is not None:
                continue
            target = lo + delta
            value = word
            if pair is not None:
                target_band = bands[pair[1]]
                target += target_band[2] - target_band[0]
                value += target_band[3]
            assert removed.rank(target + hi - lo) - removed.rank(target) == hi - lo
            fragments.append((removed.rank(lo), removed.rank(hi), removed.rank(target), value))
    result = []
    for a, b, image, word in fragments:
        if result and result[-1][1] == a and result[-1][2] + a - result[-1][0] == image and result[-1][3] == word:
            lo, _, start, previous_word = result[-1]
            result[-1] = (lo, b, start, previous_word)
        else:
            result.append((a, b, image, word))
    top = {a for a, _, _, _ in bands} | {n}
    bottom = {c for _, _, c, _ in bands} | {n}
    corners = top & bottom
    bound = len(bands) + sum(1 - (atoms[k][0] in corners) - (atoms[k][1] in corners) for k in selected) - contacts
    return result, {'bound': bound, 'contacts': contacts, 'fragments': len(fragments), 'joins': len(fragments) - len(result)}


class Check:
    def __init__(self):
        self.counts = collections.Counter()
        self.gaps = collections.Counter()
        self.witness = None
        self.rows = []

    def compare(self, name, mode, rows, f, obs, selected, group):
        lab, d = oc.bands(rows, f, obs)
        atoms, _, _, _ = oc.structure(rows, f, lab)
        old = charts(rows, f, obs)
        assert len(old) == d
        predicted, stats = predict(old, atoms, selected)
        removed = {rows[i] for k in selected for i in range(atoms[k][0], atoms[k][1])}
        keep, g, value = oc.induce(rows, f, obs, removed)
        expected = charts(keep, g, value)
        assert predicted == expected, (name, mode, old, selected, predicted, expected)
        assert len(expected) == oc.bands(keep, g, value)[1]
        atom_of = {rows[i]: k for k in selected for i in range(atoms[k][0], atoms[k][1])}
        assert stats['contacts'] == oc.price_T(rows, f, lab, removed, atom_of)
        gap = stats['bound'] - len(expected)
        assert gap >= 0, (name, mode, gap)
        self.counts[group] += 1
        self.gaps[(mode, gap)] += 1
        if gap and mode == 'itin':
            witness = {'name': name, 'rows': rows, 'map': [f[x] for x in rows],
                       'observables': [obs[x] for x in rows], 'bands': old,
                       'selected': selected, 'predicted': predicted, **stats,
                       'actual': len(expected), 'gap': gap}
            if self.witness is None or (len(rows), len(old)) < (len(self.witness['rows']), len(self.witness['bands'])):
                self.witness = witness
        return keep, g, value

    def trajectory(self, name, perm, labels, mode, policy, seed):
        rows, f, obs = oc.init(perm, labels, mode)
        rng = random.Random(seed)
        rounds = pair_rounds = strict = 0
        while len(rows) > 1:
            lab, d = oc.bands(rows, f, obs)
            inverse = {y: x for x, y in f.items()}
            block = {y for y in rows if lab[inverse[y]] == lab[y]}
            if block:
                rows, f, obs = oc.induce(rows, f, obs, block)
            else:
                atoms, corners, _, _ = oc.structure(rows, f, lab)
                if policy == 'phase':
                    selected = phase.phases(rows, f, lab, atoms, corners)
                    if not selected:
                        selected = [k for k in atoms if k[0] != k[1]][:1]
                else:
                    choices = []
                    for _ in range(16):
                        partition = {a for a in range(d) if rng.random() < 0.5}
                        sel = oc.choose(rows, f, lab, d, atoms, corners, partition, policy)
                        choices.append((sum(atoms[k][1] - atoms[k][0] for k in sel), sel))
                    selected = max(choices, key=lambda x: x[0])[1]
                    if not selected:
                        selected = [k for k in atoms if k[0] != k[1]][:1]
                before = self.gaps[(mode, 0)]
                rows, f, obs = self.compare(f'{name}/{policy}/round-{rounds}', mode, rows, f, obs, selected, 'trajectory')
                strict += self.gaps[(mode, 0)] == before
                pair_rounds += 1
            rounds += 1
        assert len(obs[rows[0]]) == len(perm) if mode == 'itin' else obs[rows[0]] == len(perm)
        self.rows.append({'case': name, 'mode': mode, 'policy': policy, 'rounds': rounds,
                          'pair_rounds': pair_rounds, 'strict_rounds': strict})


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--quick', action='store_true')
    parser.add_argument('--output', type=Path, default=Path(__file__).with_name('results.json'))
    args = parser.parse_args()
    fixture = Check()
    fixture.compare('four-row-word-join', 'itin', [0, 1, 2, 3],
                    {0: 1, 1: 2, 2: 3, 3: 0},
                    {0: (0,), 1: (1,), 2: (0, 1), 3: (2,)},
                    [(0, 1)], 'fixture')
    width = 1 << 40
    huge, _ = predict([(0, width, width, (0,)), (width, 2 * width, 0, (1,))],
                      {(0, 1): (width, 2 * width, 2)}, [(0, 1)])
    assert huge == [(0, width, 0, (0, 1))]
    check = Check()
    specs = ((2, 6 if args.quick else 9), (3, 4 if args.quick else 6))
    columns = 0
    for alphabet, limit in specs:
        for n in range(1, limit + 1):
            for col in itertools.product(range(alphabet), repeat=n):
                columns += 1
                perm, labels = oc.bwt_input(col)
                rows, f, obs = oc.init(perm, labels, 'itin')
                lab, d = oc.bands(rows, f, obs)
                atoms, corners, _, _ = oc.structure(rows, f, lab)
                for mask in range(1 << d):
                    partition = {a for a in range(d) if mask >> a & 1}
                    for policy in ('full', 'c1', 'stretch'):
                        selected = oc.choose(rows, f, lab, d, atoms, corners, partition, policy)
                        check.compare(str(col), 'itin', rows, f, obs, selected, 'initial')
    print('initial columns', columns, 'comparisons', check.counts['initial'], flush=True)
    cases = {name: oc.bwt_input(col) for name, col in oc.rc.corpus().items()}
    for k in (4, 8, 16, 32):
        cases[f'tiers-{k}'] = oc.tier_double(k)
    for k in (4, 8, 16, 25):
        cases[f'binary-{k}'] = oc.bwt_input(oc.Lk(k))
    rng = random.Random(1729)
    for n in (16, 32, 64, 128):
        for repeat in range(4 if args.quick else 25):
            order = list(range(n))
            rng.shuffle(order)
            perm = [0] * n
            for a, b in zip(order, order[1:] + order[:1]):
                perm[a] = b
            cases[f'cycle-{n}-{repeat}'] = oc.perm_input(perm)
    for name, (perm, labels) in cases.items():
        for mode in ('itin', 'height'):
            for policy in ('phase', 'stretch', 'c1', 'full'):
                check.trajectory(name, perm, labels, mode, policy, 9)
    result = {'source_pin': 'c3f6f0b5fb08df07b56e0ce61980139085f91b16',
              'source_hashes': {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
                                for path in sorted(JOURNAL.glob('*.py'))},
              'corpus_text_sha256': hashlib.sha256((JOURNAL / 'README.md').read_text()[:2500].encode()).hexdigest(),
              'quick': args.quick, 'initial_columns': columns, 'counts': dict(check.counts),
              'four_row_fixture': fixture.witness, 'huge_width_fixture': width,
              'gaps': [{'mode': mode, 'gap': gap, 'count': count} for (mode, gap), count in sorted(check.gaps.items())],
              'witness': check.witness, 'trajectories': check.rows}
    args.output.write_text(json.dumps(result, indent=2) + '\n')
    print('comparisons', dict(check.counts), 'gaps', dict(sorted(check.gaps.items())))
    print('witness', None if check.witness is None else (check.witness['name'], len(check.witness['rows']), check.witness['bound'], check.witness['actual']))


if __name__ == '__main__':
    main()
