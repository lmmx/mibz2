"""Routing against spelling on a synthetic Wikidata-like column (not real data).

Induces the BWT of a synthetic JSON text on a contiguous base (first byte from '"' to '1'),
then again on a sub-interval (first byte '"'), and reports: distinct return words, the minimal
routing alphabet 1 + des(P^-1), translation pieces of P (the runs of the minimal routing column),
runs of the return-word column, and pieces that are both constant-word and translation.

    python3 routing_census.py [RECORDS]
"""

import random
import sys
import uuid


def record(rng):
    """One synthetic Wikidata-like statement."""
    q = rng.randint(1, 99999999)
    guid = str(uuid.UUID(int=rng.getrandbits(128))).upper()
    prop = rng.choice([31, 17, 131, 279, 625, 646])
    return (
        '{"type":"statement","mainsnak":{"snaktype":"value","property":"P%d","hash":"%040x",'
        '"datavalue":{"value":{"entity-type":"item","numeric-id":%d,"id":"Q%d"},'
        '"type":"wikibase-entityid"}},"id":"Q%d$%s","rank":"normal"}'
        % (prop, rng.getrandbits(160), q, q, q, guid)
    )


def suffix_order(text):
    """Cyclic rotation order by prefix doubling."""
    n = len(text)
    rank, order, k = [ord(c) for c in text], list(range(n)), 1
    while True:

        def key(i, rank=rank, k=k):
            return rank[i], rank[(i + k) % n]

        order.sort(key=key)
        new = [0] * n
        for j in range(1, n):
            new[order[j]] = new[order[j - 1]] + (key(order[j]) != key(order[j - 1]))
        rank = new
        if rank[order[-1]] == n - 1:
            return order
        k *= 2


def induce(step, label, lo, hi):
    """First return to [lo, hi): the induced permutation (base offsets) and return words."""
    perm, words = [], []
    for b in range(lo, hi):
        x, word = b, []
        while True:
            word.append(label(x))
            x = step(x)
            if lo <= x < hi:
                break
        perm.append(x - lo)
        words.append(tuple(reversed(word)))
    return perm, words


def report(name, perm, words):
    """Print the routing and spelling statistics of one induced level."""
    m = len(perm)
    inv = [0] * m
    for i, t in enumerate(perm):
        inv[t] = i
    alphabet = 1 + sum(inv[t] > inv[t + 1] for t in range(m - 1))
    trans = 1 + sum(perm[i + 1] != perm[i] + 1 for i in range(m - 1))
    runs = 1 + sum(words[i + 1] != words[i] for i in range(m - 1))
    print(
        f"{name}: rows {m}; distinct words {len(set(words))}; routing alphabet {alphabet}; "
        f"translation pieces {trans} ({m / trans:.2f} rows each); word runs {runs}"
    )


def main():
    """Build the synthetic column and report two induced levels."""
    rng = random.Random(7)
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 400
    text = ",".join(record(rng) for _ in range(count))
    order = suffix_order(text)
    n = len(text)
    col = [text[(p - 1) % n] for p in order]
    first = [text[p] for p in order]
    where = {p: r for r, p in enumerate(order)}
    lf = [where[(p - 1) % n] for p in order]
    rows = [i for i in range(n) if '"' <= first[i] <= "1"]
    lo, hi = rows[0], rows[-1] + 1
    perm1, words1 = induce(lambda x: lf[x], lambda x: col[x], lo, hi)
    print(f"n = {n}")
    report("level 1 (first byte '\"'..'1')", perm1, words1)
    sub = [i - lo for i in range(lo, hi) if first[i] == '"']
    perm2, words2 = induce(lambda x: perm1[x], lambda x: words1[x], sub[0], sub[-1] + 1)
    report("level 2 (first byte '\"')", perm2, words2)


if __name__ == "__main__":
    main()
