#!/usr/bin/env python3
"""Exact range views over the existing word arena; deterministic falsifiers."""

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
    word: int
    lo: int
    hi: int
    backwards: bool = False

    @property
    def length(self):
        return self.hi - self.lo


def view(words, word, lo=0, hi=None, backwards=False):
    """Create a constant-size descriptor; never inspect or copy word payload."""
    if type(word) is not int or not 0 <= word < len(words.nodes):
        raise ValueError("invalid word id")
    hi = words.lengths[word] if hi is None else hi
    if type(lo) is not int or type(hi) is not int:
        raise ValueError("integer byte offsets required")
    if not 0 <= lo <= hi <= words.lengths[word]:
        raise ValueError("range outside word")
    if type(backwards) is not bool:
        raise ValueError("Boolean direction required")
    return View(word, lo, hi, backwards)


def subview(words, parent, lo, hi, backwards=False):
    """Slice coordinates in the parent's visible output, then maybe reverse."""
    view(words, parent.word, parent.lo, parent.hi, parent.backwards)
    if type(lo) is not int or type(hi) is not int or not 0 <= lo <= hi <= parent.length:
        raise ValueError("range outside view")
    if type(backwards) is not bool:
        raise ValueError("Boolean direction required")
    if parent.backwards:
        lo, hi = parent.hi - hi, parent.hi - lo
    else:
        lo, hi = parent.lo + lo, parent.lo + hi
    return view(words, parent.word, lo, hi, parent.backwards ^ backwards)


def byte_range(words, selected, stats=None):
    """Stream the view, visiting only intersecting node occurrences.

    The arena is trusted and immutable. Its binary concat nodes have positive
    child lengths. Validation of a serialized arena is a separate paid step.
    """
    view(words, selected.word, selected.lo, selected.hi, selected.backwards)
    stack = [] if selected.length == 0 else [(selected.word, selected.lo, selected.hi)]
    if stats is None:
        stats = {}
    stats.update(visits=0, max_stack=len(stack))
    while stack:
        word, lo, hi = stack.pop()
        stats["visits"] += 1
        node = words.nodes[word]
        if isinstance(node, bytes):
            indices = range(hi - 1, lo - 1, -1) if selected.backwards else range(lo, hi)
            for i in indices:
                yield node[i]
            continue
        left, right = node
        cut = words.lengths[left]
        pieces = []
        if lo < cut:
            pieces.append((left, lo, min(hi, cut)))
        if hi > cut:
            pieces.append((right, max(0, lo - cut), hi - cut))
        stack.extend(pieces if selected.backwards else reversed(pieces))
        stats["max_stack"] = max(stats["max_stack"], len(stack))


def depths(words):
    result = []
    for node in words.nodes:
        result.append(0 if isinstance(node, bytes) else 1 + max(result[i] for i in node))
    return result


def verify(words, selected, expected, height):
    before = len(words.nodes), len(words.lengths), len(words.ids)
    stats = {}
    assert bytes(byte_range(words, selected, stats)) == expected
    assert before == (len(words.nodes), len(words.lengths), len(words.ids))
    assert stats["max_stack"] <= height + 1
    assert stats["visits"] <= 4 * height + 2 * len(expected) + 1
    if not expected:
        assert stats == {"visits": 0, "max_stack": 0}
    return stats


def finite_paths():
    paths = ranges = 0
    for n in range(1, 5):
        for p in itertools.permutations(range(n)):
            for labels in itertools.product((b"", b"a", b"bc"), repeat=n):
                words = base.Words()
                step = base.from_rows(p, labels, words)
                powered = [base.Band(0, n, 0, 0)]
                for k in range(5):
                    dense_p, dense_w = base.rows(powered, words)
                    height = depths(words)
                    for start in range(n):
                        x, chunks = start, []
                        for _ in range(k):
                            chunks.append(labels[x])
                            x = p[x]
                        expected = b"".join(chunks)
                        assert (dense_p[start], dense_w[start]) == (x, expected)
                        band = next(b for b in powered if b.lo <= start < b.hi)
                        for lo in range(len(expected) + 1):
                            for hi in range(lo, len(expected) + 1):
                                for backwards in (False, True):
                                    fragment = expected[lo:hi]
                                    if backwards:
                                        fragment = fragment[::-1]
                                    verify(words, view(words, band.word, lo, hi, backwards),
                                           fragment, height[band.word])
                                    ranges += 1
                        paths += 1
                    if k < 4:
                        powered = base.compose(powered, step, n, words)
    return {"paths": paths, "range_queries": ranges}


