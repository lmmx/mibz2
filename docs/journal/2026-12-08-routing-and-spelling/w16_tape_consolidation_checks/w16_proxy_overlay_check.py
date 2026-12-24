"""Compare the marked W16 first-open tape with ordinary radius-one overlays.

Python 3, NumPy. Example: python w16_proxy_overlay_check.py path/to/raw-file
Takes the first 200,000 raw bytes, prices encoded output in physical order, and
assumes one primitive bzip2 block. Pass --encoded for an already encoded block.
The program models W16 on all inputs, even if production would decline them.
It does not time the shipped owner writer or account for packing literal bytes.
Raw input runs above 254 bytes are refused to avoid packetization ambiguity.
"""

from bisect import bisect_left, bisect_right
from itertools import groupby
from pathlib import Path
import argparse
import numpy as np


def rle1(data):
    out = bytearray()
    for byte, run in groupby(data):
        count = sum((1 for _ in run))
        if count > 254:
            raise ValueError("pass --encoded for input with long runs")
        if count >= 4:
            out.extend([byte] * 4)
            out.append(count - 4)
        else:
            out.extend([byte] * count)
    return bytes(out)


class BandList:
    def __init__(self, order):
        self.prev, self.next = ([-1] * len(order), [-1] * len(order))
        for a, b in zip(order, order[1:]):
            self.next[a], self.prev[b] = (b, a)
        self.last = order[-1]

    def remove(self, band):
        left, right = (self.prev[band], self.next[band])
        if left >= 0:
            self.next[left] = right
        if right >= 0:
            self.prev[right] = left
        else:
            self.last = left

    def insert_after(self, band, anchor):
        right = self.next[anchor]
        self.prev[band], self.next[band], self.next[anchor] = (anchor, right, band)
        if right >= 0:
            self.prev[right] = band
        else:
            self.last = band

    def replace(self, old, new):
        a, b = (self.prev[old], self.next[old])
        self.prev[new], self.next[new] = (a, b)
        if a >= 0:
            self.next[a] = new
        if b >= 0:
            self.prev[b] = new
        else:
            self.last = new


def sa_doubling(t, cyclic):
    a = np.frombuffer(t, dtype=np.uint8).astype(np.int64)
    n = len(a)
    rank = a.copy()
    k = 1
    while True:
        if cyclic:
            second = rank[(np.arange(n) + k) % n]
        else:
            second = np.full(n, -1, dtype=np.int64)
            second[: n - k] = rank[k:] if k < n else second[:0]
        order = np.lexsort((second, rank))
        r1 = rank[order]
        r2 = second[order]
        diff = np.concatenate(([1], ((r1[1:] != r1[:-1]) | (r2[1:] != r2[:-1])).astype(np.int64)))
        new = np.empty(n, dtype=np.int64)
        new[order] = np.cumsum(diff) - 1
        rank = new
        if rank.max() == n - 1 or k >= n:
            return order
        k *= 2


def expand(roots, labels, rules):
    data = bytearray()
    stack = list(reversed(roots))
    while stack:
        v = stack.pop()
        if rules[v] is None:
            data.append(labels[v])
        else:
            a, b = rules[v]
            stack.extend([b, a])
    return bytes(data)


def marked_grammar(t):
    n = len(t)
    sa = sa_doubling(t, True)
    p = int(np.nonzero(sa == 0)[0][0])
    last = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    raw_starts = [0] + (np.nonzero(last[1:] != last[:-1])[0] + 1).tolist()
    starts = sorted(set(raw_starts + [p, p + 1]) - {n})
    labels = last[starts].tolist()
    r = len(labels)
    m = starts.index(p)
    width = np.diff(starts + [n]).tolist()
    top = BandList(sorted(range(r), key=labels.__getitem__))
    bot = BandList(list(range(r)))
    word = list(range(r))
    rules = [None] * r
    size = [1] * r
    mark = [i == m for i in range(r)]
    while top.last != bot.last:
        a, z = (top.last, bot.last)
        u, v = (word[z], word[a])
        j = len(rules)
        rules.append((u, v))
        size.append(size[u] + size[v])
        mark.append(mark[u] or mark[v])
        if width[a] > width[z]:
            width[a] -= width[z]
            word[z] = j
            bot.remove(z)
            bot.insert_after(z, a)
        elif width[a] < width[z]:
            width[z] -= width[a]
            word[a] = j
            top.remove(a)
            top.insert_after(a, z)
        else:
            top.remove(a)
            bot.remove(z)
            bot.replace(a, z)
            word[z] = j
    root = word[top.last]
    assert size[root] == n, "model requires a primitive block"
    z = root
    pos = 0
    forest = []
    while rules[z]:
        u, v = rules[z]
        if mark[u]:
            forest.append((pos + size[u], v))
            z = u
        else:
            forest.append((pos, u))
            pos += size[u]
            z = v
    anchor = (pos + 1) % n
    forest.append((pos, z))
    roots = [v for i, v in sorted([((p - anchor) % n, v) for p, v in forest])]
    assert expand(roots, labels, rules) == t
    return (len(raw_starts), roots, rules, size, labels, mark)


