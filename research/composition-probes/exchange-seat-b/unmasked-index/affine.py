"""Learn an affine index map from one physical pass, in any group order."""

from coefficients import mul, terms


def parity(x):
    return x.bit_count() & 1


class Affine:
    def __init__(self, offset, columns):
        self.offset = offset
        self.columns = tuple(columns)

    @classmethod
    def identity(cls, bits):
        return cls(0, [1 << j for j in range(bits)])

    def linear(self, x):
        value = 0
        for j in terms(x):
            value ^= self.columns[j]
        return value

    def __call__(self, x):
        return self.linear(x) ^ self.offset

    def after(self, first):
        return Affine(self(first.offset), [self.linear(c) for c in first.columns])


def free_bits(rows, width):
    """A coordinate is free when its column is spanned by lower columns."""
    pivots = {}
    free = []
    for j in range(width):
        column = sum(((row >> j) & 1) << k for k, row in enumerate(rows))
        while column:
            highest = column.bit_length() - 1
            if highest not in pivots:
                pivots[highest] = column
                break
            column ^= pivots[highest]
        else:
            free.append(j)
    return free


class AffineSamples:
    def __init__(self, bits):
        self.bits = bits
        self.samples = [0] * bits

    def absorb(self, r, residue, group):
        """The payload has b+1 bits per row, independent of the physical group order."""
        free_count = self.bits - r
        if residue == 0:
            for ordinal, bit in enumerate(group):
                if ordinal == 0 or ordinal & (ordinal - 1) == 0:
                    self.samples[r] |= bit << ordinal.bit_length()
            return
        if residue & (residue - 1) == 0:
            slot = free_count + residue.bit_length()
            self.samples[r] |= next(group) << slot
        for _ in group:
            pass

    def decode(self):
        rows = []
        offsets = 0
        for r, saved in enumerate(self.samples):
            free = free_bits(rows, self.bits)
            assert len(free) == self.bits - r
            first = saved & 1
            changes = (saved >> 1) ^ (((1 << self.bits) - 1) if first else 0)
            quotient = changes >> len(free)
            row = sum(((changes >> k) & 1) << j for k, j in enumerate(free))
            for k in terms(quotient):
                row ^= rows[k]
            bias = first ^ parity(quotient & offsets)
            rows.append(row)
            offsets |= bias << r
        columns = [
            sum(((row >> j) & 1) << k for k, row in enumerate(rows))
            for j in range(self.bits)
        ]
        return Affine(offsets, columns)


def zero_checksum(model, maps):
    """Fold the affine index functions without enumerating the input indices."""
    action = Affine.identity(model.bits)
    value = model.constant
    for depth in range(model.length + 1):
        value ^= mul(model.total_weight, model.linear(depth, action.offset))
        for weight, column in zip(model.bit_weights, action.columns, strict=True):
            value ^= mul(weight, model.linear(depth, column))
        if depth < model.length:
            action = maps[depth].after(action)
    return value
