"""Public zero-mask CRC coefficients without enumerating the 2**b index names."""

from functools import reduce
from operator import xor
from pathlib import Path
import sys

SEAT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SEAT / "ordinary-crc-rounds"))
from family import MASK, crc, mul, pairs, power, unary


def terms(mask):
    """Indices of set bits."""
    while mask:
        bit = mask & -mask
        yield bit.bit_length() - 1
        mask ^= bit


class Coefficients:
    def __init__(self, bits, family_budget):
        self.bits = bits
        self.m = 1 << bits
        self.length = length = 4 * family_budget - 3
        self.steps = (
            ["v"] + ["f"] * length + ["u", "u"]
            + ["b"] * length + ["v", "advance"]
        )
        tag_bits = (len(self.steps) - 1).bit_length()
        self.tag_bits = tag_bits
        self.low = (
            [2] + [1 + (j % 2) for j in range(length)] + [2, 2]
            + [1 + (j % 2) for j in reversed(range(length))] + [2, 1]
        )
        widths = [2 * low + 3 for low in self.low]
        fixed = 19 + 10 * tag_bits
        lengths = [fixed + width * (bits + 2) for width in widths]
        self.padded = sum(lengths) % 65537 == 0
        lengths[0] += self.padded
        self.stride = sum(lengths)
        self.n = 3 * self.m * self.stride

        # w_i has one factor Z**(D*2**j) exactly when bit j of i is zero.
        factor = power(256, self.stride)
        factors = []
        for _ in range(bits):
            factors.append(1 ^ factor)
            factor = mul(factor, factor)
        pref = [1]
        for f in factors:
            pref.append(mul(pref[-1], f))
        self.total_weight = pref[-1]
        self.bit_weights = [0] * bits
        suffix_product = 1
        for j in reversed(range(bits)):
            self.bit_weights[j] = mul(pref[j], suffix_product)
            suffix_product = mul(suffix_product, factors[j])

        self.ab = [[0, 0] for _ in range(length + 1)]
        cycle = power(256, self.m * self.stride)
        lane_sum = 1 ^ cycle ^ mul(cycle, cycle)
        remaining = self.stride
        public_names = 0
        level = 0
        for h, operation in enumerate(self.steps):
            remaining -= lengths[h]
            low = self.low[h]
            pair_change = crc(unary([low, low + 1]), raw=True) ^ crc(
                unary([low + 1, low]), raw=True
            )
            after_pair = 2 * widths[h] + 5 * tag_bits + 3
            shift = power(256, remaining + after_pair)
            self.ab[level][low - 1] ^= mul(lane_sum, mul(shift, pair_change))
            # Constants use the three actual starting lanes at zero masks.
            for lane in range(1, 4):
                name = self.name(h, 0, lane)
                assert len(name) == lengths[h]
                shifted = power(256, remaining + (3 - lane) * self.m * self.stride)
                public_names ^= mul(shifted, crc(name, raw=True))
            level += int(operation == "f") - int(operation == "b")
        assert remaining == level == 0

        self.constant = (
            MASK ^ mul(MASK, power(256, self.n)) ^ mul(self.total_weight, public_names)
        )
        five, seven = power(256, 5), power(256, 7)
        self.delta = []
        for alice, bob in self.ab:
            row = []
            for _ in range(bits):
                row.append(alice ^ bob)
                alice = mul(alice, five)
                bob = mul(bob, seven)
            self.delta.append(row)

    def name(self, h, index, lane):
        low = self.low[h]
        tag = pairs(h, self.tag_bits, 1)
        text = (
            bytes([1] * 5 + [2]) + tag + bytes([2 + int(self.padded and h == 0)])
            + pairs(index, self.bits, low) + pairs(lane - 1, 2, low) + tag + bytes([2])
        )
        return unary(text)

    def linear(self, depth, x):
        return reduce(xor, (self.delta[depth][j] for j in terms(x)), 0)

    def weight(self, i):
        return power(256, (self.m - 1 - i) * self.stride)

    def terminal_change(self):
        """Choose the final relabeling for the virtual lane-1 versus lane-2 difference."""
        assert self.bits >= 2
        for direction in (1, 2, 3):
            change = self.linear(self.length - 1, 3) ^ self.linear(self.length, direction)
            if change:
                return direction, change
        raise AssertionError("terminal scalar was constant in all three directions")
