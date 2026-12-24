"""Check the geometry of duplicate word births in the right-end Cells model.

Python 3, standard library only. Checks primitive cyclic text with and without
primary-row isolation. Each band belongs to two lists: sources in original L
order and images initially stably sorted by byte. Keeping its slot identity is
essential even when two slots carry the same byte word.
"""

from collections import Counter
from itertools import product


def ranks(text):
    return sorted(range(len(text)), key=lambda i: text[i:] + text[:i])


def trace(text, marked, watch=None, verify=False):
    n = len(text)
    if (text + text).find(text, 1) != n:
        return None
    sa = ranks(text)
    p = sa.index(0)
    last = bytes(text[i - 1] for i in sa)
    cuts = {0, n}
    cuts.update(i for i in range(1, n) if last[i] != last[i - 1])
    if marked:
        cuts.update((p, p + 1))
    cuts = sorted(cuts)
    widths = [b - a for a, b in zip(cuts, cuts[1:])]
    labels = [last[x : x + 1] for x in cuts[:-1]]
    sources = list(range(len(widths)))
    images = sorted(sources, key=labels.__getitem__)
    carries = [marked and c == p for c in cuts[:-1]]
    first_use = {}
    raw_pairs = set()
    splits = {}
    words = labels.copy()
    raw_id = sources.copy()
    live_twins = []
    counts = Counter()
    tot = n
    isa = [0] * n
    for i, x in enumerate(sa):
        isa[x] = i
    while sources[-1] != images[-1]:
        left, right = sources[-1], images[-1]
        key = words[raw_id[left]] + words[raw_id[right]]
        born = len(words)
        children = (raw_id[left], raw_id[right])
        if verify:
            assert children not in raw_pairs
            raw_pairs.add(children)
            components = tuple(words[u] for u in children)
            assert splits.setdefault(key, components) == components
        for old in children:
            first_use.setdefault(old, key)
        words.append(key)
        previous_twins = [s for s in sources if words[raw_id[s]] == key]
        lsize, rsize = widths[left], widths[right]
        # A physical cut of one point in each lane of the shorter band.
        remove = min(lsize, rsize)
        if rsize > lsize:
            widths[right] -= lsize
            survivor = left
            sources.pop()
            sources.insert(sources.index(right) + 1, left)
        elif rsize < lsize:
            widths[left] -= rsize
            survivor = right
            images.pop()
            images.insert(images.index(left) + 1, right)
        else:
            images.pop()
            sources.pop()
            sources[sources.index(right)] = left
            survivor = left
        raw_id[survivor] = born
        carries[survivor] = carries[left] or carries[right]
        counts["joins"] += 1
        if previous_twins:
            at = images.index(survivor)
            m = len(previous_twins)
            assert set(images[at + 1 : at + 1 + m]) == set(previous_twins)
            counts["live-twin births"] += 1
            if verify:
                # Check the actual suffix ranks after stripping the common prefix.
                # The image order is a tiling of [0,tot-remove).
                pos = 0
                for band in images:
                    if band == survivor or band in previous_twins:
                        for lane in range(pos, pos + widths[band]):
                            mid = isa[(sa[lane] + len(words[children[0]])) % n]
                            assert (tot - remove <= mid < tot) if band == survivor else (mid >= tot)
                    pos += widths[band]
                assert pos == tot - remove
        tot -= remove
        if watch is not None:
            ids = [
                raw_id[v]
                for v in sources
                if widths[v] == 1 and words[raw_id[v]] == watch and not carries[v]
            ]
            if len(ids) == 2 and not live_twins:
                live_twins = ids
    assert words[raw_id[sources[-1]]] in (text + text)
    return counts, [first_use.get(v) for v in live_twins]


def check():
    totals = Counter()
    for q, maxn in ((2, 11), (3, 7)):
        for n in range(1, maxn + 1):
            for x in product(range(q), repeat=n):
                t = bytes(x)
                for marked in (False, True):
                    result = trace(t, marked, verify=True)
                    if result:
                        totals["primitive marked/unmarked traces"] += 1
                        totals.update(result[0])
    for w in [b"ab"] + [b"a" + b"bc" * k for k in range(1, 65)]:
        t = b"a" + w + w + b"a"
        counts, parents = trace(t, True, w, True)
        assert set(parents) == {b"a" + w, b"a" + w + w}
    print(dict(totals))
    print("65 divergence witnesses, including lengths 17, 33 and 129, passed")


if __name__ == "__main__":
    check()
