"""Direct witnesses for ordinary-only loops and equal selector counts.
Usage: python3 phase_certificate.py wiki.bz2 phase_groups.csv phase_clock.csv
Trusted pinned corpus only. Block markers are used only here as a cross check.
"""

import collections
import csv
import hashlib
import itertools
import math
import pathlib
import sys

u = tuple(range(5))
zero = (0,) * 5


def integer_bits(k, n):
    return format(k, f"0{n}b")


def get_tables(path):
    data = pathlib.Path(path).read_bytes()
    assert (
        hashlib.sha256(data).hexdigest()
        == "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
    )
    raw = integer_bits(int.from_bytes(data, "big"), len(data) * 8)
    marker = integer_bits(0x314159265359, 48)
    tables = {}
    block = 0
    p = 0

    def take(n):
        nonlocal p
        p += n
        return int(raw[p - n : p], 2)

    while (p := raw.find(marker, p)) >= 0:
        at = p
        p += 48 + 32
        assert take(1) == 0
        take(24)
        n = sum(take(16).bit_count() for _ in range(take(16).bit_count())) + 2
        ng, ns = take(3), take(15)
        s = list(range(ng))
        used = set()
        for _ in range(ns):
            q = raw.index("0", p)
            s.insert(0, s.pop(q - p))
            used.add(s[0])
            p = q + 1
        for t in range(ng):
            l = take(5)
            lengths = []
            for _ in range(n):
                while take(1):
                    l += (-1) ** take(1)
                lengths.append(l)
            if t in used:
                tables[(block, t)] = (at, tuple(lengths))
        block += 1
    print("headers", block, "tables", len(tables))
    assert block == 431 and len(tables) == 1606
    return tables


def read_row(path):
    with open(path, newline="") as f:
        for r in csv.DictReader(f):
            yield (int(r["block"]), int(r["table"])), r


def fields(x):
    return tuple(map(int, x.split(":")))


def book(d):
    y = {}
    cur = 0
    k = max(d)
    for i in sorted(range(len(d)), key=d.__getitem__):
        t = 1 << (k - d[i])
        assert cur % t == 0
        y[integer_bits(cur // t, d[i])] = i
        cur += t
    assert cur == 1 << k
    return y


def apply(code, prefix, w):
    # literal greedy decoding by strings
    q = prefix
    count = 0
    for bit in w:
        q += bit
        if q in code:
            assert 2 <= code[q] < len(code) - 1
            q = ""
            count += 1
    return q, count


def effect(code, source, w):
    p, c = zip(*(apply(code, s, w) for s in source))
    return tuple(map(source.index, p)), c


def mul(p, q):
    return tuple(q[j] for j in p)


def follow(l, r):
    p, c = l
    q, d = r
    return mul(p, q), tuple(a + d[j] for a, j in zip(c, p))


def derivative(x, y=zero):
    return math.gcd(*(a - b - (x[0] - y[0]) for a, b in zip(x, y)))


def check_generators(gen):
    g = math.gcd(*(derivative(c) for _, c in gen))
    d = 0
    q = [u]
    lift = {u: zero}
    for p in q:
        for t in gen:
            h, c = follow((p, lift[p]), t)
            if h in lift:
                d = math.gcd(d, derivative(c, lift[h]))
            else:
                lift[h] = c
                q.append(h)
    assert len(lift) == 60
    for p, _ in gen:
        i = 0
        for step in range(5):
            i = p[i]
            assert (i == 0) == (step == 4)
    return g, d


def reverse(w):
    return "".join(4 * s for s in w[::-1])


def spell(w, words):
    return "".join(words[int(s)] for s in w)


def check(tables, groups, clocks):
    initial = {k: r for k, r in read_row(clocks) if r["index"] == "0"}
    d = collections.Counter()
    cases = 0
    chosen = None
    for k, r in read_row(groups):
        if not r["x"]:
            continue
        at, lengths = tables[k]
        assert fields(initial[k]["lengths"]) == lengths
        code = book(lengths)
        source = tuple(bin(z)[3:] for z in fields(r["source"]))
        assert not source[0] and all(
            any(w.startswith(s) and w != s for w in code) for s in source
        )
        words = (r["x"], r["y"])
        gen = tuple(effect(code, source, w) for w in words)
        for (p, c), v in zip(gen, "xy"):
            assert p == fields(r[v + "perm"]) and c == fields(r[v + "counts"])
        d[check_generators(gen)] += 1
        # Adjacent swaps of letters preserve joint costs after the mirror.
        for w in ("01", "10", "010110", "110100"):
            target = sum(sum(gen[int(s)][1]) for s in w)
            assert effect(code, source, spell(w + reverse(w), words)) == (
                u,
                (target,) * 5,
            )
            cases += 5
        if k == (117, 0):
            chosen = (at, code, source, words, gen)
    print("generator tests", sum(d.values()), "mirror paths", cases)
    print("lattices", sorted(d.items()))
    assert sum(d.values()) == 131 and sum(n for (a, b), n in d.items() if a == b) == 78
    return chosen


def compile_words(at, code, src, words, gen):
    print("block 117 table 0 magic", at, "source", src, "words", words, "effects", gen)
    # Retain one representative for each action, vector of counts and #X.
    now = {(u, zero, 0): ""}
    best = []
    for n in range(1, 15):
        new = {}
        for (p, c, t), s in now.items():
            for j, h in enumerate(gen):
                q, f = follow((p, c), h)
                new.setdefault((q, f, t + (j == 0)), s + str(j))
        counts = collections.Counter(t for p, c, t in new if max(c) == min(c))
        best.append(max(counts.values(), default=0))
        now = new
    print("best same multiplicity sizes", best)
    assert max(best[:13]) < 60
    templates = {
        p: spell(s, words) for (p, c, t), s in now.items() if t == 7 and c == (21,) * 5
    }
    assert len(templates) == 60
    for p, v in templates.items():
        assert len(v) == 119 and effect(code, src, v) == (p, (21,) * 5)
        assert templates[tuple(map(p.index, u))]
    print(
        "balanced templates",
        len(templates),
        "bits",
        len(templates[u]),
        "moves per lane",
        21,
    )
    print("identity", templates[u])
    print("advance", templates[(1, 2, 3, 4, 0)])
    for p, q in itertools.product(templates, repeat=2):
        t = mul(p, q)
        assert t in templates
        word = templates[p] + templates[q] + templates[tuple(map(t.index, u))]
        assert effect(code, src, word) == (u, (63,) * 5)
    print("restoring triple paths", len(templates) ** 2 * 5)


if __name__ == "__main__":
    compile_words(*check(get_tables(sys.argv[1]), *sys.argv[2:]))
