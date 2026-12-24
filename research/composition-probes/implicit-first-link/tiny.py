"""All permutations through 4 rows. Each orbit gets an independent seed."""

from itertools import permutations, product

# (tier, original command). The two side heads terminate in the same
# queue as a literal, even though the second command is nonliteral.
KEYS = [(0, 256), (1, 1), (2, 2), (3, 3), (4, 4), (4, 257)]
H = 4
MASK = 3


def book():
    words = {}
    rule = {}
    for k in range(1, H):
        f = max(words, default=-1) + 1
        start = f + int(f > 0)
        rule[k] = (start, f)
        for c, w in list(words.items()):
            words[start + c] = (k,) + w
        words[start + f] = (k,)
    words[max(words) + 1] = (256,)
    return words, rule


WORDS, RULE = book()
F = max(WORDS) + 1
L = F + 1


def check(p, q, flags):
    m = len(p)

    def take(i):
        j = p[i]
        a, b = q[i][0], q[j][0]
        return not (flags >> j & 1) and b < a and (a == H or b > 0)

    gone = {p[i] for i in range(m) if take(i)}
    late = sum(k == H and take(i) for i, (k, _) in enumerate(q))
    assert all(q[i][0] != H for i in gone)
    # Block-synchronous gathers from the previous rows in tier order.
    packed = [2**16 - 1] * m
    saved = {}
    for k in range(1 + H):
        batch = {}
        for i, (s, c) in enumerate(q):
            if s != k:
                continue
            j = p[i]
            if s == 0:
                w = 4 * (F - 1) + j
            else:
                start, f = (L, F) if s == H else RULE[s]
                w = 4 * start + min(packed[j], 4 * f + j)
            batch[i] = w
        for i, w in batch.items():
            if flags >> i & 1:
                saved[i] = w
            else:
                packed[i] = w
    for i, w in saved.items():
        packed[i] = w
    emitted = 0
    seen = set()
    orbits = 0
    for seed in range(m):
        if seed in seen or seed in gone:
            continue
        before = seed
        at = seed
        orbits += 1
        while True:
            i = before & MASK
            assert i == at and i not in gone
            before = packed[i]
            c = before >> 2
            word = ()
            if c > F:
                word = (q[i][1],)
                c -= L
                emitted += 1
            if c < F:
                word += WORDS[c]
                emitted += 1
            assert word
            for a in word:
                assert at not in seen and q[at][1] == a
                seen.add(at)
                at = p[at]
            assert at == (before & MASK)
            if at == seed:
                break
    assert len(seen) == m and emitted + len(gone) - late == m
    return orbits > 1, late > 0


def adversarial():
    # The incoming word is needed even at a page break. On cycle 0 1 2,
    # H(257) at 0 eats 1(1), then lands on H(4) at 2.
    p = (1, 2, 0)
    q = (KEYS[5], KEYS[1], KEYS[4])
    assert check(p, q, 1) == (False, True)
    assert q[0][1] != q[2][1]
    print("outgoing instead of incoming", (q[2][1], 1), "wanted", (q[0][1], 1))
    # Unprotected zero can disappear. With both pinned it cannot.
    assert check((1, 0), (KEYS[4], KEYS[0]), 1) == (False, True)
    assert check((1, 0), (KEYS[4], KEYS[0]), 3) == (False, False)
    print("origin in zero tier", "unmasked loses the primary")
    # A pair of H heads must never eat one another. Writing their
    # miss at the fence makes the minimum compare the wrong ranks.
    assert check((1, 0), (KEYS[4], KEYS[5]), 0) == (False, False)
    assert min(4 * F + 0, 4 * F + 1) % 4 == 0
    print("H H", "unshielded miss would return 0 instead of 1")
    # At a one-row fixed point no suffix exists. Blank and stop differ.
    assert check((0,), (KEYS[4],), 1) == (False, False)
    assert L + F == 2 * F + 1
    print("empty collides if stop =", L + F)
    # AA endpoint protection alone is not an edit solution. A changed
    # jump can cross the left endpoint while its original target was inside.
    assert check((1, 2, 0), (KEYS[4], KEYS[0], KEYS[4]), 1) == (False, True)
    print("query [1,2)", "true rank 1, shortened rank 2")


if __name__ == "__main__":
    adversarial()
    for m in range(1, 5):
        n = disconnected = joined = 0
        for p in permutations(range(m)):
            for q in product(KEYS, repeat=m):
                for flags in range(1 << m):
                    d, j = check(p, q, flags)
                    n += 1
                    disconnected += d
                    joined += j
        print(m, n, disconnected, joined)
