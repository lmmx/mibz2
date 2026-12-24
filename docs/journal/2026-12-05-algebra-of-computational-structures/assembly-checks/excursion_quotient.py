"""Check the BEST-tour quotient without external libraries.

The tour side uses only successive excursions to single letters. The independent
reference spells the excursions to every cyclic factor and sorts whole rotations.
"""

from collections import Counter, defaultdict
from fractions import Fraction
from itertools import product


def least_rotation(seq):
    return min(seq[i:] + seq[:i] for i in range(len(seq)))


def rotation_order(seq):
    return sorted(range(len(seq)), key=lambda i: seq[i:] + seq[:i])


def necklaces(alph, n):
    for w in map("".join, product(alph, repeat=n)):
        if set(w) == set(alph) and all(w < w[i:] + w[:i] for i in range(1, n)):
            yield w


def return_words(w, positions):
    n = len(w)
    return [
        (w + w)[p : p + ((positions[(j + 1) % len(positions)] - p) % n or n)]
        for j, p in enumerate(positions)
    ]


def closed_excursions(w, c):
    returns = return_words(w, [i for i, s in enumerate(w) if s == c])
    dictionary = sorted({r + c for r in returns})
    codes = {s: i for i, s in enumerate(dictionary)}
    u = least_rotation(tuple(codes[r + c] for r in returns))
    clusters = {
        tuple(i for i, r in enumerate(dictionary) if r.startswith(s[:j]))
        for s in dictionary
        for j in range(1, len(s) + 1)
    }
    return u, tuple(sorted(clusters))


def direct(w):
    n = len(w)
    order = rotation_order(w)
    located = {}
    for length in range(1, n + 1):
        sets = defaultdict(list)
        for row, p in enumerate(order):
            sets[(w + w)[p : p + length]].append(row)
        for s, rows in sets.items():
            located.setdefault(tuple(rows), s)
    raw = {}
    for rows, s in located.items():
        positions = sorted(order[j] for j in rows)
        ret = return_words(w, positions)
        dictionary = sorted(set(ret), key=lambda r: r + s)
        codes = [dictionary.index(r) for r in ret]
        last = {p: codes[i - 1] for i, p in enumerate(positions)}
        raw[rows] = (s, tuple(last[order[j]] for j in rows))
    return raw


def expand(data):
    family = {}
    lo = 0
    for u, clusters in data:
        m = len(u)
        order = rotation_order(u)
        rank = {p: i for i, p in enumerate(order)}
        intervals = set()
        for length in range(m + 1):
            groups = defaultdict(list)
            for j, p in enumerate(order):
                groups[(u + u)[p : p + length]].append(j)
            for rows in groups.values():
                for cluster in clusters:
                    section = tuple(i for i in rows if u[(order[i] + length) % m] in cluster)
                    if section:
                        intervals.add(section)
        for rows in intervals:
            times = sorted(order[j] for j in rows)
            seq = dict(zip(times, return_words(u, times)))
            sorted_classes = []
            for i in rows:
                run = seq[order[i]]
                if not sorted_classes or sorted_classes[-1] != run:
                    sorted_classes.append(run)
            assert len(set(sorted_classes)) == len(sorted_classes)
            last = {p: sorted_classes.index(seq[times[j - 1]]) for j, p in enumerate(times)}
            family[tuple(lo + j for j in rows)] = tuple(last[order[j]] for j in rows)
        assert len(rank) == m
        lo += m
    return family


def ascent_cycle(u):
    order = rotation_order(u)
    rank = {p: i for i, p in enumerate(order)}
    return tuple(rank[(p + 1) % len(u)] for p in order)


def recover(fam, contents):
    data = []
    lo = 0
    for m in contents:
        block = tuple(range(lo, lo + m))
        last = fam[block]
        forward_code = sorted(last)
        forward = sorted(range(m), key=lambda i: (last[i], i))
        i = 0
        codes = []
        for _ in range(m):
            codes.append(forward_code[i])
            i = forward[i]
        groups = defaultdict(set)
        for j, e in enumerate(forward_code):
            groups[e].add(lo + j)
        clusters = set()
        for rows in fam:
            meet = tuple(e for e, g in groups.items() if g.intersection(rows))
            if meet and set(rows) == set().union(*(groups[e] for e in meet)):
                clusters.add(meet)
        data.append((least_rotation(tuple(codes)), tuple(sorted(clusters))))
        lo += m
    return tuple(data)


def matrix(w):
    return tuple(sorted(Counter(zip(w, w[1:] + w[:1])).items()))


