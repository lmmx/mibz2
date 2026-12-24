"""Test the two-wave seed set on anchored binary texts and the mutual copy."""

from itertools import product


def waves(text, L):
    n = len(text)
    sa = sorted(range(n), key=lambda i: text[i:] + text[:i])
    isa = [sa.index(i) for i in range(n)]
    first = {}
    second = {}
    intervals = set()
    i = 0
    while i < n:
        best = 0
        for a in (isa[i] - 1, isa[i] + 1):
            if 0 <= a < n and sa[a] < i:
                j, k = sa[a], 0
                while i + k < n and text[i + k] == text[j + k]:
                    k += 1
                if k > best:
                    best, src = k, j
        if best < L:
            i += 1
            continue
        intervals.update(range(src, min(src + best, i)))
        first.update({i + t: src + t for t in range(best)})
        i += best
    gaps = set(range(n)) - set(first)
    for p in gaps:
        for a in (isa[p] - 1, isa[p] + 1):
            if 0 <= a < n and sa[a] in first and text[sa[a]] == text[p]:
                second[p] = sa[a]
                break
    seeds = (gaps - set(second)) | (gaps & intervals)

    def run(literals):
        known = {i: text[i] for i in literals}
        for dest, src in first.items():
            if src not in known:
                return False
            known[dest] = known[src]
        for dest, src in second.items():
            if dest not in known:
                known[dest] = known[src]
        return len(known) == n and all(known[i] == text[i] for i in range(n))

    assert run(seeds)
    assert all(not run(gaps - {i}) for i in seeds)
    return len(first), len(second), len(seeds), sum(first[s] == d for d, s in second.items())


if __name__ == "__main__":
    A = "abcdefghijklmnop"
    example = waves(A + A + "q", 16)
    assert example == (16, 16, 17, 16)
    count = 0
    for n in range(2, 11):
        for text in product("ab", repeat=n):
            if any(text == text[i:] + text[:i] for i in range(1, n)):
                continue
            for L in range(1, min(n, 6) + 1):
                waves(text, L)
                count += 1
    print("primitive anchored threshold cases", count)
    print("AAq first destinations, candidates, required seeds, two-cycles", *example)
