"""Check forced-word rank transport against direct text rotation and fixed-bigram masks."""

from collections import Counter, defaultdict
from itertools import combinations, product
from math import comb


def transport(word):
    n = len(word)
    start = sorted(range(n), key=lambda i: word[i:] + word[:i])
    rank = dict(zip(start, range(n)))
    extended = word * 4
    tested = 0
    for k in range(1, n + 1):
        prefixes = defaultdict(list)
        for i in start:
            prefixes[extended[i : i + k]].append(i)
        for u, positions in prefixes.items():
            for length in range(1, n + 1):
                packets = {extended[i : i + k + length] for i in positions}
                if len(packets) != 1:
                    break
                (common,) = packets
                payload = common[:length]
                endpoint = common[length:]
                image = [rank[(i + length) % n] for i in positions]
                selected = [
                    rank[j]
                    for j in prefixes[endpoint]
                    if extended[n + j - length : n + j] == payload
                ]
                assert selected == image
                offsets = [j - rank[i] for i, j in zip(positions, image)]
                breaks = sum(x != y for x, y in zip(offsets, offsets[1:]))
                assert breaks == sum(y != x + 1 for x, y in zip(image, image[1:]))
                assert u == common[:k]
                tested += 1
    return tested


def masks(m):
    masks_seen = set()
    inventories = set()
    for chosen in combinations(range(2 * m), m):
        pieces = []
        for j in range(2 * m):
            width = (2 * m - 1).bit_length()
            tag = format(j, f"0{width}b").translate(str.maketrans("01", "de"))
            pieces.append(("a" if j in chosen else "c") + "b" + tag + "f")
        word = "".join(pieces)
        rotations = sorted(word[i:] + word[:i] for i in range(len(word)))
        assert len(set(rotations)) == len(word)
        mask = tuple(
            i for i, row in enumerate(r for r in rotations if r[0] == "b") if row[-1] == "a"
        )
        assert mask == chosen
        masks_seen.add(mask)
        inventories.add(tuple(sorted(Counter(zip(word, word[1:] + word[:1])).items())))
    assert len(inventories) == 1 and len(masks_seen) == comb(2 * m, m)
    return len(masks_seen)


if __name__ == "__main__":
    for alphabet, limit in [("ab", 9), ("abc", 7)]:
        necklaces = checks = 0
        for n in range(1, limit + 1):
            for letters in product(alphabet, repeat=n):
                w = "".join(letters)
                if all(w < w[i:] + w[:i] for i in range(1, n)):
                    necklaces += 1
                    checks += transport(w)
        print(alphabet, "primitive necklaces", necklaces, "forced transports", checks)
    print("fixed-bigram masks for m=1..6", [masks(m) for m in range(1, 7)])
