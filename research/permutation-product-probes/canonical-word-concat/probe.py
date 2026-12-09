#!/usr/bin/env python3
"""Exact word algebra proof probe. No probabilistic equality, timing or decoder claim."""
import itertools
import json
import random
from functools import lru_cache
from pathlib import Path


class Arena:
    """Shared raw and canonical nodes; 0 is empty, 1..256 are byte leaves."""

    def __init__(self):
        self.nodes = [(0, -1, -1)] + [(1, b, -1) for b in range(256)]
        self.intern = {}
        self.cat_cache = {}
        self.slice_cache = {}
        self.eq_cache = {}
        self.cat_visits = self.slice_visits = self.eq_visits = 0

    def length(self, root):
        return self.nodes[root][0]

    def raw(self, left, right):
        if not left:
            return right
        if not right:
            return left
        key = (left, right)
        if key not in self.intern:
            self.intern[key] = len(self.nodes)
            self.nodes.append((self.length(left) + self.length(right), left, right))
        return self.intern[key]

    def cat(self, left, right):
        """Canonical concatenation; both inputs MUST already be canonical."""
        self.cat_visits += 1
        if not left:
            return right
        if not right:
            return left
        key = (left, right)
        if key in self.cat_cache:
            return self.cat_cache[key]
        la, lb = self.length(left), self.length(right)
        cut = 1 << ((la + lb - 1).bit_length() - 1)
        if la == cut:
            out = self.raw(left, right)
        elif la > cut:
            out = self.raw(self.slice(left, 0, cut),
                           self.cat(self.slice(left, cut, la - cut), right))
        else:
            out = self.raw(self.cat(left, self.slice(right, 0, cut - la)),
                           self.slice(right, cut - la, la + lb - cut))
        self.cat_cache[key] = out
        return out

    def slice(self, root, start, length):
        """Canonical slice of a canonical input; bounds are checked."""
        self.slice_visits += 1
        n, left, right = self.nodes[root]
        if start < 0 or length < 0 or start + length > n:
            raise ValueError('slice bounds')
        if not length:
            return 0
        if not start and length == n:
            return root
        key = (root, start, length)
        if key in self.slice_cache:
            return self.slice_cache[key]
        cut = self.length(left)
        if start + length <= cut:
            out = self.slice(left, start, length)
        elif start >= cut:
            out = self.slice(right, start - cut, length)
        else:
            out = self.cat(self.slice(left, start, cut - start),
                           self.slice(right, 0, start + length - cut))
        self.slice_cache[key] = out
        return out

    def build(self, word):
        if not word:
            return 0
        if len(word) == 1:
            return word[0] + 1
        cut = 1 << ((len(word) - 1).bit_length() - 1)
        return self.raw(self.build(word[:cut]), self.build(word[cut:]))

    def reachable(self, root):
        seen, stack = set(), [root]
        while stack:
            node = stack.pop()
            if node in seen:
                continue
            seen.add(node)
            n, left, right = self.nodes[node]
            if n > 1:
                stack.extend((left, right))
        return seen

    def expand(self, root):
        n, left, right = self.nodes[root]
        if n == 0:
            return b''
        if n == 1:
            return bytes([left])
        return self.expand(left) + self.expand(right)

    def normalize(self, root, start, length):
        while self.length(root) > 1:
            _, left, right = self.nodes[root]
            cut = self.length(left)
            if start + length <= cut:
                root = left
            elif start >= cut:
                root, start = right, start - cut
            else:
                break
        return root, start

    def equal_range(self, a, sa, b, sb, length):
        """Exact demand-only comparison on arbitrary raw DAGs, no new word nodes."""
        self.eq_visits += 1
        if not length:
            return True
        a, sa = self.normalize(a, sa, length)
        b, sb = self.normalize(b, sb, length)
        if a == b and sa == sb:
            return True
        key = (a, sa, b, sb, length)
        if key in self.eq_cache:
            return self.eq_cache[key]
        if length == 1:
            out = self.nodes[a][1] == self.nodes[b][1]
        else:
            # Normalization means the range crosses a's root split.
            _, left, _ = self.nodes[a]
            first = self.length(left) - sa
            assert 0 < first < length
            out = (self.equal_range(a, sa, b, sb, first)
                   and self.equal_range(a, sa + first, b, sb + first, length - first))
        self.eq_cache[key] = out
        return out

    def equal(self, a, b):
        return self.length(a) == self.length(b) and self.equal_range(a, 0, b, 0, self.length(a))


