"""Small exact RLBWT reference. The list search here is deliberately quadratic."""
from collections import Counter
from itertools import groupby, product
from typing import NamedTuple


class Path(NamedTuple):
    s: int
    t: int
    w: int
    code: int
    length: int
    mark: tuple | None = None  # (lane, offset)

    def part(self, a, b):
        m = self.mark
        if m:
            j, i = m
            m = (j-a, i) if a <= j < b else None
        return Path(self.s+a, self.t+a, b-a, self.code, self.length, m)


def runs(data):
    return [(c, sum(1 for _ in g)) for c, g in groupby(data)]


def fold(R, p, share=False, trace=False):
    """Construct grammar from maximal (byte, width) runs only. Return expansion separately."""
    n = sum(w for _, w in R)
    if not 0 <= p < n:
        raise ValueError("origPtr")
    end = [0]*257
    for c, w in R:
        assert 0 <= c < 256 and w > 0
        end[c+1] += w
    for i in range(256):
        end[i+1] += end[i]
    nodes, intern, cost = [], {}, Counter()

    def node(*key):
        if share and key in intern:
            return intern[key]
        k = len(nodes)
        nodes.append(key)
        if share:
            intern[key] = k
        return k

    level, s = [], 0
    for c, w in R:
        mark = (p-s, 0) if s <= p < s+w else None
        level.append([Path(s, end[c], w, node(c), 1, mark)])
        end[c] += w
        s += w
    answer = []

    def close(a):
        while True:
            cost['peak'] = max(cost['peak'], len(a))
            for x in a:
                for y in a:
                    cost['checks'] += 1
                    lo, hi = max(x.t, y.s), min(x.t+x.w, y.s+y.w)
                    if lo < hi:
                        break
                else:
                    continue
                break
            else:
                cost['messages'] += len(a)
                return a
            a.remove(x)
            if trace:
                print('join', x, y)
            if x is y:
                d = abs(x.t-x.s)
                if not d:
                    cost['closed'] += 1
                    if x.mark:
                        answer.append((x.code, x.mark[1]))
                    continue
                # Reflect negative strides. Entry lanes j mod d take q or q+1 copies.
                cost['power'] += 1
                q, r = divmod(x.w, d)
                for l, h, k in [(0, r, q+1), (r, d, q)]:
                    if l == h:
                        continue
                    pos = l if x.s < x.t else x.w-h
                    mark = None
                    if x.mark:
                        z, off = x.mark
                        step, j = divmod(z if x.s < x.t else x.w-1-z, d)
                        if l <= j < h:
                            mark = (j-l if x.s < x.t else h-1-j, off+step*x.length)
                    a.append(Path(x.s+pos, x.s+pos+k*(x.t-x.s), h-l,
                                  node(x.code, None, k), x.length*k, mark))
                continue
            a.remove(y)
            cost['join'] += 1
            for v, base in [(x, x.t), (y, y.s)]:
                for b, e in [(0, lo-base), (hi-base, v.w)]:
                    if b < e:
                        a.append(v.part(b, e))
                        cost['split'] += 1
            u, v = x.part(lo-x.t, hi-x.t), y.part(lo-y.s, hi-y.s)
            mark = u.mark
            if v.mark:
                assert not mark
                mark = (v.mark[0], u.length+v.mark[1])
            a.append(Path(u.s, v.t, hi-lo, node(u.code, v.code, 1),
                          u.length+v.length, mark))

    level = [close(a) for a in level]
    while len(level) > 1:
        level = [close(sum(level[i:i+2], [])) for i in range(0, len(level), 2)]
    assert level == [[]] and len(answer) == 1
    cost['nodes'] = len(nodes)
    cost['runs'] = len(R)
    return nodes, answer[0], n, cost


def expand(nodes, root, n, cost):
    k, off = root
    buf, stack = bytearray(), [k]
    while stack:
        op = nodes[stack.pop()]
        cost['dispatch'] += 1
        if len(op) == 1:
            buf.append(op[0])
        elif op[1] is None:
            stack.extend([op[0]]*op[2])
        else:
            stack.extend([op[1], op[0]])
    cycle = buf[off:] + buf[:off]
    return bytes((cycle*((n+len(cycle)-1)//len(cycle)))[:n][::-1])


def plain(L, p):
    if not 0 <= p < len(L):
        raise ValueError('origPtr')
    out = bytearray()
    lf = [0]*len(L)
    for i, j in enumerate(sorted(range(len(L)), key=L.__getitem__)):
        lf[j] = i
    for _ in L:
        out.append(L[p])
        p = lf[p]
    return bytes(out[::-1])


def settle(data, crc=None):
    out = bytearray()
    i = 0
    while i < len(data):
        if data[i:i+4] == data[i:i+1]*4:
            if i+4 == len(data):
                raise ValueError('RunUnfinished')
            out.extend(data[i:i+1]*(4+data[i+4]))
            i += 5
        else:
            out.append(data[i])
            i += 1
    v = 0xffffffff
    for b in out:
        v ^= b << 24
        for _ in range(8):
            v = ((v << 1) ^ (0x04c11db7 if v >> 31 else 0)) & 0xffffffff
    if crc is not None and crc != v ^ 0xffffffff:
        raise ValueError('BlockCrc')
    return bytes(out), v ^ 0xffffffff


if __name__ == '__main__':
    for L, p in [(b'nnbaaa', 3), (b'bbbbaaaa', 2), (b'baaaaaaa', 4), (b'abca', 2)]:
        for share in (False, True):
            g = fold(runs(L), p, share)
            print(L, p, share, expand(*g), g)
    tests = 0
    for alphabet, bound in [(2, 9), (3, 7)]:
        for size in range(1, bound+1):
            for tup in product(range(alphabet), repeat=size):
                L = bytes(tup)
                for p in range(size):
                    ref = plain(L, p)
                    for share in (False, True):
                        assert expand(*fold(runs(L), p, share)) == ref
                        tests += 1
    assert settle(b'123456789', 0xfc891918)[0] == b'123456789'
    for b in range(256):
        assert settle(b'aaaa'+bytes([b]))[0] == b'a'*(4+b)
    for func, args, error in [(fold, ([], 0), 'origPtr'), (fold, ([(1, 2)], 2), 'origPtr'),
                              (settle, (b'xxxx',), 'RunUnfinished'),
                              (settle, (b'abc', 0), 'BlockCrc')]:
        try:
            func(*args)
        except ValueError as e:
            assert str(e) == error
        else:
            raise AssertionError(error)
    print('exact', tests)