def inventory_check():
    # Coefficients of the ordered dictionary inventory at two complete profiles.
    # Generate candidate return spellings without using a global necklace.
    alphabet = "abc"
    compared = 0
    for profile in ("aaabbc", "aabbcc"):
        words = [w for w in necklaces(alphabet, len(profile)) if "".join(sorted(w)) == profile]
        for c in alphabet:
            observed = Counter((closed_excursions(w, c), matrix(w)) for w in words)
            others = profile.replace(c, "")
            strings = [
                c + "".join(t)
                for k in range(len(others) + 1)
                for t in product(alphabet.replace(c, ""), repeat=k)
                if all(t.count(a) <= others.count(a) for a in set(others))
            ]
            strings.sort(key=lambda s: s + c)
            result = Counter()
            for u in {data[0] for data, M in observed}:
                multiplicities = Counter(u)

                def fill(index, start, rest, selected):
                    if index == len(multiplicities):
                        if not sum(rest.values()):
                            full = [r + c for r in selected]
                            clusters = {
                                tuple(i for i, r in enumerate(full) if r.startswith(s[:j]))
                                for s in full
                                for j in range(1, len(s) + 1)
                            }
                            M = Counter()
                            for i, r in enumerate(selected):
                                for e in zip(r, r[1:] + c):
                                    M[e] += multiplicities[i]
                            result[((u, tuple(sorted(clusters))), tuple(sorted(M.items())))] += 1
                        return
                    for i in range(start, len(strings)):
                        r = strings[i]
                        need = Counter(
                            {a: v * multiplicities[index] for a, v in Counter(r[1:]).items()}
                        )
                        if all(rest[a] >= v for a, v in need.items()):
                            fill(index + 1, i + 1, rest - need, selected + [r])

                fill(0, 0, Counter(others), [])
            assert result == observed
            compared += len(result)
    print("nonempty dictionary-inventory coefficients:", compared)


def closed_path_series_check():
    # Compare the multivariate log inventory to primitive rotation orbits
    # and their proper powers, retaining all nine individual edge weights.
    alp = "abc"
    bound = 7

    def degree_vector(w):
        edges = Counter(zip(w, w[1:] + w[:1]))
        return tuple(edges[a, b] for a in alp for b in alp)

    exc = [
        degree_vector("a" + "".join(mid)) for n in range(bound) for mid in product("bc", repeat=n)
    ]
    total = Counter()
    power = {tuple([0] * 9): 1}
    for j in range(1, bound + 1):
        nxt = Counter()
        for v, k in power.items():
            room = bound - sum(v)
            for e in exc:
                if sum(e) <= room:
                    nxt[tuple(a + b for a, b in zip(v, e))] += k
        for v, k in nxt.items():
            total[v] += Fraction(k, j)
        power = nxt
    target = Counter()
    for n in range(1, bound + 1):
        for w in map("".join, product(alp, repeat=n)):
            if "a" in w and all(w < w[j:] + w[:j] for j in range(1, n)):
                v = degree_vector(w)
                for d in range(1, 1 + bound // n):
                    target[tuple(d * a for a in v)] += Fraction(1, d)
    assert total == target
    print("multivariate log coefficients through degree", bound, ":", len(total))


def queue_witness():
    words = ["acbabcaabba", "acbcabbaaba"]
    qs = [
        tuple("".join(w[(j + 1) % len(w)] for j, b in enumerate(w) if b == c) for c in "abc")
        for w in words
    ]
    raw = [{rows: col for rows, (_, col) in direct(w).items()} for w in words]
    assert [w.count("ac") for w in words] == [1, 1]
    assert matrix(words[0]) == matrix(words[1]) and raw[0] == raw[1]
    assert qs == [("cbaba", "acba", "ba"), ("cbaba", "cbaa", "ba")]
    print("same graph, last exits and family; queues:", qs)


def check():
    profiles = ("aabbc", "aabbcc", "aabbccd", "aaabbc")
    fibres = {p: defaultdict(list) for p in profiles}
    named = {p: defaultdict(list) for p in profiles}
    total = entries = 0
    for alphabet, maximum in [("abc", 8), ("abcd", 7)]:
        for length in range(len(alphabet), maximum + 1):
            for w in necklaces(alphabet, length):
                counts = tuple(w.count(c) for c in alphabet)
                data = tuple(closed_excursions(w, c) for c in alphabet)
                raw = direct(w)
                family = {r: v for r, (s, v) in raw.items()}
                assert expand(data) == family and recover(family, counts) == data, w
                pos = rotation_order(w)
                for c, (u, _) in zip(alphabet, data):
                    ordered = [p for p in pos if w[p] == c]
                    times = sorted(ordered)
                    follow = {p: times[(j + 1) % len(times)] for j, p in enumerate(times)}
                    assert ascent_cycle(u) == tuple(ordered.index(follow[p]) for p in ordered)
                    assert raw[tuple(i for i, p in enumerate(pos) if w[p] == c)][1] == tuple(
                        u[(p - 1) % len(u)] for p in rotation_order(u)
                    )
                total += 1
                entries += len(family)
                profile = "".join(sorted(w))
                if profile in fibres:
                    fibres[profile][data].append(w)
                    named[profile][tuple(sorted(raw.items()))].append(w)
    print("primitive necklaces / directly compared intervals:", total, entries)
    for p in profiles:
        histogram = Counter(map(len, fibres[p].values()))
        named_hist = Counter(map(len, named[p].values()))
        print(
            p,
            "classes by fibre size:",
            dict(sorted(histogram.items())),
            "with shortest names:",
            dict(sorted(named_hist.items())),
        )
    for data, ws in fibres["aaabbc"].items():
        print(data[0], *ws)
    assert [sorted(map(len, fibres[p].values())) for p in profiles] == [
        [6],
        [14],
        [90],
        [1, 1, 2, 2, 4],
    ]
    assert [max(map(len, named[p].values())) for p in profiles] == [1, 3, 3, 1]


if __name__ == "__main__":
    check()
    inventory_check()
    queue_witness()
    closed_path_series_check()