def coalesce(arena, bands, canonical):
    """Bands: (start, end, displacement, word_id), already source-ordered."""
    out = []
    for lo, hi, delta, word in bands:
        if out and out[-1][1] == lo and out[-1][2] == delta:
            same = out[-1][3] == word if canonical else arena.equal(out[-1][3], word)
            if same:
                prev = out.pop()
                out.append((prev[0], hi, delta, word))
                continue
        out.append((lo, hi, delta, word))
    return out


def debruijn_pairs(alphabet=256, order=2):
    # Fredricksen-Kessler-Maiorana necklace construction.
    a, seq = [0] * (order * alphabet), []

    def db(t, period):
        if t > order:
            if order % period == 0:
                seq.extend(a[1:period + 1])
        else:
            a[t] = a[t - period]
            db(t + 1, period)
            for j in range(a[t - period] + 1, alphabet):
                a[t] = j
                db(t + 1, t)

    db(1, 1)
    return bytes(seq)


def check():
    arena = Arena()
    parenthesizations = comparisons = words = 0
    seen = {}
    for n in range(9):
        for word in itertools.product(range(2), repeat=n):
            word = bytes(word)
            target = arena.build(word)
            assert target not in seen or seen[target] == word
            seen[target] = word
            words += 1

            @lru_cache(None)
            def variants(lo, hi):
                if lo == hi:
                    return ((0, 0),)
                if hi - lo == 1:
                    return ((word[lo] + 1, word[lo] + 1),)
                out = []
                for cut in range(lo + 1, hi):
                    for a, ac in variants(lo, cut):
                        for b, bc in variants(cut, hi):
                            raw = arena.raw(a, b)
                            canon = arena.cat(ac, bc)
                            assert canon == target_for(lo, hi)
                            out.append((raw, canon))
                return tuple(out)

            def target_for(lo, hi):
                return arena.build(word[lo:hi])

            for raw, canonical in variants(0, n):
                assert canonical == target
                assert arena.equal(raw, target)
                parenthesizations += 1
            # Distinct labels and unequal lengths must refuse equality.
            assert arena.equal(target, 0) == (n == 0)
            if n:
                changed = bytes([word[0] ^ 1]) + word[1:]
                assert not arena.equal(target, arena.build(changed))
                comparisons += 1
    rng = random.Random(20261202)
    random_cases = slice_cases = band_cases = 0
    for _ in range(1000):
        word = rng.randbytes(rng.randrange(257))
        a = Arena()
        canonical = a.build(word)
        cuts = sorted([0, len(word)] + [rng.randrange(len(word) + 1) for _ in range(5)])
        raw = canon = 0
        for lo, hi in zip(cuts, cuts[1:]):
            piece = a.build(word[lo:hi])
            raw, canon = a.raw(raw, piece), a.cat(canon, piece)
        assert canon == canonical and a.equal(raw, canonical) and a.equal(canonical, raw)
        assert a.expand(raw) == word
        if word:
            other = a.build(word[:-1] + bytes([word[-1] ^ 1]))
            assert not a.equal(raw, other) and not a.equal(other, raw)
        random_cases += 1
        for _ in range(5):
            lo = rng.randrange(len(word) + 1)
            hi = rng.randrange(lo, len(word) + 1)
            assert a.slice(canonical, lo, hi - lo) == a.build(word[lo:hi])
            slice_cases += 1
        bands = [(0, 2, 4, raw), (2, 4, 4, canonical),
                 (4, 6, -4, canonical), (6, 8, -4, raw)]
        merged = coalesce(a, bands, False)
        assert len(merged) == 2
        for x in range(8):
            old = next(b for b in bands if b[0] <= x < b[1])
            new = next(b for b in merged if b[0] <= x < b[1])
            assert x + old[2] == x + new[2]
            assert a.expand(old[3]) == a.expand(new[3])
        band_cases += 1
    invalid = 0
    a = Arena()
    for start, length in [(-1, 0), (0, -1), (1, 0), (0, 1)]:
        try:
            a.slice(0, start, length)
        except ValueError:
            invalid += 1
    assert invalid == 4
    return {'binary_words': words, 'all_parenthesizations': parenthesizations,
            'unequal_cases': comparisons, 'random_cases': random_cases,
            'slice_cases': slice_cases, 'band_consumers': band_cases, 'invalid_bounds': invalid}


