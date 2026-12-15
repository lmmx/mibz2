import statistics
from weave import book, nums


def greedy(p, q, w):
    last = -(10**10)
    r = []
    for i, (a, b) in enumerate(zip(p, q)):
        if a - last >= w:
            r.append(i)
            last = b
    return r


def select(p, q, k):
    lo = 1
    hi = q[-1] - p[0] + 1
    assert len(p) >= k >= 2
    while lo + 1 < hi:
        w = (lo + hi) // 2
        if len(greedy(p, q, w)) >= k:
            lo = w
        else:
            hi = w
    return lo, greedy(p, q, lo)[:k]


def entries(path="results/weave_span.tsv"):
    t = book(path)
    for i, h in t.items():
        yield i, nums(h["first"]), nums(h["last"])


if __name__ == "__main__":
    for k in [64, 72, 80, 84, 90, 96, 100, 110, 120]:
        r = sorted((select(p, q, k)[0], i) for i, p, q in entries())
        print(k, len(r), r[:3], r[10], r[116], r[-1])
    for w in [512, 1024, 2048, 4096, 8192, 16384]:
        r = sorted((len(greedy(p, q, w)), i) for i, p, q in entries())
        print(w, len(r), r[:3], r[10], r[116], r[-1])
