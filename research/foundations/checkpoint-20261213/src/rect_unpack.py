"""Expand the two mask alphabets into switches of the full real projection."""

from weave import instances
from weave_spacing import entries
from weave_basis import controls
import json, sys, random


def run(root, out, tests):
    d = json.load(open(root + "rect270.json"))
    ms = controls(root + "rect270.masks")
    k = d["id"]
    p, q = next((p, q) for j, p, q in entries(root + "weave_span.tsv") if j == k)
    a = next(a for a in instances(0, root) if a.k == k)
    l, r = d["left"], d["right"]
    lo, hi = d["L"], d["R"]
    assert a.pos[a.order[l]] == lo and a.pos[a.order[r]] == hi
    A, B = d["inside"], d["outside"]
    assert len(set(A)) == len(set(B)) == 96 and not set(A) & set(B)
    assert min(p[i] for i in A) - max(q[i] for i in B) == d["bits_gap"] > 131072
    for i in A + B:
        assert all(
            (lo < a.pos[x] < hi) == (i in A) and a.pos[x] not in [lo, hi]
            for x in [a.head[i], a.tail[i]]
        )
    nibbles = (a.m + 3) // 4
    count = 0

    def put(h):
        nonlocal count
        count += 1
        print(k, count, format(h, "0%dx" % nibbles)[::-1], file=out)

    print(k, lo, hi, d["inner_crc"], d["crc"], len(ms[0]), len(ms[1]), tests, file=info)
    table = []
    for j, t in enumerate([A, B]):
        z = []
        for h in ms[j]:
            assert 0 < h < (1 << 96)
            g = sum(((h >> i) & 1) << x for i, x in enumerate(t))
            put(g)
            z.append(g)
        print("side", j, len(set(z)), "distinct", (max(t) + 1))
        table.append(z)
    r = random.Random(98413)
    for _ in range(tests):
        put(r.choice(table[0]) ^ r.choice(table[1]))
    print(count, "total")


if __name__ == "__main__":
    root = sys.argv[1]
    with open(sys.argv[2], "w") as out, open(sys.argv[3], "w") as info:
        run(root, out, 1024)
