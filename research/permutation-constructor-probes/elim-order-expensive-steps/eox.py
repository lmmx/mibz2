"""Shared loader and reference simulator for the elim-order-expensive-steps probe.

The dump (dump.patch) holds, per Open block, the Narrow arena just before elimination:
header [stride, nodes, n, m, spirals] then 4*nodes u32 words; node id i: word 4i+side is
(prev | next<<16) of side 0 (top, domain order) / 1 (bot, image order), 4i+2 width, 4i+3 word
((len<<19)|pos; strips carry the flat atom (1<<19)|byte, gaps 0). Node 0 is the sentinel.
"""
import struct, sys
import numpy as np

def load(path):
    data = open(path, 'rb').read()
    off = 0
    blocks = []
    while off < len(data):
        stride, nodes, n, m, spir = struct.unpack_from('<5I', data, off); off += 20
        a = np.frombuffer(data, dtype='<u4', count=stride * nodes, offset=off).copy(); off += 4 * stride * nodes
        assert stride == 4
        blocks.append(dict(nodes=nodes, n=n, m=m, spirals=spir, a=a))
    return blocks

def lists(b):
    a = b['a']; nodes = b['nodes']
    out = []
    for side in (0, 1):
        seq = []
        x = int(a[4 * 0 + side] >> 16)
        while x != 0:
            seq.append(x); x = int(a[4 * x + side] >> 16)
        out.append(seq)
    w = [int(a[4 * i + 2]) for i in range(nodes)]
    wd = [int(a[4 * i + 3]) for i in range(nodes)]
    # word as tuple of bytes: atom -> (byte,), 0 -> ()
    words = [() if v == 0 else (v & 0xff,) for v in wd]
    for v in wd:
        assert v == 0 or (v >> 19) == 1 and (v & 0x7ffff) < 256, hex(v)
    return out[0], out[1], w, words

class Arena:
    """Doubly linked top/bot lists over node ids (0 = sentinel), widths, words (bytes)."""
    def __init__(self, top, bot, w, words):
        N = len(w)
        self.prev = [[0] * N, [0] * N]; self.next = [[0] * N, [0] * N]
        for side, seq in ((0, top), (1, bot)):
            p = 0
            for x in seq:
                self.next[side][p] = x; self.prev[side][x] = p; p = x
            self.next[side][p] = 0; self.prev[side][0] = p
        self.w = list(w); self.word = [bytes(t) for t in words]
    def seq(self, side):
        s = []; x = self.next[side][0]
        while x: s.append(x); x = self.next[side][x]
        return s
    def unlink(self, x, side):
        p, n = self.prev[side][x], self.next[side][x]
        self.next[side][p] = n; self.prev[side][n] = p
    def insert_after(self, x, after, side):
        n = self.next[side][after]
        self.prev[side][x] = after; self.next[side][x] = n
        self.next[side][after] = x; self.prev[side][n] = x

def right_end(ar, left, trace=None):
    """Production right-end elimination (eliminate::<false> semantics). trace(kind, x, y, wx, wy, cont)."""
    P, Nx = ar.prev, ar.next
    steps = 0
    while left:
        x, y = P[0][0], P[1][0]
        aw, bw = ar.w[x], ar.w[y]
        w = min(aw, bw); assert 0 < w <= left
        left -= w; steps += 1
        if x == y:
            ar.unlink(x, 0); ar.unlink(x, 1)
            if trace: trace('self', x, y, ar.word[x], ar.word[y], None)
            continue
        wx, wy = ar.word[x], ar.word[y]
        word = wx + wy
        if aw < bw:
            ny = Nx[0][y]
            ar.unlink(x, 0); ar.insert_after(x, y, 0); ar.w[y] = bw - aw; ar.word[x] = word
            if trace: trace('bot', x, y, wx, wy, ny == x or ny == 0)
        elif aw > bw:
            nx = Nx[1][x]
            ar.unlink(y, 1); ar.insert_after(y, x, 1); ar.w[x] = aw - bw; ar.word[y] = word
            if trace: trace('top', x, y, wx, wy, nx == y or nx == 0)
        else:
            ny0 = Nx[0][y]
            ar.unlink(x, 0); ar.insert_after(x, y, 0); ar.unlink(y, 0); ar.unlink(y, 1); ar.word[x] = word
            if trace: trace('eq', x, y, wx, wy, ny0 == x or ny0 == 0)
    return steps

def final_bands(ar):
    """Canonical final state: bottom list order with (width, word) and top list order, as
    piece-relative tuples (node ids differ between schedules)."""
    bot = ar.seq(1); top = ar.seq(0)
    pos = {x: i for i, x in enumerate(bot)}
    return [(ar.w[x], ar.word[x]) for x in bot], [pos[x] for x in top]

def blocks_of(t, bo, w, m):
    """Split both lists at the common cut points inside E = [m, m+n). Returns the prefix
    segments (top_R, bot_R) and the list of E-blocks [(top_seg, bot_seg, lo, hi)]."""
    import numpy as np
    tb = np.cumsum([w[x] for x in t]); bb = np.cumsum([w[x] for x in bo])
    cuts = sorted(set(tb.tolist()) & set(bb.tolist()))
    cuts = [c for c in cuts if c >= m]
    assert cuts[0] == m
    def segs(seq, bounds):
        out = []; cur = []; ci = 0; acc = 0
        for x in seq:
            cur.append(x); acc += w[x]
            if ci < len(cuts) and acc == cuts[ci]:
                out.append(cur); cur = []; ci += 1
        assert not cur and ci == len(cuts)
        return out
    ts, bs = segs(t, tb), segs(bo, bb)
    lo = [m] + cuts[:-1]
    E = [(ts[i + 1], bs[i + 1], cuts[i], cuts[i + 1]) for i in range(len(cuts) - 1)]
    return (ts[0], bs[0]), E

def assemble(R, E, order, reflect=None):
    """Top/bot lists with E-blocks placed left to right in `order` (indices into E), each
    reflected (both lists reversed) when reflect[i]."""
    top = list(R[0]); bot = list(R[1])
    for i in order:
        ts, bs = E[i][0], E[i][1]
        if reflect and reflect[i]:
            ts, bs = ts[::-1], bs[::-1]
        top += ts; bot += bs
    return top, bot
