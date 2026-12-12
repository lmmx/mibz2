"""An order-independent preparation pass for exact transport of runs."""

from array import array


class Bits:
    def __init__(self, size):
        self.size = size
        self.data = bytearray((size + 7) // 8)

    def get(self, pos, width):
        if width == 0:
            return 0
        start, shift = divmod(pos, 8)
        end = (pos + width + 7) // 8
        return (int.from_bytes(self.data[start:end], 'little') >> shift) & ((1 << width) - 1)

    def put(self, pos, width, value):
        if width == 0:
            return
        assert pos + width <= self.size and value.bit_length() <= width
        start, shift = divmod(pos, 8)
        end = (pos + width + 7) // 8
        part = int.from_bytes(self.data[start:end], 'little')
        part &= ~(((1 << width) - 1) << shift)
        self.data[start:end] = (part | (value << shift)).to_bytes(end - start, 'little')


class Directory:
    """Only regularly spaced prefix-one counts are retained between sweeps."""
    def __init__(self, m, factor=1):
        assert m >= 2 and m & (m-1) == 0 and factor >= 1
        self.m = m
        self.b = m.bit_length()-1
        self.stride = []
        self.base = []
        total = 0
        for r in range(self.b):
            j = self.b-r
            size = 1 << j
            spacing = factor * max(1, (j**3 + 31) // 32)
            self.stride.append(spacing)
            self.base.append(total)
            total += (1 << r) * ((size-1)//spacing) * j
        self.table = Bits(total)

    def absorb(self, r, a, group):
        """group is in destination order and carries the actual (uncomplemented) source bit."""
        j = self.b-r
        size = 1 << j
        spacing = self.stride[r]
        pos = self.base[r] + a * ((size-1)//spacing) * j
        count = 0
        for i, bit in enumerate(group, 1):
            count += bit
            if i < size and i % spacing == 0:
                self.table.put(pos, j, count)
                pos += j
        assert i == size and count == size//2

    def sample(self, r, a, pos):
        j = self.b-r
        size = 1 << j
        if pos == 0:
            return 0
        if pos == size:
            return size//2
        spacing = self.stride[r]
        slot = a * ((size-1)//spacing) + pos//spacing-1
        return self.table.get(self.base[r] + j*slot, j)

    def floor(self, r, pos):
        size = self.m >> r
        return size if pos == size else pos-pos%self.stride[r]

    def bounds(self, r, a, cut):
        lo = hi = cut
        for depth in range(r):
            size = self.m >> depth
            spacing = self.stride[depth]
            residue = a % (1 << depth)
            left = self.floor(depth, lo)
            right = min(size, ((hi+spacing-1)//spacing)*spacing)
            ones_l = self.sample(depth, residue, left)
            ones_r = self.sample(depth, residue, right)
            if a >> depth & 1:
                lo, hi = ones_l, ones_r
            else:
                lo, hi = left-ones_l, right-ones_r
        return lo, hi


class Query:
    def __init__(self, directory, vector):
        self.dir = directory
        assert len(vector) == directory.m
        self.last = vector[-1]
        self.cuts = [(i, vector[i-1]^vector[i]) for i in range(1,len(vector))
                     if vector[i-1] != vector[i]]

        # Widths have public, level-specific field sizes. Sampled addresses avoid
        # spending a full word per node. No retained permutation tables are used.
        self.width_base = []
        total = 0
        for r in range(directory.b):
            self.width_base.append(total)
            total += (1 << r) * (directory.b-r+1)
        self.widths = Bits(total)
        self.checkpoints = array('Q')
        used = 0
        for r in range(directory.b):
            for a in range(1 << r):
                node = (1 << r)-1+a
                if node % directory.b == 0:
                    self.checkpoints.append(used)
                width = sum(end-start for start,end in self.windows(r,a))
                j = directory.b-r
                self.widths.put(self.width_base[r]+a*(j+1),j+1,width)
                used += width
        self.masks = Bits(used)

    def windows(self, r, a):
        size = self.dir.m >> r
        if len(self.cuts) >= size:
            return [(0,size)]
        intervals = []
        for cut,_ in self.cuts:
            lo,hi = self.dir.bounds(r,a,cut)
            left = self.dir.floor(r,lo)
            if left == hi:
                continue
            if intervals and left <= intervals[-1][1]:
                intervals[-1] = (intervals[-1][0], hi)
            else:
                intervals.append((left,hi))
        return intervals

    def offset(self, r, a):
        node = (1 << r)-1+a
        block, local = divmod(node,self.dir.b)
        pos = self.checkpoints[block]
        for i in range(node-local,node):
            level = (i+1).bit_length()-1
            digit = i+1-(1 << level)
            width = self.dir.b-level+1
            pos += self.widths.get(self.width_base[level]+digit*width,width)
        return pos

    def absorb(self, r, a, group):
        intervals = self.windows(r,a)
        pos = self.offset(r,a)
        # Group input remains forward-only, including omitted portions.
        cursor = 0
        for lo, hi in intervals:
            for _ in range(cursor,lo):
                next(group)
            for _ in range(lo,hi):
                self.masks.put(pos,1,next(group))
                pos += 1
            cursor = hi
        for _ in group:
            pass

    def ones(self, r, a, count):
        start = self.dir.floor(r,count)
        sampled = self.dir.sample(r,a,start)
        if start == count:
            return sampled
        pos = self.offset(r,a)
        for lo,hi in self.windows(r,a):
            if lo <= start and count <= hi:
                return sampled + self.masks.get(pos+start-lo,count-start).bit_count()
            pos += hi-lo
        raise AssertionError('exact rank fell outside its saved window')

    def values(self):
        out = array('I',[self.last]) * self.dir.m
        for cut, delta in self.cuts:
            stack = [(0,0,cut)]
            while stack:
                r,a,c = stack.pop()
                if not c:
                    continue
                if c == self.dir.m >> r:
                    for i in range(a,self.dir.m,1 << r):
                        out[i] ^= delta
                    continue
                ones = self.ones(r,a,c)
                stack.extend(((r+1,a,c-ones),(r+1,a+(1<<r),ones)))
        return out
