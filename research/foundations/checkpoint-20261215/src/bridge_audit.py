"""Shadow four encodings. No lookup of S by either deferred method."""

from collections import Counter
from itertools import permutations, product
from array import array
import sys
import json
from gaps import encode


def inputs(filename):
    data = array("I")
    data.frombytes(open(filename, "rb").read())
    i = 0
    while i < len(data):
        ns, n, ret, sz = data[i : i + 4]
        i += 260
        a = []
        b = []
        first = []
        last = []
        w = [0]
        s = []
        t = 0
        for j in range(ns):
            k = i + 3 * j
            u, v, e = data[k : k + 3]
            if u > t:
                a.append(len(w))
                first.append(len(w))
                w.append(u - t)
            a.append(len(w))
            s.append(len(w))
            w.append(e >> 8)
            t = u + (e >> 8)
        if n > t:
            a.append(len(w))
            first.append(len(w))
            w.append(n - t)
        t = 0
        for j in data[i + 3 * ns : i + 4 * ns]:
            v = data[i + 3 * j + 1]
            if v > t:
                b.append(len(w))
                last.append(len(w))
                w.append(v - t)
            b.append(s[j])
            t = v + w[s[j]]
        if t < n:
            b.append(len(w))
            last.append(len(w))
            w.append(n - t)
        assert sum(w) == n + ret
        i += 4 * ns
        yield last + a, first + b, w, n, ret, s


def test(A, B, W, n, ret, ct, small=False):
    k = len(A)
    x, y, h, J, S, T = encode(A, B, k)
    if h:
        J[h] = y
    J[0] = 0
    # Eager reference, long chains, and depth-one bridges in parallel.
    P = T.copy()
    D = T.copy()
    direct = [0] * (k + 1)
    root = [0] * (k + 1)
    chain = [0] * (k + 1)
    H = J.copy()
    if small:
        words = {i: (i,) for i in A}
        spans = [0] + [(i,) for i in range(1, k + 1)]
    prev = "I"
    prev_event = "I"
    last = 0
    steps = ties = turns = created = retarget = hops = peak = delayed = switched = 0
    s = 0
    run = 0
    last_bridge = -1
    touched = set()

    def resolve(i, phase):
        nonlocal hops, peak
        b = P[i]
        d = 0
        while chain[b]:
            d += 1
            b = chain[b]
        r = D[i]
        g = direct[r] or r
        assert g == T[i] == b
        assert root[g] == (r if direct[r] else 0)
        assert bool(d) == bool(direct[r])
        ct[phase + "-depth-" + str(d)] += 1
        peak = max(peak, d)
        hops += d
        return g, d

    def release():
        pos = ret if not small else sum(W[i] for i in A)
        g = y
        nxt = h
        dest = {}
        link = {}
        while g:
            d = D[g]
            v = direct[d] or d
            assert v == T[g]
            dest[g] = pos - W[g]
            pos -= W[g]
            link[g] = nxt
            g, nxt = (x, 0) if v == h else (H[v], v)
        assert pos == 0
        for i in A:
            assert nxt == i
            nxt = link[i]
        assert nxt == 0
        for i in B:
            assert dest[i] == pos
            pos += W[i]

    if small:
        release()
    while n:
        l, r = W[x], W[y]
        z = min(l, r)
        assert 0 < z <= n
        n -= z
        steps += 1
        take = l < r
        event = "A" if take else "B" if l > r else "T" if x != y else "F"
        side = "A" if take else "B"
        c = x if take else y
        ct["edge-" + prev_event + event] += 1
        ct["event-" + event] += 1
        if not h:
            ct["dummy"] += 1
        elif side != prev:
            H[h] = c
            turns += 1
            ct["close"] += 1
            if prev == "I" and side == "B":
                ct["first-free"] += 1
            if prev != "I":
                switched += 1
            if l == r and h == x:
                ct["close-dead"] += 1
        else:
            assert H[h] == c
            ct["repeat"] += 1
        if prev != side:
            if run:
                ct["run-" + prev + str(run)] += 1
            run = 0
        run += 1
        prev = side
        prev_event = event
        if small:
            if x != y:
                spans[c] = spans[x] + spans[y]
                words[c] = words[x] + words[y]
            if take:
                A.pop()
                A.insert(A.index(y) + 1, x)
            elif l > r:
                B.pop()
                B.insert(B.index(x) + 1, y)
            else:
                A.pop()
                B.pop()
                if x != y:
                    B[B.index(x)] = y
                del words[x]
        J[h] = c
        if take:
            assert J[x] == H[x]
            W[y] -= l
            h, x = x, J[x]
        else:
            v, d = resolve(y, event)
            if d:
                ct["extra"] += 1
                delayed += 1
                if v // 4 == D[y] // 4:
                    ct["near-redirect"] += 1
            assert J[v] == H[v]
            if l > r:
                W[x] -= r
                if d:
                    P[y] = D[y] = v
                    root[v] = 0
                h, y = v, J[v]
            else:
                assert J[x] == H[x]
                p, q = J[x], J[v]
                if x != y:
                    P[y] = P[x]
                    D[y] = D[x]
                if x != v:
                    chain[x] = v
                    b = root[x] or x
                    if b == x:
                        created += 1
                    else:
                        retarget += 1
                        if b == last_bridge:
                            ct["same-bridge"] += 1
                    if b // 4 not in {x // 4, y // 4, v // 4}:
                        ct["remote-bridge"] += 1
                    if S[x] // 4 not in {x // 4, y // 4, v // 4}:
                        ct["remote-forward"] += 1
                    direct[b] = v
                    root[v] = b
                    last_bridge = b
                else:
                    ct["degenerate"] += 1
                ties += 1
                # Literal eager pairing update, after the other structures.
                u = S[x]
                S[v] = u
                T[u] = v
                if x != y:
                    a = T[x]
                    S[a] = y
                    T[y] = a
                h, x, y = (v if x != v else 0), p, q
        if small:
            a, b, g, js, ss, ts = encode(A, B, k)
            assert (x, y, h) == (a, b, g)
            for i in A:
                assert (H[i] == js[i] == J[i] or h == i) and spans[i] == words[i]
                assert T[i] == ts[i] and S[i] == ss[i]
                assert (direct[D[i]] or D[i]) == T[i]
            release()
    ct["run-" + prev + str(run)] += 1
    v = y
    m = 0
    while v:
        u, d = resolve(v, "R")
        m += W[v]
        v = x if u == h else J[u]
    assert m == ret
    assert hops == created + retarget
    ct["depth-peak"] = max(ct["depth-peak"], peak)
    for key, val in zip(
        (
            "steps",
            "ties",
            "switches",
            "creates",
            "retargets",
            "long-loads",
            "bridges-during",
        ),
        (steps, ties, switched, created, retarget, hops, delayed),
    ):
        ct[key] += val
    return steps, ties, turns, created, retarget, hops, peak, delayed


if __name__ == "__main__":
    ct = Counter()
    if len(sys.argv) == 1:
        for n in range(1, 7):
            for b in permutations(range(1, n + 1)):
                for w in product(range(1, 4 if n <= 5 else 3), repeat=n):
                    test(
                        list(range(1, n + 1)),
                        list(b),
                        [0] + list(w),
                        sum(w),
                        0,
                        ct,
                        True,
                    )
        assert ct["steps"] == 610339 and ct["close"] == 209776
    else:
        for i, (a, b, w, n, r, _) in enumerate(inputs(sys.argv[1])):
            print(i, *test(a, b, w, n, r, ct))
        assert i == 232 and ct["steps"] == 2668970
    print(json.dumps(dict(sorted(ct.items()))))
