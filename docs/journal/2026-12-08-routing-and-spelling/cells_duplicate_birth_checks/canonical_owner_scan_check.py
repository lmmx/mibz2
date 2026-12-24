"""Check a sharing-aware in-place owner scan after exact W16 interning.

Needs w16_proxy_overlay_check.py and NumPy for the W16 tests and proxy data.
Rule IDs increase in topological order. Words at the physical seam keep the
original marker and are always retained. Only full-period blocks are modeled.
"""

from pathlib import Path
from itertools import product
import argparse

from w16_proxy_overlay_check import marked_grammar, rle1


def quotient(t, shared):
    _, _, raw, length, labels, marked = marked_grammar(t)
    mapping = []
    arena = {}
    rules = []
    sizes = []
    keys = {}
    for x, ab in enumerate(raw):
        if ab is None or (not marked[x] and length[x] <= 16):
            data = bytes([labels[x]]) if ab is None else b"".join(arena[mapping[c]] for c in ab)
            assert data and len(data) <= 16
            # Literal key is a byte string. With no interning its raw offset
            # has the same spelling and the same logical reference cost.
            leaf = (data, False) if (shared or ab is None) else (data, x)
            arena[leaf] = data
            mapping.append(leaf)
            continue
        a, b = (mapping[c] for c in ab)
        if shared and not marked[x] and (a, b) in keys:
            mapping.append(keys[a, b])
            continue
        j = len(rules)
        if shared and not marked[x]:
            keys[a, b] = j
        rules.append((a, b))
        sizes.append(length[x])
        mapping.append(j)
    root = len(raw) - 1
    x = root
    offset = 0
    while raw[x]:
        a, b = raw[x]
        if marked[a]:
            x = a
        else:
            offset += length[a]
            x = b
    return rules, sizes, arena, (-offset - 1) % len(t)


def owner_scan(t, model, old=False):
    rules, sizes, arena, root_pos = model
    g = len(rules)
    mem = list(rules)
    pos = [None] * g
    pos[-1] = root_pos
    n = len(t)
    out = [None] * n
    tail = g
    assigned = 1
    arena_slots = arena_bytes = 0
    later = (None, None)
    two = 0
    for j in reversed(range(g)):
        a, b = mem[j]
        q = pos[j]
        if q is None:
            return False, g - tail, two
        right = (q + (sizes[a] if isinstance(a, int) else len(arena[a]))) % n
        saved = 0
        for k, (c, dst) in enumerate(((a, q), (b, right))):
            if not isinstance(c, int):
                data = arena[c]
                arena_slots += 1
                arena_bytes += len(data)
                assert dst + len(data) <= n
                out[dst : dst + len(data)] = data
            elif (old and later[k] == c) or (not old and pos[c] is not None):
                if tail <= j:
                    return False, g - tail, two
                tail -= 1
                mem[tail] = (c, dst)
                saved += 1
            else:
                assigned += 1
                pos[c] = dst
        if not old:
            scanned = g - j
            frontier = assigned - scanned
            assert g - tail == scanned + 1 - frontier - arena_slots
            assert tail >= j and (j == 0 or frontier >= 1)
        later = (a, b)
        two += saved == 2
    for c, dst in mem[tail:]:
        src = pos[c]
        if src is None:
            return False, g - tail, two
        length = sizes[c]
        if src + length > n or dst + length > n:
            return False, g - tail, two
        assert src + length <= dst or dst + length <= src or old
        out[dst : dst + length] = out[src : src + length]
    return out == list(t), g - tail, two


def price(t):
    print(
        "encoded",
        len(t),
        "shared? g arena-dispatches cmds cmd-bytes double-command-parents old-writer-correct",
    )
    for shared in [False, True]:
        model = quotient(t, shared)
        full, cmds, two = owner_scan(t, model)
        assert full
        old, _, _ = owner_scan(t, model, True)
        if not shared:
            assert old
        rules, _, arena, _ = model
        refs = [arena[c] for ab in rules for c in ab if not isinstance(c, int)]
        print(shared, len(rules), len(refs), cmds, len(t) - sum(map(len, refs)), two, old)


def random_dags():
    from random import Random

    rng = Random(67319)
    done = 0
    twos = 0
    for _ in range(3000):
        # Build an acyclic binary grammar, then restrict to the root's closure.
        # Raw nonterminal names are integers; terminal names are byte strings.
        choices = [b"a", b"b", b"c"]
        raw = []
        for j in range(rng.randint(2, 22)):
            raw.append((rng.choice(choices), rng.choice(choices)))
            choices.append(j)
        reached = set()
        pending = [len(raw) - 1]
        while pending:
            j = pending.pop()
            if j in reached:
                continue
            reached.add(j)
            pending.extend(v for v in raw[j] if isinstance(v, int))
        names = {}
        rules = []
        sizes = []
        words = []
        for j in sorted(reached):
            a, b = ab = tuple(names[x] if isinstance(x, int) else x for x in raw[j])
            v = (words[a] if isinstance(a, int) else a) + (words[b] if isinstance(b, int) else b)
            names[j] = len(rules)
            rules.append(ab)
            sizes.append(len(v))
            words.append(v)
        arena = {k: k for k in (b"a", b"b", b"c")}
        ok, _, two = owner_scan(words[-1], (rules, sizes, arena, 0))
        assert ok
        done += 1
        twos += two
    print(done, "general reachable binary DAGs;", twos, "double-command parents")


def check():
    count = 0
    for s, m in ((2, 10), (3, 6)):
        for n in range(2, m + 1):
            for seq in product(range(s), repeat=n):
                t = bytes(seq)
                if (t + t).find(t, 1) != n:
                    continue
                for share in (False, True):
                    model = quotient(t, share)
                    assert owner_scan(t, model)[0]
                count += 1
    for m in (24, 72, 216, 648):
        t = (b"abcdefghijklmnopq" * m + b"1") * 2 + b"z"
        assert owner_scan(t, quotient(t, True))[0]
    print(count, "primitive short blocks, 4 long blocks")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("paths", nargs="*")
    args = ap.parse_args()
    if args.check:
        check()
        random_dags()
    for p in args.paths:
        print(p)
        price(rle1(Path(p).read_bytes()[:200000]))
