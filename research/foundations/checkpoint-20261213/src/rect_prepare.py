"""Two independent alphabets of 96 real binary choices, on one stored body."""

import argparse, json
from weave import instances, book, nums
from weave_choose import shift
from weave_spacing import entries


def make(a, p, q, magic, lo, hi, u, w):
    assert 0 < lo < hi < a.size
    left = next(i for i, x in enumerate(a.order) if a.pos[x] >= lo)
    right = next(i for i, x in enumerate(a.order) if a.pos[x] >= hi)
    L = a.pos[a.order[left]]
    R = a.pos[a.order[right]]
    if L == lo:
        lo += 1
    ir = [
        i
        for i in range(a.m)
        if p[i] >= magic + w and L < a.pos[a.head[i]] and a.pos[a.tail[i]] < R
    ]
    ot = [
        i
        for i in range(a.m)
        if q[i] < magic + u
        and all(a.pos[x] < L or a.pos[x] > R for x in (a.head[i], a.tail[i]))
    ]

    def dense(s):
        h = sum(1 << i for i in s)
        while len(s) > 96:
            k = min(s, key=lambda i: (a.g[i] & h).bit_count())
            s.remove(k)
            h ^= 1 << k
        assert len(s) == 96
        return s

    ir = dense(ir)
    ot = dense(ot)
    return dict(
        id=a.k,
        left=left,
        right=right,
        L=L,
        R=R,
        inside=ir,
        outside=ot,
        bits_gap=min(p[i] for i in ir) - max(q[i] for i in ot),
    )


def read(path, k):
    f = open(path)
    while True:
        x, crc, m = map(int, f.readline().split())
        v = [tuple(map(int, f.readline().split())) for i in range(2 * m + 1)]
        if x == k:
            return v, crc


def part(d, s, tag, out):
    ids = {s[0][0]: 0}
    for j, i in enumerate(d):
        for z in range(2):
            ids[2 * i + 1 + z] = 2 * j + 1 + z
    assert len(ids) == 2 * len(d) + 1
    v = []
    r = 0xFFFFFFFF
    for x, n, c in s:
        if x in ids:
            v.append([ids[x], 0, 0])
        v[-1][1] += n
        v[-1][2] = shift(v[-1][2], n) ^ c
        r = shift(r, n) ^ c
    assert len(v) == 2 * len(d) + 1
    crc = r ^ 0xFFFFFFFF
    print(tag, crc, len(d), file=out)
    for z in v:
        print(*z, file=out)
    return crc


def run(dir, sums, out, meta):
    k = 270
    a = next(a for a in instances(0, dir) if a.k == k)
    p, q = next((p, q) for j, p, q in entries(dir + "weave_span.tsv") if j == k)
    magic = int(book(dir + "weave_span.tsv")[k]["magic"])
    data = make(a, p, q, magic, 440000, 710000, 110000, 250000)
    s, old = read(sums, k)
    assert [t[0] for t in s] == a.order
    with open(out, "w") as f:
        d = s[data["left"] : data["right"]]
        data["inner_crc"] = part(data["inside"], d, 0, f)
        assert part(data["outside"], s, 1, f) == old
    data["crc"] = old
    with open(meta, "w") as f:
        print(json.dumps(data), file=f)
    print({k: v for k, v in data.items() if type(v) == int})


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    for k in ("dir", "sums", "out", "meta"):
        p.add_argument(k)
    run(**vars(p.parse_args()))
