"""Two joint forward passes with an Elias-gamma run tape for the middle band."""

from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'strict-crc-three-heights'))
from three_height import MASK, crc_byte


class Runs:
    def __init__(self):
        self.first = None
        self.data = bytearray()
        self.bits = 0
        self.count = 0

    def bit(self, value):
        if self.bits % 8 == 0:
            self.data.append(0)
        self.data[-1] |= value << (self.bits % 8)
        self.bits += 1

    def length(self, value):
        high = value.bit_length()-1
        for _ in range(high):
            self.bit(0)
        for j in reversed(range(high+1)):
            self.bit((value >> j) & 1)
        self.count += 1

    def values(self):
        def bit_at(i):
            return (self.data[i//8] >> (i % 8)) & 1
        pos = 0
        value = self.first
        while pos < self.bits:
            zeros = 0
            while bit_at(pos) == 0:
                zeros += 1
                pos += 1
            pos += 1
            run = 1
            for _ in range(zeros):
                run = 2*run + bit_at(pos)
                pos += 1
            for _ in range(run):
                yield value
            value ^= 1


def drain(it):
    for _ in it:
        pass


def strict_crc_two_pass(open_heads, hist):
    """open_heads() returns fresh forward-only X,Y iterators together, twice."""
    (a, ca), (b, cb), (_, cc) = [(h,k) for h,k in hist if h]
    def through_first_age(xs, ys):
        for _ in range((a-1)*(ca+cb+cc)):
            next(ys)
        for h,k in hist:
            for _ in range(k):
                active = next(xs)
                survived = next(ys) if active else 0
                yield h,active,survived

    xs,ys = open_heads()
    before = width = 0
    for h,_,survived in through_first_age(xs,ys):
        before += survived if h < b else 0
        width += survived if h == b else 0
    for _ in range((b-a-1)*(cb+cc) + before):
        next(ys)

    tape = Runs()
    run_length, last = 0, None
    for _ in range(width):
        bit = next(ys)
        if last != bit:
            if run_length:
                tape.length(run_length)
            else:
                tape.first = bit
            last, run_length = bit, 0
        run_length += 1
    if run_length:
        tape.length(run_length)
    drain(ys)

    xs,ys = open_heads()
    middle = tape.values()
    state = MASK
    for h,active,survived in through_first_age(xs,ys):
        if h == 0:
            flag = active
        elif h == a:
            flag = survived
        elif h == b and survived:
            flag = next(middle)
        else:
            flag = 0
        state = crc_byte(state, flag)
    drain(ys)
    assert next(middle, None) is None
    return state ^ MASK, width, tape.count, tape.bits