def tape(roots, rules, size, labels, threshold):
    first = {}
    stack = list(reversed(roots))
    pos = 0
    ev = []
    while stack:
        a = stack.pop()
        if size[a] <= threshold:
            ev.append((pos, size[a], "arena", a))
        elif a in first:
            ev.append((pos, size[a], "copy", first[a]))
        elif rules[a] is None:
            ev.append((pos, 1, "arena", a))
            first[a] = pos
        else:
            first[a] = pos
            u, v = rules[a]
            stack.extend([v, u])
            continue
        pos += size[a]
    return ev


def overlays(t):
    n = len(t)
    sa = sa_doubling(t, False).tolist()
    rank = [0] * n
    for r, p in enumerate(sa):
        rank[p] = r
    lcp = [0] * n
    h = 0
    for p, r in enumerate(rank):
        if r:
            j = sa[r - 1]
            while p + h < n and j + h < n and (t[p + h] == t[j + h]):
                h += 1
            lcp[r] = h
            h = max(0, h - 1)
        else:
            h = 0
    for L in (8, 16):
        i = 0
        ov = []
        while i < n:
            x = rank[i]
            best = 0
            for j, h in ([(sa[x - 1], lcp[x])] if x > 0 else []) + (
                [(sa[x + 1], lcp[x + 1])] if x < n - 1 else []
            ):
                if i > j:
                    best = max(best, min(h, i - j))
            if best < L:
                i += 1
            else:
                ov.append((i, i + best))
                i += best
        yield (L, ov)


def coal(events, packed):
    out = []
    for p, w, k, s in events:
        if out:
            P, W, K, S = out[-1]
            if P + W == p and K == k and (s == S + W or (k == "arena" and packed)):
                out[-1] = (P, W + w, K, S)
                continue
        out.append((p, w, k, s))
    return out


def best_subset(coalesced, overlays, n):
    """Each overlay kept meets the next at most once, at their shared end."""
    seams = [event[0] for event in coalesced] + [n]
    boundary_set = set(seams)
    take = skip = 0
    prior_end = -1
    for start, end in overlays:
        saved = bisect_left(seams, end) - bisect_right(seams, start)
        new = int(start not in boundary_set) + int(end not in boundary_set)
        reuse = int(start == prior_end and start not in boundary_set)
        take, skip = max(skip, take + reuse) + saved - new, max(skip, take)
        prior_end = end
    return len(coalesced) - max(skip, take)


def price(t):
    n = len(t)
    r, roots, rules, size, lab, marked = marked_grammar(t)
    nr = len(lab)
    arena = list(lab)
    offset = 512
    for j in range(nr, len(rules)):
        if size[j] <= 16 and (not marked[j]):
            arena.append(offset)
            offset += size[j]
        else:
            arena.append(None)
    ev = tape(roots, rules, size, lab, 16)
    chunks = {}
    check = bytearray()
    for pos, length, kind, source in ev:
        assert len(check) == pos
        if kind == "arena":
            if source not in chunks:
                chunks[source] = expand([source], lab, rules)
            check.extend(chunks[source])
        else:
            assert source + length <= pos
            check.extend(check[source : source + length])
    assert check == t
    ev = [(p, w, k, arena[s] if k == "arena" else s) for p, w, k, s in ev]
    bounds = [p for p, w, k, s in ev] + [n]
    print(
        f"n={n} r={r} raw W16 events={len(ev)} contiguous={len(coal(ev, False))} packed={len(coal(ev, True))}"
    )
    for L, ov in overlays(t):
        fr = []
        j = 0
        for p, w, k, s in ev:
            b = p + w
            x = p
            while j < len(ov) and ov[j][1] <= p:
                j += 1
            jj = j
            while x < b:
                if jj < len(ov) and ov[jj][0] <= x < ov[jj][1]:
                    x = min(b, ov[jj][1])
                    jj += 1
                    continue
                y = min(b, ov[jj][0]) if jj < len(ov) else b
                fr.append((x, y - x, k, s + x - p))
                x = y
        u = len({e for pair in ov for e in pair} - set(bounds))
        v = sum((bisect_left(bounds, en) - bisect_right(bounds, st) for st, en in ov))
        assert len(ev) + u - v == len(ov) + len(fr)
        print(
            f"L={L}: z={len(ov)} u={u} v={v} total={len(ov) + len(fr)} contiguous={len(coal(fr, False)) + len(ov)} packed={len(coal(fr, True)) + len(ov)} packed_best={best_subset(coal(ev, True), ov, n)} contiguous_best={best_subset(coal(ev, False), ov, n)}"
        )


