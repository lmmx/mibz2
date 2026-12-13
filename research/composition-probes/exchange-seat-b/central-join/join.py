"""Three physical joint sweeps. The online stages validate the disjoint swaps they apply."""

from array import array
from local import Local, SEAT, groups_of_pairs, original, sorted_pairs
import sys

sys.path.insert(0, str(SEAT / "unmasked-index"))
from coefficients import Coefficients, mul, power
from physical import Tapes


class Centre:
    """A3 is lifted on 4*i+s. One s=0 group yields each actual central split word."""
    def __init__(self, action):
        self.action = action

    def absorb(self, r, a, group):
        if r >= 2 and a % 4 == 0:
            self.action(r-2, a//4, group)
        else:
            for _ in group:
                pass


class IndexSwitch:
    def __init__(self, length, right=False):
        self.bits = bytearray(length)
        self.right = right

    def absorb(self, r, a, group):
        if r:
            for _ in group:
                pass
            return
        for i, bit in enumerate(group):
            if i % 4 == int(self.right):
                self.bits[i//4] = bit ^ self.right


class Online:
    def __init__(self, base, left, right, first_band, last_band):
        self.base = base
        self.arrays = {first_band: left, last_band: right}
        self.touched = {band: bytearray(base.m) for band in self.arrays}
        self.active = 0

    def absorb(self, r, a, group):
        band = 4*r//self.base.b
        if band not in self.arrays:
            for _ in group:
                pass
            return
        chart = self.base.chart(r, a)
        values = self.arrays[band]
        touched = self.touched[band]
        for q, pair in enumerate(groups_of_pairs(group)):
            if pair == (1, 0):
                x = original(chart, 2*q)
                y = x ^ chart[1][0]
                if touched[x] or touched[y]:
                    raise ValueError("two active swaps share a reference wire in one band")
                touched[x] = touched[y] = 1
                values[x], values[y] = values[y], values[x]
                self.active += 1


def scalar(family, open_heads):
    physical = Tapes(family, open_heads)
    b = (family.m//4).bit_length()-1
    base = Local(b)
    first, last = IndexSwitch(base.m), IndexSwitch(base.m, right=True)
    head = physical.pass_heads()
    physical.sweep(head, "A", {("b",2): Centre(lambda r,a,g: base.learn(r,a,sorted_pairs(g)))})
    physical.sweep(head, "B", {("b",1): first, ("b",3): last})
    physical.finish(head)

    model = Coefficients(b+2,2)
    _, beta = model.terminal_change()
    weight = mul(beta, model.weight(0) ^ model.weight(1))
    ratio = power(256, (-4*model.stride) % ((1 << 32)-1))
    left = array("I")
    for selected in first.bits:
        left.append(weight if selected else 0)
        weight = mul(weight,ratio)
    right = bytearray(base.m)
    for leaf, x in base.leaves():
        right[x] = last.bits[leaf]

    active = []
    for bands in ((0,3),(1,2)):
        stage = Online(base, left, right, *bands)
        head = physical.pass_heads()
        physical.sweep(head, "A", {("b",2): Centre(stage.absorb)})
        physical.sweep(head, "B", {})
        physical.finish(head)
        active.append(stage.active)
    result = 0
    for value, selected in zip(left, right, strict=True):
        if selected:
            result ^= value
    return result, physical.passes, base.table.size, tuple(active)
