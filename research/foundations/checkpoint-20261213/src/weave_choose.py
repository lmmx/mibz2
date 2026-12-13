"""Reproject the full table on well-spaced switches. Recombine the swallowed arcs."""

from weave import book, nums
from weave_spacing import entries, select
import sys


def linear(a, x):
    v = 0
    while x:
        v ^= a[(x & -x).bit_length() - 1]
        x &= x - 1
    return v


def shift_table():
    def once(x):
        for _ in range(8):
            x = (x << 1 & 0xFFFFFFFF) ^ (0x04C11DB7 if x >> 31 else 0)
        return x

    a = [[once(1 << j) for j in range(32)]]
    for _ in range(20):
        a.append([linear(a[-1], x) for x in a[-1]])
    return a


T = shift_table()


def shift(x, n):
    while n:
        x = linear(T[(n & -n).bit_length() - 1], x)
        n &= n - 1
    return x


def shrink(n, f, h, picks, sums):
    order = nums(h["order"])
    w = nums(h["widths"])
    uses = nums(h["sites"])
    s = h["control"]
    k, goal, m = map(int, f.readline().split())
    assert n == k and m == len(s) and len(order) == 2 * m + 1
    ids = {0: 0}
    for j, i in enumerate(picks):
        ids[2 * i + 1] = j * 2 + 1
        ids[2 * i + 2] = j * 2 + 2
    v = [0] * len(ids)
    z = [0] * len(ids)
    r = []
    y = 0xFFFFFFFF
    for slot in order:
        x, l, b = map(int, f.readline().split())
        assert x == slot and w[x] == l
        if slot in ids:
            r.append(ids[slot])
        i = r[-1]
        v[i] += l
        z[i] = shift(z[i], l) ^ b
        y = shift(y, l) ^ b
    assert y ^ 0xFFFFFFFF == goal
    print(k, goal, len(picks), file=sums)
    for i in r:
        print(i, v[i], z[i], file=sums)

    def csv(a):
        return ",".join(map(str, a))

    print(
        k,
        m,
        csv(v),
        csv(r),
        "".join(s[i] for i in picks),
        csv(uses[i] for i in picks),
        sep="\t",
    )


if __name__ == "__main__":
    directory, inp, out, gaps = sys.argv[1:5]
    target = int(sys.argv[5]) if len(sys.argv) > 5 else 96
    q = book(directory + "weave0.tsv")
    f = open(inp)
    sums = open(out, "w")
    tab = open(gaps, "w")
    print("block\ttotal\twidths\torder\tcontrol\tsites")
    print("block,gap,slots", file=tab)
    for k, p, r in entries(directory + "weave_span.tsv"):
        gap, h = select(p, r, target)
        print(k, gap, "|".join(map(str, h)), file=tab, sep=",")
        shrink(k, f, q[k], h, sums)
    assert not f.read().strip()
