#!/usr/bin/env python3
"""A reversal view over the existing labelled-band reference, plus falsifiers."""

import bisect
import importlib.util
import itertools
import json
import random
import sys
from dataclasses import dataclass
from pathlib import Path

SOURCE = Path(__file__).resolve().parent.parent / "labelled-band-composition/check.py"
spec = importlib.util.spec_from_file_location("labelled_composition", SOURCE)
base = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = base
spec.loader.exec_module(base)


@dataclass(frozen=True)
class View:
    bands: tuple
    backwards: bool = False


def reverse_view(view, n, words):
    """O(B log B) validation/sort; B new records, no new word/payload nodes."""
    base.validate(view.bands, n, words)
    bands = tuple(sorted(
        (base.Band(b.lo + b.delta, b.hi + b.delta, -b.delta, b.word)
         for b in view.bands), key=lambda b: b.lo))
    return View(bands, not view.backwards)


def word_bytes(words, word, backwards=False):
    """Lazy bytes in either direction, with O(DAG depth) traversal stack.

    The existing Words API constructs a topologically ordered DAG. The cursor
    requires that invariant, not an arbitrary externally mutable node array.
    Empty subtrees are pruned using the existing length array. No leaf copy is
    made even for a reversed byte string.
    """
    if not 0 <= word < len(words.nodes):
        raise ValueError("invalid word id")
    stack = [word]
    while stack:
        node_id = stack.pop()
        if words.lengths[node_id] == 0:
            continue
        node = words.nodes[node_id]
        if isinstance(node, bytes):
            yield from reversed(node) if backwards else node
        elif backwards:
            stack.extend(node)
        else:
            stack.extend(reversed(node))


class Walker:
    """Named consuming operation: exact forward or reverse k-edge path output.

    Endpoints are indexed once per view. A fixed edge budget makes empty words
    harmless; this is not an unguarded 'emit until N bytes' loop.
    """

    def __init__(self, view, n, words):
        base.validate(view.bands, n, words)
        self.view, self.n, self.words = view, n, words
        self.starts = [b.lo for b in view.bands]

    def path(self, start, steps):
        if not 0 <= start < self.n or steps < 0:
            raise ValueError("invalid start or edge count")
        out, row = bytearray(), start
        for _ in range(steps):
            b = self.view.bands[bisect.bisect_right(self.starts, row) - 1]
            out.extend(word_bytes(self.words, b.word, self.view.backwards))
            row += b.delta
        return row, bytes(out)


def dense_reverse(p, labels):
    inv, backwards = [0] * len(p), [b""] * len(p)
    for x, y in enumerate(p):
        inv[y], backwards[y] = x, labels[x][::-1]
    return inv, backwards


def dense_compose(p, q, left, right):
    return [q[y] for y in p], [left[x] + right[y] for x, y in enumerate(p)]


def inspect_view(view, words):
    p, labels = [], []
    for b in view.bands:
        label = bytes(word_bytes(words, b.word, view.backwards))
        p.extend(range(b.lo + b.delta, b.hi + b.delta))
        labels.extend([label] * (b.hi - b.lo))
    return p, labels


def check_one(p, labels, paths=False):
    words = base.Words()
    view = View(tuple(base.from_rows(p, labels, words)))
    before = (len(words.nodes), tuple(words.lengths))
    backward = reverse_view(view, len(p), words)
    expected = dense_reverse(p, labels)
    assert inspect_view(backward, words) == expected
    assert reverse_view(backward, len(p), words) == view
    assert before == (len(words.nodes), tuple(words.lengths))
    assert len(backward.bands) == len(view.bands)
    assert base.canonical_count(*expected) == base.canonical_count(p, labels)
    assert base.cycle_lengths(expected[0]) == base.cycle_lengths(p)
    if paths:
        forward_walker, reverse_walker = Walker(view, len(p), words), Walker(backward, len(p), words)
        for start in range(len(p)):
            for steps in range(2 * len(p) + 2):
                end, output = forward_walker.path(start, steps)
                assert reverse_walker.path(end, steps) == (start, output[::-1])
    return len(view.bands)


