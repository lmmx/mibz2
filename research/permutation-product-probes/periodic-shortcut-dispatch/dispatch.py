"""Exact bounded-shortcut dispatch; no horizon-sized row/cost transcript."""

from dataclasses import dataclass


def natural(value, name):
    if type(value) is not int or value < 0:
        raise ValueError(f"{name} must be a nonnegative integer")
    return value


def multiply(a, b):
    """Min-plus product; None denotes infinity, never a finite sentinel."""
    size = len(a)
    out = [[None] * size for _ in range(size)]
    for i, row in enumerate(a):
        for k, left in enumerate(row):
            if left is None:
                continue
            for j, right in enumerate(b[k]):
                if right is not None:
                    candidate = left + right
                    if out[i][j] is None or candidate < out[i][j]:
                        out[i][j] = candidate
    return out


def apply(matrix, vector):
    return [min(value + vector[j] for j, value in enumerate(row)
                if value is not None) for row in matrix]


def transition(lengths, size):
    out = [[None] * size for _ in range(size)]
    for length in lengths:
        out[0][length - 1] = 1
    for i in range(1, size):
        out[i][i - 1] = 0
    return out


@dataclass(frozen=True)
class Shortcut:
    source: int
    length: int
    destination: int
    word: bytes


class Oracle:
    """One marked cycle, with exact certificate validation paid at construction.

    The default max_length is an allocation guard, not a mathematical limit.
    Cached period matrices are keyed by original cycle phase and bit exponent.
    Full input arrays/words are retained; no claimed compressed representation.
    """

    def __init__(self, permutation, labels, start, shortcuts=(), max_length=32):
        self.p = tuple(permutation)
        self.labels = bytes(labels)
        n = len(self.p)
        if not n or any(type(x) is not int for x in self.p):
            raise ValueError("nonempty integer permutation required")
        if sorted(self.p) != list(range(n)) or len(self.labels) != n:
            raise ValueError("permutation/label domain mismatch")
        natural(start, "start")
        natural(max_length, "max_length")
        if start >= n or max_length < 1:
            raise ValueError("start or max_length out of range")
        self.start = start
        self.shortcuts = tuple(shortcuts)
        self.words = {}
        choices = [{1} for _ in range(n)]
        for record in self.shortcuts:
            if not isinstance(record, Shortcut):
                raise ValueError("Shortcut record required")
            for value, name in ((record.source, "source"),
                                (record.length, "length"),
                                (record.destination, "destination")):
                natural(value, name)
            if record.source >= n or record.destination >= n or not record.length:
                raise ValueError("shortcut coordinates/length out of range")
            if record.length > max_length:
                raise MemoryError("shortcut exceeds explicit matrix dimension cap")
            if type(record.word) is not bytes or len(record.word) != record.length:
                raise ValueError("shortcut word must have one byte per original step")
            row = record.source
            for byte in record.word:
                if byte != self.labels[row]:
                    raise ValueError("incorrect shortcut word")
                row = self.p[row]
            if row != record.destination:
                raise ValueError("incorrect shortcut destination")
            choices[record.source].add(record.length)
            self.words[record.source, record.length] = record.word
        self.rows = [start]
        row = self.p[start]
        while row != start:
            self.rows.append(row)
            row = self.p[row]
        self.choices = [tuple(sorted(choices[row])) for row in self.rows]
        self.size = max(max(lengths) for lengths in self.choices)
        self.powers = {}
        self.matrix_products = 0

    def _product(self, a, b):
        self.matrix_products += 1
        return multiply(a, b)

    def _power(self, phase, bit):
        if phase not in self.powers:
            size = self.size
            matrix = [[0 if i == j else None for j in range(size)]
                      for i in range(size)]
            for offset in range(len(self.rows)):
                choices = self.choices[(phase + offset) % len(self.rows)]
                matrix = self._product(matrix, transition(choices, size))
            self.powers[phase] = [matrix]
        powers = self.powers[phase]
        while len(powers) <= bit:
            powers.append(self._product(powers[-1], powers[-1]))
        return powers[bit]

    def cost(self, horizon, phase=0):
        natural(horizon, "horizon")
        natural(phase, "phase")
        if phase >= len(self.rows):
            raise ValueError("phase out of range")
        periods, remainder = divmod(horizon, len(self.rows))
        vector = [0] * self.size
        # A_phase ... A_(phase+remainder-1) acts right-to-left.
        for offset in range(remainder - 1, -1, -1):
            lengths = self.choices[(phase + offset) % len(self.rows)]
            vector = [1 + min(vector[d - 1] for d in lengths)] + vector[:-1]
        bit = 0
        while periods:
            if periods & 1:
                vector = apply(self._power(phase, bit), vector)
            periods >>= 1
            bit += 1
        return vector[0]

    def query(self, horizon, phase=0):
        """Return minimum visits, chosen full length (zero at H=0), final row."""
        best = self.cost(horizon, phase)
        endpoint = self.rows[(phase + horizon) % len(self.rows)]
        if horizon == 0:
            return best, 0, endpoint
        for length in self.choices[phase]:
            advance = min(length, horizon)
            tail = self.cost(horizon - advance,
                             (phase + advance) % len(self.rows))
            if 1 + tail == best:
                return best, length, endpoint
        raise AssertionError("no optimal first dispatch")

    def consume(self, horizon):
        """Slow exact consumer for validation; emits all requested bytes.

        Re-querying each dispatch is deliberately charged, not an online win.
        Endpoint uses clipped advances. Byte storage here is output, not an index.
        """
        natural(horizon, "horizon")
        output = bytearray()
        phase = 0
        remaining = horizon
        visits = 0
        while remaining:
            _, length, _ = self.query(remaining, phase)
            advance = min(length, remaining)
            row = self.rows[phase]
            if length == 1:
                output.append(self.labels[row])
            else:
                output.extend(self.words[row, length][:advance])
            phase = (phase + advance) % len(self.rows)
            remaining -= advance
            visits += 1
        return bytes(output), self.rows[phase], visits


def certify(permutation, labels, source, length):
    """Fixture/adapter helper; explicitly walks and copies length bytes."""
    row = source
    word = bytearray()
    for _ in range(length):
        word.append(labels[row])
        row = permutation[row]
    return Shortcut(source, length, row, bytes(word))