def random_dags():
    rng = random.Random(20261202)
    queries = nested = 0
    for _ in range(500):
        words = base.Words()
        ids = [words.intern(x) for x in (b"", b"a", b"bc", b"0123456789")]
        for _ in range(40):
            a, b = rng.choice(ids), rng.choice(ids)
            if words.lengths[a] + words.lengths[b] <= 2048:
                ids.append(words.concat(a, b))
        height = depths(words)
        for _ in range(20):
            word = rng.choice(ids)
            dense = words.expand(word)
            lo, hi = sorted((rng.randrange(len(dense) + 1), rng.randrange(len(dense) + 1)))
            reverse = rng.choice((False, True))
            selected = view(words, word, lo, hi, reverse)
            expected = dense[lo:hi][::-1] if reverse else dense[lo:hi]
            verify(words, selected, expected, height[word])
            queries += 1
            a, b = sorted((rng.randrange(len(expected) + 1), rng.randrange(len(expected) + 1)))
            for backward in (False, True):
                want = expected[a:b][::-1] if backward else expected[a:b]
                verify(words, subview(words, selected, a, b, backward), want, height[word])
                nested += 1
    return {"seed": 20261202, "cases": 500, "range_queries": queries,
            "nested_queries": nested}


def deep_cases():
    words = base.Words()
    root = words.intern(b"ab")
    for _ in range(4096):
        root = words.concat(root, root)
    length = words.lengths[root]
    observations = []
    for offset in (0, length // 2 - 3, length - 17):
        for reverse in (False, True):
            expected = bytes(97 + (i % 2) for i in range(offset, offset + 17))
            expected = expected[::-1] if reverse else expected
            stats = verify(words, view(words, root, offset, offset + 17, reverse), expected, 4096)
            observations.append({"offset": "end" if offset == length - 17 else
                                 "middle" if offset else "start", "backwards": reverse, **stats})
    skew = base.Words()
    atom = skew.intern(b"x")
    tail = skew.intern(b"END")
    for _ in range(4096):
        tail = skew.concat(atom, tail)
    for reverse in (False, True):
        selected = view(skew, tail, 4096, 4099, reverse)
        stats = verify(skew, selected, b"DNE" if reverse else b"END", 4096)
        observations.append({"shape": "right-skew", "backwards": reverse, **stats})
    return {"doubling_depth": 4096, "logical_length_bit_length": length.bit_length(),
            "doubling_arena_nodes": len(words.nodes), "requests": observations}


def edge_cases():
    words = base.Words()
    word = words.intern(b"0123456789" * 10000)
    verify(words, view(words, word, 99980, 99997), (b"0123456789" * 2)[:17], 0)
    verify(words, view(words, 0), b"", 0)
    invalid = [(word, -1, 0), (word, 3, 2), (word, 0, 100001),
               (-1, 0, 0), (99, 0, 0), (True, 0, 0), (word, 0.0, 1)]
    for args in invalid:
        try:
            view(words, *args)
        except ValueError:
            pass
        else:
            raise AssertionError(args)
    parent = view(words, word, 10, 20, True)
    for lo, hi in ((-1, 1), (0, 11), (2, 1)):
        try:
            subview(words, parent, lo, hi)
        except ValueError:
            pass
        else:
            raise AssertionError((lo, hi))
    return {"invalid_ranges_rejected": len(invalid) + 3, "large_leaf_bytes": 100000}


if __name__ == "__main__":
    result = {"finite": finite_paths(), "random": random_dags(),
              "deep": deep_cases(), "edges": edge_cases(), "failures": 0}
    print(json.dumps(result, indent=2, sort_keys=True))
