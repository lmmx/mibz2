"""Exact single-cycle orbit ranking through maximal consecutive row chains.

No dense rows or orbit transcript are constructed. Bounds are in the supplied
band count B and the explicitly predicted chain count K, which may equal n.
"""

from bisect import bisect_right
from dataclasses import dataclass


class MultiCycle(ValueError):
    """Valid permutation outside this operation's single-cycle contract."""


class ChainLimit(ValueError):
    """Resource refusal, not a negative mathematical verdict."""


def integer(value):
    return type(value) is int


@dataclass(frozen=True)
class Band:
    lo: int
    hi: int
    delta: int


@dataclass(frozen=True)
class Label:
    lo: int
    hi: int
    word: bytes


def partition(n, records, cls):
    if not integer(n) or n < 1 or not records:
        raise ValueError("positive domain and nonempty partition required")
    end = 0
    for rec in records:
        if (not isinstance(rec, cls) or not integer(rec.lo)
                or not integer(rec.hi) or rec.lo != end
                or rec.hi <= rec.lo or rec.hi > n):
            raise ValueError("invalid partition")
        end = rec.hi
    if end != n:
        raise ValueError("partition does not cover domain")


def validate(n, bands):
    partition(n, bands, Band)
    images = []
    for b in bands:
        if not integer(b.delta):
            raise ValueError("integer displacement required")
        images.append((b.lo + b.delta, b.hi + b.delta))
    end = 0
    for lo, hi in sorted(images):
        if lo != end or hi > n:
            raise ValueError("images do not form a bijection")
        end = hi
    if end != n:
        raise ValueError("images do not cover domain")


def apply(bands, starts, x):
    return x + bands[bisect_right(starts, x) - 1].delta


def chain_count(n, bands):
    """After validation, predict K without enumerating the offending rows."""
    return 1 + sum(max(0, min(b.hi, n - 1) - b.lo)
                   for b in bands if b.delta != 1)


@dataclass(frozen=True)
class OrbitRank:
    n: int
    q: tuple
    inverse: tuple
    q_starts: tuple
    inverse_starts: tuple
    endpoint_queries: int

    def rank(self, x):
        self._coordinate(x)
        return apply(self.q, self.q_starts, x)

    def unrank(self, y):
        self._coordinate(y)
        return apply(self.inverse, self.inverse_starts, y)

    def _coordinate(self, x):
        if not integer(x) or not 0 <= x < self.n:
            raise ValueError("coordinate outside domain")

    def power(self, x, exponent):
        if not integer(exponent):
            raise ValueError("integer exponent required")
        return self.unrank((self.rank(x) + exponent) % self.n)

    def certify(self, candidate):
        """Validate any phase of q using a band overlay, never row expansion."""
        candidate = tuple(candidate)
        validate(self.n, candidate)
        phase = (candidate[0].delta - self.q[0].delta) % self.n
        i = j = 0
        while i < len(self.q) and j < len(candidate):
            a, b = self.q[i], candidate[j]
            if (b.delta - a.delta) % self.n != phase:
                return False
            end = min(a.hi, b.hi)
            if a.hi == end:
                i += 1
            if b.hi == end:
                j += 1
        return True

    def transport(self, labels):
        """Return source words in orbit-rank coordinates, including empties."""
        labels = tuple(labels)
        partition(self.n, labels, Label)
        if any(type(label.word) is not bytes for label in labels):
            raise ValueError("labels must be immutable byte words")
        pieces = []
        i = j = 0
        while i < len(self.q) and j < len(labels):
            b, label = self.q[i], labels[j]
            lo, hi = max(b.lo, label.lo), min(b.hi, label.hi)
            pieces.append(Label(lo + b.delta, hi + b.delta, label.word))
            if b.hi == hi:
                i += 1
            if label.hi == hi:
                j += 1
        pieces.sort(key=lambda rec: rec.lo)
        merged = []
        for rec in pieces:
            if merged and merged[-1].hi == rec.lo and merged[-1].word == rec.word:
                prev = merged.pop()
                merged.append(Label(prev.lo, rec.hi, rec.word))
            else:
                merged.append(rec)
        return RankedLabels(self, tuple(merged),
                            tuple(rec.lo for rec in merged), len(pieces))


@dataclass(frozen=True)
class RankedLabels:
    ranker: OrbitRank
    labels: tuple
    starts: tuple
    raw_pieces: int

    def emit(self, start, steps, max_bytes=1_000_000):
        """Emit by original steps; resource cap includes every output byte."""
        y = self.ranker.rank(start)
        if not integer(steps) or steps < 0:
            raise ValueError("nonnegative original-step budget required")
        if not integer(max_bytes) or max_bytes < 0:
            raise ValueError("nonnegative output allocation cap required")
        remaining, result = steps, bytearray()
        while remaining:
            rec = self.labels[bisect_right(self.starts, y) - 1]
            take = min(remaining, rec.hi - y)
            if len(result) + take * len(rec.word) > max_bytes:
                raise ValueError("output allocation cap exceeded")
            if rec.word:
                result.extend(rec.word * take)
            remaining -= take
            y = (y + take) % self.ranker.n
        return self.ranker.unrank(y), bytes(result)


def build(n, bands, max_chains=1_000_000):
    """Construct the minimum-band q with q(p(n-1))=0 and q(n-1)=n-1."""
    bands = tuple(bands)
    validate(n, bands)
    if not integer(max_chains) or max_chains < 1:
        raise ValueError("positive chain allocation cap required")
    count = chain_count(n, bands)
    if count > max_chains:
        raise ChainLimit(f"requires {count} chains; cap is {max_chains}")
    # Enumerate only the K-1 essential cuts, never delta=+1 band interiors.
    cuts = [0]
    for b in bands:
        if b.delta != 1:
            cuts.extend(range(b.lo + 1, min(b.hi, n - 1) + 1))
    cuts.append(n)
    heads = {lo: i for i, lo in enumerate(cuts[:-1])}
    starts = tuple(b.lo for b in bands)
    successors = []
    for end in cuts[1:]:
        target = apply(bands, starts, end - 1)
        # Bijectivity implies that an endpoint cannot target a chain interior.
        if target not in heads:
            raise AssertionError("validated permutation violated chain lemma")
        successors.append(heads[target])
    current, offset = successors[-1], 0
    q = [None] * count
    for _ in range(count):
        if q[current] is not None:
            raise MultiCycle("endpoint graph has more than one cycle")
        lo, hi = cuts[current], cuts[current + 1]
        q[current] = Band(lo, hi, offset - lo)
        offset += hi - lo
        current = successors[current]
    if current != successors[-1] or offset != n:
        raise AssertionError("endpoint cycle did not close exactly")
    inverse = sorted((Band(b.lo + b.delta, b.hi + b.delta, -b.delta)
                      for b in q), key=lambda b: b.lo)
    return OrbitRank(n, tuple(q), tuple(inverse), tuple(cuts[:-1]),
                     tuple(b.lo for b in inverse), count)
