"""Exact proof reference for labelled signed interval permutations.

No row table is used by composition. Words are expanded tuples in this small
reference: their concatenation and storage costs are deliberately not hidden.
"""

from dataclasses import dataclass


@dataclass(frozen=True)
class Band:
    lo: int
    hi: int
    sign: int
    shift: int
    word: tuple[int, ...]

    def image(self):
        if self.sign == 1:
            return self.lo + self.shift, self.hi + self.shift
        return self.shift - self.hi + 1, self.shift - self.lo + 1


def validate(n, bands):
    if type(n) is not int or n <= 0:
        raise ValueError("positive integer domain required")
    cursor = 0
    images = []
    for b in bands:
        if not isinstance(b, Band):
            raise ValueError("band required")
        if any(type(v) is not int for v in (b.lo, b.hi, b.sign, b.shift)):
            raise ValueError("integer coordinates required")
        if b.lo != cursor or b.hi <= b.lo or b.hi > n or b.sign not in (-1, 1):
            raise ValueError("invalid source cover or sign")
        if not isinstance(b.word, tuple) or any(
            type(c) is not int or not 0 <= c < 256 for c in b.word
        ):
            raise ValueError("byte tuple required")
        images.append(b.image())
        cursor = b.hi
    if cursor != n:
        raise ValueError("incomplete source cover")
    cursor = 0
    for lo, hi in sorted(images):
        if lo != cursor or hi <= lo or hi > n:
            raise ValueError("invalid image cover")
        cursor = hi
    if cursor != n:
        raise ValueError("incomplete image cover")


def compose(n, first, second):
    """Return second(first(x)), U(x) || V(first(x)); retain raw cuts."""
    validate(n, first)
    validate(n, second)
    images = sorted((*b.image(), i) for i, b in enumerate(first))
    buckets = [[] for _ in first]
    i = j = 0
    while i < len(images) and j < len(second):
        left, right, owner = images[i]
        a, b = first[owner], second[j]
        lo, hi = max(left, b.lo), min(right, b.hi)
        if lo < hi:
            if a.sign == 1:
                src_lo, src_hi = lo - a.shift, hi - a.shift
            else:
                src_lo, src_hi = a.shift - hi + 1, a.shift - lo + 1
            buckets[owner].append(Band(
                src_lo, src_hi, a.sign * b.sign,
                b.sign * a.shift + b.shift, a.word + b.word,
            ))
        if right <= b.hi:
            i += 1
        if b.hi <= right:
            j += 1
    result = []
    for a, pieces in zip(first, buckets):
        # Image-order intersections run backwards in a reflected source band.
        result.extend(pieces if a.sign == 1 else reversed(pieces))
    validate(n, result)
    return result


def query(bands, x):
    """Small reference linear lookup; no claim of an indexed consumer."""
    for b in bands:
        if b.lo <= x < b.hi:
            return b.sign * x + b.shift, b.word
    raise ValueError("query outside domain")


def from_dense(p, words, signed=True):
    """A deterministic maximal-run partition; not a general optimum solver."""
    n = len(p)
    if sorted(p) != list(range(n)) or len(words) != n:
        raise ValueError("dense permutation and matching words required")
    out = []
    lo = 0
    while lo < n:
        sign = 1
        if (signed and lo + 1 < n and words[lo] == words[lo + 1]
                and p[lo + 1] - p[lo] == -1):
            sign = -1
        hi = lo + 1
        while hi < n and words[hi] == words[lo] and p[hi] - p[hi - 1] == sign:
            hi += 1
        out.append(Band(lo, hi, sign, p[lo] - sign * lo, words[lo]))
        lo = hi
    validate(n, out)
    return out
