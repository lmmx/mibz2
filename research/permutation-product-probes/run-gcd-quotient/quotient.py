"""Exact reference for uniform run-divisor quotients; not a timed decoder."""

from dataclasses import dataclass
from math import gcd

MAX_ROWS = (1 << 32) - 1


def integer(value, lower, upper):
    return type(value) is int and lower <= value <= upper


@dataclass(frozen=True)
class Quotient:
    n: int
    divisor: int
    last: bytes
    lf: tuple[int, ...]
    fl: tuple[int, ...]

    def _row(self, row):
        if not integer(row, 0, self.n - 1):
            raise ValueError("row outside original coordinates")
        return divmod(row, self.divisor)

    def forward(self, row):
        reduced, residue = self._row(row)
        return self.divisor * self.fl[reduced] + residue

    def backward(self, row):
        reduced, residue = self._row(row)
        return self.divisor * self.lf[reduced] + residue

    def label(self, row):
        reduced, _ = self._row(row)
        return self.last[self.fl[reduced]]

    def emit(self, mark):
        """Return n forward source-label bytes, repeating the marked cycle."""
        row, _ = self._row(mark)
        start = row
        period = bytearray()
        while True:
            row = self.fl[row]
            period.append(self.last[row])
            if row == start:
                break
        copies, tail = divmod(self.n, len(period))
        return bytes(period) * copies + period[:tail]


def build(runs, divisor=None):
    """Build only n/q rows from canonical (byte, positive length) runs.

    Input validation precedes any row-sized allocation. Python object overhead
    is not a packed storage measurement; this is a reference implementation.
    """
    runs = tuple(runs)
    if not runs:
        raise ValueError("empty last column has no marked row")
    n, common, previous = 0, 0, None
    for symbol, length in runs:
        if not integer(symbol, 0, 255) or not integer(length, 1, MAX_ROWS):
            raise ValueError("invalid byte or run length")
        if symbol == previous:
            raise ValueError("adjacent equal symbols are not canonical runs")
        n += length
        if n > MAX_ROWS:
            raise ValueError("column exceeds u32 coordinate bound")
        common = gcd(common, length)
        previous = symbol
    q = common if divisor is None else divisor
    if not integer(q, 1, MAX_ROWS) or common % q:
        raise ValueError("divisor must divide every run length")
    last = bytes(symbol for symbol, length in runs for _ in range(length // q))
    counts = [0] * 256
    for symbol in last:
        counts[symbol] += 1
    starts = [0] * 256
    total = 0
    for symbol, count in enumerate(counts):
        starts[symbol] = total
        total += count
    lf = [0] * len(last)
    fl = [0] * len(last)
    for row, symbol in enumerate(last):
        destination = starts[symbol]
        starts[symbol] += 1
        lf[row] = destination
        fl[destination] = row
    return Quotient(n, q, last, tuple(lf), tuple(fl))