def check_primitive(text):
    """Induce the explicit LF permutation after every suffix deletion.

    Compare the entire join trace against the band algorithm. Independently
    place the first-open events using the minimum address of each child of
    a first-open parent, the two-pass version of Cells' position recurrence.
    """
    n = len(text)
    sa = sorted(range(n), key=lambda p: text[p:] + text[:p])
    if any(
        (
            text[sa[j] :] + text[: sa[j]] == text[sa[j - 1] :] + text[: sa[j - 1]]
            for j in range(1, n)
        )
    ):
        return 0
    _, roots, rules, size, labels, marked = marked_grammar(text)
    primary = sa.index(0)
    last = [text[(p - 1) % n] for p in sa]
    ids = []
    for p, byte in enumerate(last):
        if not p or last[p - 1] != byte or p in (primary, primary + 1):
            name = ids[-1] + 1 if ids else 0
        ids.append(name)
    phi = [sa.index((p - 1) % n) for p in sa]
    direct = [None] * (max(ids) + 1)
    while len(ids) > 1:
        inverse = [0] * len(ids)
        for i, p in enumerate(phi):
            inverse[p] = i
        top_name = ids[-1]
        bottom_name = ids[inverse[-1]]
        assert top_name != bottom_name
        h = min(ids.count(top_name), ids.count(bottom_name))
        end = len(ids) - h
        new_ids, new_phi = ([], [])
        for i in range(end):
            j = phi[i]
            if j < end:
                new_ids.append(ids[i])
                new_phi.append(j)
            else:
                assert ids[j] == top_name and ids[i] == bottom_name
                new_ids.append(len(direct))
                new_phi.append(phi[j])
                assert phi[j] < end
        direct.append((top_name, bottom_name))
        ids, phi = (new_ids, new_phi)
    assert direct == rules and ids[0] == len(rules) - 1
    assert expand(roots, labels, rules) == text
    first = [n] * len(rules)
    places = []
    pos = 0
    for v in roots:
        places.append((pos, v))
        first[v] = min(first[v], pos)
        pos += size[v]
    owned_children = []
    for v in reversed(range(len(rules))):
        if first[v] == n or size[v] <= 16:
            continue
        a, b = rules[v]
        for p, child in [(first[v], a), (first[v] + size[a], b)]:
            first[child] = min(first[child], p)
            owned_children.append((p, child))
    events = []
    for p, v in places + owned_children:
        if size[v] <= 16:
            events.append((p, size[v], "arena", v))
        elif p != first[v]:
            events.append((p, size[v], "copy", first[v]))
    assert sorted(events) == tape(roots, rules, size, labels, 16)
    return 1


def self_check():
    from itertools import product
    from random import Random

    rng = Random(913285)
    population = [bytes(word) for n in range(1, 9) for word in product(range(2), repeat=n)]
    population += [bytes((rng.randrange(4) for _ in range(n))) for n in range(20, 101)]
    count = sum((check_primitive(t) for t in population))
    print(f"Direct row induction and independent writer agree on {count} primitive blocks.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--encoded", action="store_true")
    parser.add_argument("paths", nargs="*")
    args = parser.parse_args()
    if args.check:
        self_check()
    if not args.check and (not args.paths):
        price(b"abc" * 16 + b"dabc" * 8 + b"$")
    for path in args.paths:
        data = Path(path).read_bytes()[:200000]
        print(path)
        price(data if args.encoded else rle1(data))