def counts():
    unique = debruijn_pairs()
    assert len(unique) == 65536
    assert len(set(zip(unique, unique[1:] + unique[:1]))) == 65536
    rows = []
    for power in range(4, 17):
        n = 1 << power
        for family, word in [('homogeneous', bytes(n)), ('period2', b'ab' * (n // 2)),
                             ('unique_pairs', unique[:n])]:
            a = Arena()
            root = a.build(word)
            base_nodes = len(a.nodes)
            aligned = a.cat(root, root)
            assert a.length(aligned) == 2 * n
            aligned_new = len(a.nodes) - base_nodes
            before, cv, sv = len(a.nodes), a.cat_visits, a.slice_visits
            # Shift the word right by one byte, dropping its final byte.
            shifted = a.cat(word[-1] + 1, a.slice(root, 0, n - 1))
            shifted_new = len(a.nodes) - before
            assert a.expand(shifted) == word[-1:] + word[:-1]
            cat_calls, slice_calls = a.cat_visits - cv, a.slice_visits - sv
            shift_cache_records = len(a.cat_cache) + len(a.slice_cache)
            retained_shift = sum(a.length(i) > 1 for i in a.reachable(shifted))
            reachable_new = sum(i >= before for i in a.reachable(shifted))
            # Repair: semantic comparison on raw parenthesizations without normalization.
            raw = a.raw(word[-1] + 1, a.slice(root, 0, n - 1))
            before_eq, ev, ec = len(a.nodes), a.eq_visits, len(a.eq_cache)
            assert a.equal(raw, shifted)
            assert len(a.nodes) == before_eq
            rows.append({'family': family, 'n': n, 'base_internal_nodes': base_nodes - 257,
                         'aligned_new_nodes': aligned_new, 'shift_new_nodes': shifted_new,
                          'cat_calls': cat_calls, 'slice_calls': slice_calls,
                         'shift_cache_records_total': shift_cache_records,
                         'shift_reachable_internal_nodes': retained_shift,
                         'shift_reachable_new_nodes': reachable_new,
                         'arena_internal_nodes_after_equality': len(a.nodes) - 257,
                         'demand_equal_calls': a.eq_visits - ev,
                         'demand_cache_records': len(a.eq_cache) - ec})
            if family == 'unique_pairs':
                # All n/2 shifted 2-byte pairs are absent from the even-aligned base.
                # The wrap pair can coincide; the remaining n/2-1 cannot.
                assert shifted_new >= n // 2 - 1
    return rows


def huge():
    a = Arena()
    root = a.build(b'ab')
    for _ in range(39):
        root = a.cat(root, root)
    n = a.length(root)
    assert n == 1 << 40
    before = len(a.nodes)
    shifted = a.cat(ord('b') + 1, a.slice(root, 0, n - 1))
    new_nodes = len(a.nodes) - before
    expected = a.build(b'ba')
    for _ in range(39):
        expected = a.cat(expected, expected)
    assert shifted == expected
    raw = a.raw(ord('b') + 1, a.slice(root, 0, n - 1))
    ev, ec, nc = a.eq_visits, len(a.eq_cache), len(a.nodes)
    assert a.equal(raw, expected)
    assert len(a.nodes) == nc
    return {'decoded_length': n, 'shift_new_nodes': new_nodes,
            'total_internal_nodes': len(a.nodes) - 257,
            'demand_equal_calls': a.eq_visits - ev,
            'demand_cache_records': len(a.eq_cache) - ec,
            'output_materialized': False}


def binary_alignment():
    rows = []
    for width in [2, 4, 8, 16]:
        word = debruijn_pairs(2, width)
        n = len(word)
        assert n == 1 << width
        cyclic = word + word[:width - 1]
        assert len({cyclic[i:i + width] for i in range(n)}) == n
        a = Arena()
        root = a.build(word)
        before = len(a.nodes)
        shifted = a.cat(word[-1] + 1, a.slice(root, 0, n - 1))
        assert a.expand(shifted) == word[-1:] + word[:-1]
        new_at_width = sum(i >= before and a.length(i) == width
                           for i in a.reachable(shifted))
        assert new_at_width == n // width
        rows.append({'alphabet_size': 2, 'n': n, 'block_width': width,
                     'new_reachable_nodes_at_width': new_at_width,
                     'shift_new_nodes': len(a.nodes) - before})
    return rows


if __name__ == '__main__':
    result = {'exactness': check(), 'counts': counts(), 'huge_periodic': huge(), 'binary_alignment': binary_alignment()}
    target = Path(__file__).with_name('results.json')
    target.write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps({'exactness': result['exactness'], 'huge_periodic': result['huge_periodic'],
                      'largest_counts': result['counts'][-3:], 'binary_alignment': result['binary_alignment']}, indent=2))
