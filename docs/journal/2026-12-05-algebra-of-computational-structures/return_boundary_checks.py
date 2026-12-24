"""Check the return-boundary theorem on primitive cyclic texts. Python 3.9+."""

from bisect import bisect_left
from collections import Counter
from itertools import product
from random import Random


def common_prefix(a, b):
    i = 0
    while i < min(len(a), len(b)) and a[i] == b[i]:
        i += 1
    return a[:i]


def repeat_link(p):
    """Longest prefix reappearing at positive offset, overlaps included."""
    for length in range(len(p) - 1, 0, -1):
        if p.find(p[:length], 1) >= 0:
            return p[:length]
    return ""


def inspect(s, totals):
    n = len(s)
    doubled = s + s
    if doubled.find(s, 1) < n:
        return {}
    rotations = [doubled[i : i + n] for i in range(n)]
    sa = sorted(range(n), key=rotations.__getitem__)
    rank = {i: r for r, i in enumerate(sa)}
    gaps = [common_prefix(rotations[i], rotations[j]) for i, j in zip(sa, sa[1:])]
    nodes = set(gaps) | {""}
    links = {p: repeat_link(p) for p in nodes}

    for p in nodes:
        # Every proper suffix of a branching context is branching. In the
        # prefix tree, its LCA with p is their longest common prefix.
        suffixes = [p[i:] for i in range(1, len(p) + 1)]
        assert all(z in nodes for z in suffixes)
        lcas = (common_prefix(p, z) for z in suffixes)
        assert links[p] == max(lcas, key=len, default="")
        before = max((z for z in suffixes if z < p), default="")
        after = min((z for z in suffixes if z > p), default="")
        assert links[p] == max((common_prefix(p, z) for z in (before, after)), key=len)
        assert links[p] in nodes and (not p or len(links[p]) < len(p))
        # Lexicographic order of node labels is ordered-trie preorder.
        active = sorted(suffixes)
        j = bisect_left(active, p)
        neighbors = active[max(0, j - 1) : j + 1]
        assert links[p] == max((common_prefix(p, z) for z in neighbors), key=len, default="")

    # Test every repeated context and one representative for each singleton.
    contexts = {p[:length] for p in gaps for length in range(1, len(p) + 1)}
    guarded_gaps = [""] + gaps + [""]
    for r, i in enumerate(sa):
        unique_length = 1 + max(map(len, guarded_gaps[r : r + 2]))
        contexts.add(rotations[i][:unique_length])

    observed_links = dict.fromkeys(nodes, "")
    columns = {}
    observed_sum = 0
    # The cycle on each first-letter interval forgets the interleaving
    # between distinct first letters. Store these backward cycles in ranks.
    root_predecessor = {}
    for letter in set(s):
        positions = [i for i in range(n) if s[i] == letter]
        for j, i in enumerate(positions):
            root_predecessor[rank[i]] = rank[positions[j - 1]]
    for w in contexts:
        # Direct oracle: spell the circular return words in source order,
        # rank the complete words, and sort all rotations of that code text.
        starts = [i for i in range(n) if rotations[i].startswith(w)]
        k = len(starts)
        words = []
        for j, i in enumerate(starts):
            distance = (starts[(j + 1) % k] - i) % n or n
            words.append(doubled[i : i + distance])
        dictionary = sorted(set(words), key=lambda word: word + w)
        encode = {word: i for i, word in enumerate(dictionary)}
        codes = [encode[word] for word in words]
        derived_sa = sorted(range(k), key=lambda j: codes[j:] + codes[:j])
        direct = [codes[(j - 1) % k] for j in derived_sa]

        lo = min(rank[i] for i in starts)
        ordered = sa[lo : lo + k]
        assert ordered == [starts[j] for j in derived_sa]
        # Standardisation of a canonical last column recovers LF.
        lf = [None] * k
        for target, source in enumerate(sorted(range(k), key=direct.__getitem__)):
            lf[source] = target
        for local_rank in range(k):
            pred = root_predecessor[lo + local_rank]
            while not lo <= pred < lo + k:
                pred = root_predecessor[pred]
            assert lf[local_rank] == pred - lo
        # Compute outgoing IDs from the precomputed gap markers. Move each
        # to the rank of the following occurrence to get the last column.
        outgoing = [0]
        for r in range(lo, lo + k - 1):
            p = gaps[r]
            equal = len(w) <= len(links[p])
            outgoing.append(outgoing[-1] + int(not equal))
            j = derived_sa[r - lo]
            j_next = derived_sa[r - lo + 1]
            assert equal == (words[j] == words[j_next])
            if words[j] == words[j_next] and len(w) > len(observed_links[p]):
                observed_links[p] = w
            totals["gap_tests"] += 1
        predicted = [-1] * k
        for j, i in enumerate(starts):
            dest = starts[(j + 1) % k]
            predicted[rank[dest] - lo] = outgoing[rank[i] - lo]
        assert predicted == direct
        columns[w] = direct
        if w in nodes:
            observed_sum += len(dictionary) - 1

    # A node of degree b owns b-1 adjacent gaps. Accumulate its weight
    # over the open-closed path from its repeat link to the node.
    delta = Counter()
    for p, weight in Counter(gaps).items():
        delta[p] += weight
        delta[links[p]] -= weight
    for p in sorted(nodes - {""}, key=len, reverse=True):
        assert 1 + delta[p] == len(set(columns[p]))
        parent = max((z for z in nodes if len(z) < len(p) and p.startswith(z)), key=len)
        delta[parent] += delta[p]

    depth = {p: sum(bool(z) and p.startswith(z) for z in nodes) for p in nodes}
    predicted_sum = sum(depth[p] - depth[links[p]] for p in gaps)
    assert observed_sum == predicted_sum
    assert observed_links == links
    totals.update(texts=1, columns=len(contexts), gaps=len(gaps), vocabulary_sum=observed_sum)
    return columns


def main():
    examples = [inspect(s, Counter())["a"] for s in ("aacabab", "aacacab")]
    assert examples == [[1, 1, 2, 0], [1, 2, 2, 0]]
    print("seven-byte examples:", examples)
    for s in ("aacabab", "aacacab"):
        assert sorted(range(len(s)), key=lambda p: s[p:] + s[:p]) == [0, 5, 3, 1, 6, 4, 2]
    assert [inspect(s, Counter())["a"] for s in ("abacad", "abadac")] == [[2, 0, 1], [1, 2, 0]]
    assert [inspect(s, Counter())["b"] for s in ("aabbbc", "abacbb")] == [[1, 0, 0], [2, 0, 1]]
    for s in ("aabbcc", "aaccbb"):
        columns = inspect(s, Counter())
        assert all(col == ([1, 0] if len(w) == 1 else [0]) for w, col in columns.items())

    exhaustive = Counter()
    for alphabet, max_length in (("ab", 10), ("abc", 7)):
        for n in range(2, max_length + 1):
            for letters in product(alphabet, repeat=n):
                inspect("".join(letters), exhaustive)
    print("exhaustive:", dict(sorted(exhaustive.items())))

    sample = Counter()
    rng = Random(20261206)
    for j in range(200):
        alphabet = "ab" if j % 2 == 0 else "abc"
        s = "".join(rng.choices(alphabet, k=25 + j % 72))
        inspect(s, sample)
    print("sample:", dict(sorted(sample.items())))


if __name__ == "__main__":
    main()