def check_pair(p, q, left, right):
    words = base.Words()
    first, second = base.from_rows(p, left, words), base.from_rows(q, right, words)
    composed = base.compose(first, second, len(p), words)
    reversed_product = reverse_view(View(tuple(composed)), len(p), words)
    qi, qr = dense_reverse(q, right)
    pi, pr = dense_reverse(p, left)
    expected = dense_compose(qi, pi, qr, pr)
    assert inspect_view(reversed_product, words) == expected
    # The comparison constructs ordinary forward-labelled maps of reversed
    # literal fixtures. These bytes are only the oracle, not the view's storage.
    rq = base.from_rows(qi, qr, words)
    rp = base.from_rows(pi, pr, words)
    assert base.rows(base.compose(rq, rp, len(p), words), words) == expected


def giant_dag():
    words = base.Words()
    word = words.intern(b"abC")
    for _ in range(40):
        word = words.concat(word, word)
    words.expand = lambda _: (_ for _ in ()).throw(AssertionError("forbidden expansion"))
    view = View((base.Band(0, 1, 0, word),))
    nodes_before = len(words.nodes)
    back = reverse_view(view, 1, words)
    prefix = bytes(itertools.islice(word_bytes(words, word), 31))
    suffix_reversed = bytes(itertools.islice(word_bytes(words, back.bands[0].word, True), 31))
    assert prefix == (b"abC" * 11)[:31]
    assert suffix_reversed == (b"Cba" * 11)[:31]
    assert len(words.nodes) == nodes_before
    return {"emitted_length": words.lengths[word], "dag_nodes": nodes_before,
            "literal_payload_bytes": sum(len(x) for x in words.nodes if isinstance(x, bytes)),
            "new_reverse_nodes": 0, "prefix_hex": prefix.hex(),
            "reverse_prefix_hex": suffix_reversed.hex()}


def main():
    counts = {"single_maps": 0, "paired_maps": 0, "seeded": 0, "invalid": 0}
    labels_alphabet = (b"", b"a", b"bc")
    for n in range(1, 6):
        for p in itertools.permutations(range(n)):
            for labels in itertools.product(labels_alphabet, repeat=n):
                check_one(p, labels, paths=n <= 3)
                counts["single_maps"] += 1
    for n in range(1, 4):
        perms = list(itertools.permutations(range(n)))
        labels_list = list(itertools.product((b"a", b"bc"), repeat=n))
        for p, q, left, right in itertools.product(perms, perms, labels_list, labels_list):
            check_pair(p, q, left, right)
            counts["paired_maps"] += 1
    rng = random.Random(20261202)
    for _ in range(1000):
        n = rng.randint(1, 128)
        p, q = list(range(n)), list(range(n))
        rng.shuffle(p)
        rng.shuffle(q)
        left = [bytes(rng.randrange(256) for _ in range(rng.randrange(7))) for _ in p]
        right = [bytes(rng.randrange(256) for _ in range(rng.randrange(7))) for _ in p]
        check_one(p, left)
        check_pair(p, q, left, right)
        words = base.Words()
        ids = [words.intern(x) for x in left]
        while len(ids) > 1:
            i = rng.randrange(len(ids) - 1)
            ids[i:i + 2] = [words.concat(ids[i], ids[i + 1])]
        assert bytes(word_bytes(words, ids[0], True)) == b"".join(left)[::-1]
        counts["seeded"] += 1
    words = base.Words()
    a = words.intern(b"ab")
    fixtures = [([], 0), ([], 1), ([base.Band(0, 2, 0, a)], 1),
                ([base.Band(1, 2, 0, a)], 2), ([base.Band(0, 1, 1, a)], 1),
                ([base.Band(0, 1, 0, 100)], 1), ([base.Band(0, 1, 0, -1)], 1),
                ([base.Band(0, 1, 1, a), base.Band(1, 2, 0, a)], 2)]
    for bands, n in fixtures:
        try:
            reverse_view(View(tuple(bands)), n, words)
        except ValueError:
            counts["invalid"] += 1
        else:
            raise AssertionError("invalid input accepted")
    # Minimal distinctions: transport, byte reversal, and monoid cancellation.
    p, labels = [1, 0], [b"ab", b"c"]
    check_one(p, labels, paths=True)
    inv, reversed_labels = dense_reverse(p, labels)
    cancelled_p, uncancelled_words = dense_compose(p, inv, labels, reversed_labels)
    assert cancelled_p == [0, 1] and uncancelled_words == [b"abba", b"cc"]
    report = {"counts": counts, "failures": 0, "giant_dag": giant_dag(),
              "noncancellation_words_hex": [w.hex() for w in uncancelled_words],
              "seed": 20261202}
    print(json.dumps(report, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
