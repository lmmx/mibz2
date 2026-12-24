"""Finite oracle for disconnected inputs and counterexamples to weaker wiring laws."""

from itertools import permutations, product


def table(layers):
    """Use one token of each colour, plus a distinguished opaque command."""
    words = []
    intervals = {}
    for layer in range(1, layers + 1):
        k = len(words)
        if k:
            words.append(())
        intervals[layer] = len(words), k
        words.extend([(layer, *w) if w else () for w in words[:k]])
        words.append((layer,))
    intervals[0] = len(words), 0
    words.append((0,))
    return words, intervals


def verify(p, t, pins, words, intervals):
    """Cross-check batch min and add with every forward walk of original commands."""
    n = len(p)
    step = 1 << n.bit_length()
    inf = step * (1 + len(words))
    e = [inf] * n
    a = [inf] * n
    for layer in range(len(intervals)):
        base, bound = intervals[layer]
        for i, v in enumerate(p):
            if t[i] != layer:
                continue
            e[i] = base * step + (min(a[v], bound * step + v) if layer > 1 else v)
            if not pins >> i & 1:
                a[i] = e[i]
    cut = {v for i, v in enumerate(p) if t[i] > t[v] > 0 and not pins >> v & 1}
    if not pins:
        # In a loop not meeting any pin at least one maximum survives.
        assert max(t[i] for i in range(n) if i not in cut) == max(t)

    mass = visits = 0
    covered = set()
    for i in range(n):
        c, dst = divmod(e[i], step)
        word = words[c]
        assert word and len(word) <= max(1, t[i])
        u = i
        for j, lit in enumerate(word):
            assert t[u] == lit
            if j:
                assert u in cut
            if i not in cut:
                assert u not in covered
                covered.add(u)
            u = p[u]
        assert u == dst and u not in cut, (p, t, pins, i, word, u, dst, cut)
        if i not in cut:
            mass += len(word)
            visits += 1
    assert mass == n == len(covered)
    assert n == visits + len(cut)


def obstructions():
    """Smallest witnesses for aliasing, ties, invalid cycle assumptions and edits."""
    # No gap at the boundary, suffix code equals the threshold. The
    # min takes the old edge's *destination* while keeping the fallback code.
    k, radix, v, w = 1, 4, 1, 0
    z = min(k * radix + w, k * radix + v)
    assert divmod(z, radix) == (k, w) and w != v
    print("No fence: p=(1,0), cut=code=1, v=1. Fallback lands on 0.")

    # For 0 -> 1 -> 0, merging across a protected 1 returns from 0
    # to 0 forever. Starting at 1 spells an extra command on a closed lap.
    assert [1, 0, 1] != [1, 0]
    print("No pin: p=(1,0), layers=(2,1), anchor 1, jump=(0,0).")

    # A layered path stored as xyz, yz, z is visited only once.
    assert sum(k - 1 for k in [3, 2, 1]) == 3 > 2
    print("Stored lengths overcount: p=(1,2,0), layers=(3,2,1).")

    # Total rows cannot certify the marked component when the table is disconnected.
    assert [0, 0, 0] != [0, 1, 2]
    print("Disconnected: p=(0,2,1), anchor 0, readout 000, other cycle 12.")

    # First-return ranks can lose monotonicity. Two equal d rows
    # have increasing successors, but two targets with unequal letters
    # can choose the opposite order after a second step.
    p = (2, 3, 1, 0)
    assert p[0] < p[1] and p[p[0]] > p[p[1]]
    print("AA: p=(2,3,1,0), layers=(3,3,2,1), 2<3 becomes 1>0.")

    # Editing a deleted count code does not update its surviving prefix.
    def run4(chars):
        return chars[:4] + chars[:1] * chars[4] + chars[5:]

    x = b"AAAA\x03x"
    assert run4(x) == b"AAAAAAAx" and x[:3] + x[3:5] + x[5:] != run4(x)
    print("RLE1: live A+count still contains 03 even if the suffix alone was edited.")


if __name__ == "__main__":
    for k, limit in [(4, 4), (2, 5)]:
        case = 0
        w, rules = table(k)
        for n in range(1, limit + 1):
            for p in permutations(range(n)):
                for t in product(range(k + 1), repeat=n):
                    for pin in range(1 << n):
                        verify(p, t, pin, w, rules)
                        case += 1
        print("max layer", k, "max n", limit, "all masks", case)
    obstructions()
