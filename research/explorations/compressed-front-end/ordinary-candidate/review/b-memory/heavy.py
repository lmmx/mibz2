"""blocks of the column's route whose walk has a few long segments: rows of the walk's own starts (known from the block's rows) are taken off the long cycles, all but one each.
heavy(n, a, b): the starts with the places a and b in ascending order are the only ones on two long cycles"""
import numpy as np, functools, bz2, zlib
M = (1 << 64) - 1
def starts(n, m):
    x = 0x2545f4914f6cdd1d ^ n; r = []
    for _ in range(m): x ^= x << 13 & M; x ^= x >> 7; x ^= x << 17 & M; r.append(x % n)
    return r
T = []
for i in range(256):
    c = i << 24
    for _ in range(8): c = (c << 1 ^ 0x04c11db7) & 0xffffffff if c >> 31 else c << 1
    T.append(c)
def crc(d):
    c = 0xffffffff
    for b in d: c = (c << 8 & 0xffffffff) ^ T[c >> 24 ^ b]
    return c ^ 0xffffffff
@functools.lru_cache(None)
def crcp(a, b, n): return crc((bytes([a, b]) * (n // 2 + 1))[:n])
class Bits:
    def __init__(s): s.v = []
    def put(s, x, n): s.v.append(format(x, f"0{n}b"))
def block(L, orig, c, level):
    """a stream of one block with this last column"""
    w = Bits(); [w.put(x, 8) for x in b"BZh" + bytes([48 + level])]; w.put(0x314159265359, 48); w.put(c, 32); w.put(0, 1); w.put(orig, 24)
    cut = np.flatnonzero(np.diff(L)) + 1; at = np.concatenate(([0], cut)); ln = np.diff(np.concatenate((at, [len(L)]))); used = sorted(set(L[at].tolist()))
    m = [sum(1 << 15 - j for j in range(16) if 16 * i + j in used) for i in range(16)]
    w.put(sum(1 << 15 - i for i in range(16) if m[i]), 16); [w.put(x, 16) for x in m if x]
    order = used[:]; sy = []
    for x, l in zip(L[at].tolist(), ln.tolist()):
        i = order.index(x); order.insert(0, order.pop(i))
        if i: sy.append(i + 1); l -= 1
        while l > 0: sy.append((l - 1) & 1); l = (l - 1) >> 1
    eob = len(used) + 1; sy.append(eob); a = eob + 1
    sel = (len(sy) + 49) // 50; w.put(2, 3); w.put(sel, 15); [w.put(0, 1) for _ in range(sel)]
    # lengths: eight or nine bits so that the code is full enough for every reader
    bits = max(1, (a - 1).bit_length()); short = (1 << bits) - a; ls = [bits - 1] * short + [bits] * (a - short) if bits > 1 else [1] * a
    for _ in range(2):
        cur = ls[0]; w.put(cur, 5)
        for l in ls:
            while cur < l: w.put(2, 2); cur += 1
            while cur > l: w.put(3, 2); cur -= 1
            w.put(0, 1)
    code, k = [], 0; prev = ls[0]
    for l in ls: k <<= l - prev; prev = l; code.append((k, l)); k += 1
    for x in sy: w.put(*code[x])
    w.put(0x177245385090, 48); w.put(c, 32); v = "".join(w.v); v += "0" * (-len(v) % 8); return int(v, 2).to_bytes(len(v) // 8, "big")
SEG = 512
@functools.lru_cache(None)
def plan(n, l1, l2):
    """the stretches of rows between starts for a cycle of more than l1 rows and one of more than l2, and one for the output's own"""
    r = sorted(set(starts(n, SEG - 1))); g = sorted(((b - a - 1, a + 1, b) for a, b in zip([-1] + r, r + [n]) if b - a > 5), reverse=True)
    v, have = ([], []), [0, 0]; k = 0
    for i, (l, a, b) in enumerate(g):
        if k == 2: return r, sorted(v[0]), sorted(v[1]), a + 1
        v[k].append((a, b)); have[k] += l
        if have[k] > (l1, l2)[k]: k += 1
    raise AssertionError("too few rows")
@functools.lru_cache(None)
def heavy(n, i, j, l1, l2, level=9):
    """a block of n rows; of the walk's starts only the i-th in ascending order is on a cycle of more than l1 rows, only the j-th on one of more than l2"""
    r, one, two, q = plan(n, l1, l2); p = np.arange(n, dtype=np.int64); at = [x for x in r if x < q] + [q] + [x for x in r if x > q]
    # (the output's own first row, q or the one behind it, is a start as well; the others keep their order)
    for v, k in ((one, i), (two, j)):
        assert at[k] != q; rows = np.sort(np.concatenate([np.arange(x, y) for x, y in v] + [[at[k]]])); p[rows] = np.roll(rows, -1)
    p[q], p[q + 1] = q + 1, q
    x = np.empty(n, np.int64); x[p] = np.arange(n); ch = np.concatenate(([0], np.cumsum(np.diff(x) < 0)))
    assert ch[-1] < 256, int(ch[-1]); L = np.empty(n, np.uint8); L[x] = ch
    u, w = int(L[q]), int(L[q + 1])
    for s, t in ((u, w), (w, u)):
        d = block(L, q, crcp(s, t, n), level)
        try: assert len(bz2.decompress(d)) == n; return d
        except OSError: pass
    raise AssertionError("no order fits")
def count(n, l1, l2):
    r, one, two, q = plan(n, l1, l2); return len(r) + 1, len(one) + len(two)
if __name__ == "__main__":
    for n in (820_000, 846_000, 873_000, 899_000): print(n, count(n, 453_500, 227_000), len(heavy(n, 5, 6, 453_500, 227_000)))
