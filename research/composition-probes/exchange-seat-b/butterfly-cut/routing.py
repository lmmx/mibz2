"""Paths in a butterfly whose private switches occur on one side of the physical cut."""

def inverse(p):
    out = [0]*len(p)
    for y,x in enumerate(p):
        out[x] = y
    return out


def active(r, low_output, side):
    # The first dimension in the band is public.
    return r > 0 and (low_output >> (r-1)) & 1 == side


class Block:
    def __init__(self, width, side):
        self.width = width
        self.side = side
        self.n = 1 << width
        self.gates = {}
        for r in range(width):
            for a in range(1 << r):
                if active(r,a,side):
                    for q in range(self.n >> (r+1)):
                        self.gates[r,a,q] = len(self.gates)

    def trace(self, y, x):
        """Return required private coin values, or None for an inadmissible route."""
        needed = {}
        for r in range(self.width):
            key = (r, x % (1 << r), y >> (r+1))
            flip = ((x ^ y) >> r) & 1
            if key in self.gates:
                needed[self.gates[key]] = flip
            elif flip:
                return None
        return needed

    def permutation(self, coins):
        p = []
        for y in range(self.n):
            x = y
            for r in range(self.width):
                key = (r, x % (1 << r), y >> (r+1))
                k = self.gates.get(key)
                if k is not None and (coins >> k) & 1:
                    x ^= 1 << r
            p.append(x)
        return p


def cycle_count(p):
    seen = set()
    count = 0
    for x in range(len(p)):
        if x in seen:
            continue
        count += 1
        while x not in seen:
            seen.add(x)
            x = p[x]
    return count


def make_bands(bits, intervals, rng):
    """Place one independent masked block permutation on each outside-bit fibre."""
    p = list(range(1 << bits))
    for first, stop, side in intervals:
        band = Block(stop-first,side)
        field = (band.n-1) << first
        bank = {}
        for x in range(1 << bits):
            outside = x & ~field
            if outside not in bank:
                bank[outside] = band.permutation(rng.getrandbits(len(band.gates)))
        for i,x in enumerate(p):
            outside = x & ~field
            p[i] = outside | (bank[outside][(x >> first) % band.n] << first)
    return p
