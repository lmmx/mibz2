"""Finite adjacent-chunk oracle; run with python3 (assertions enabled).

Negative links are complemented owner vertices, non-negative links are chunk
IDs. Contents are small Python lists in physical order. Only the reference
has the whole permutation. No opposite-vertex entry exists in the builder.
"""

from collections import Counter
from dataclasses import dataclass
from itertools import permutations

from finite import one_cycle


@dataclass
class Chunk:
    prev: int
    next: int
    codes: list
    weight: int


class Builder:
    def __init__(self, m, cuts, cap, coverage):
        self.cap = cap
        self.sink = {a: m + k for k, a in enumerate(cuts)}
        self.cid = [None] * (m + len(cuts))
        self.chunks = {}
        self.free = []
        self.coverage = coverage
        self.stop = False

    def new(self, prev, nex, code, weight):
        c = self.free.pop() if self.free else len(self.chunks)
        assert c not in self.chunks
        self.chunks[c] = Chunk(prev, nex, [code], weight)
        return c

    def join(self, u, dst, code, weight):
        v = self.sink.get(dst, dst)
        x, y = self.cid[u], self.cid[v]
        if u == v or (x is not None and x == y):
            self.stop = True
            return
        if x is None:
            if y is None:
                self.cid[u] = self.cid[v] = self.new(~u, ~v, code, weight)
            else:
                right = self.chunks[y]
                assert right.prev == ~v
                if len(right.codes) < self.cap:
                    right.codes.insert(0, code)
                    right.weight += weight
                    right.prev = ~u
                    self.cid[u] = y
                else:
                    right.prev = self.new(~u, y, code, weight)
                    self.cid[u] = right.prev
            return

        left = self.chunks[x]
        assert left.next == ~u
        if len(left.codes) < self.cap:
            left.codes.append(code)
            left.weight += weight
        else:
            left.next = self.new(x, ~u, code, weight)
            x = left.next
            left = self.chunks[x]
        if y is None:
            left.next = ~v
            self.cid[v] = x
            return

        right = self.chunks[y]
        assert right.prev == ~v
        if len(left.codes) + len(right.codes) > self.cap:
            left.next, right.prev = y, x
            return

        if len(left.codes) <= len(right.codes):
            right.codes[:0] = left.codes
            right.weight += left.weight
            replacement = left.prev
            right.prev = replacement
            if replacement < 0:
                self.cid[~replacement] = y
                self.coverage["repair_head_owner"] += 1
            else:
                self.chunks[replacement].next = y
                self.coverage["repair_prev_neighbor"] += 1
            dead = x
        else:
            left.codes += right.codes
            left.weight += right.weight
            replacement = right.next
            left.next = replacement
            if replacement < 0:
                self.cid[~replacement] = x
                self.coverage["repair_tail_owner"] += 1
            else:
                self.chunks[replacement].prev = x
                self.coverage["repair_next_neighbor"] += 1
            dead = y
        del self.chunks[dead]
        self.free.append(dead)

    def inspect(self, head, m, lengths):
        """Visit at most m chunks, checking physical order and weight."""
        live = self.chunks
        c = self.cid[head]
        before = ~head
        codes = []
        groups = []
        prev_size = 0
        for _ in range(m):
            part = live[c]
            assert part.prev == before
            assert 0 < len(part.codes) <= self.cap
            assert not prev_size or prev_size + len(part.codes) > self.cap
            assert part.weight == sum(lengths[z] for z in part.codes)
            codes.extend(part.codes)
            groups.append(c)
            if part.next < 0:
                tail = ~part.next
                assert self.cid[tail] == c
                return tail, codes, groups
            prev_size = len(part.codes)
            before, c = c, part.next
        raise AssertionError("reachable list did not terminate within m chunks")


def trial(p, ordered_sources, mask, cap, counts):
    m = len(p)
    pred = [p.index(v) for v in range(m)]
    anchors = [u for u in range(m) if mask & (1 << u)]
    length = [1 + (u * 31 + p[u] * 17) % 270 for u in range(m)]
    f = [None] * m
    builder = Builder(m, anchors, cap, counts)
    for u in ordered_sources:
        v = p[u]
        f[u] = (v, u)  # always commit the exact forward word, including on stop
        if builder.stop:
            continue
        builder.join(u, v, u, length[u])
        if builder.stop:
            continue
        for head in range(m):
            if f[head] is None or (head not in builder.sink and f[pred[head]] is not None):
                continue
            # Oracle: only the verifier finds the far endpoint by chasing.
            wanted = []
            pos = head
            while f[pos] is not None:
                assert len(wanted) < m
                wanted.append(pos)
                pos = p[pos]
                if pos in builder.sink:
                    pos = builder.sink[pos]
                    break
            tail, spelled, _ = builder.inspect(head, m, length)
            assert tail == pos and spelled == wanted

    assert f == [(v, u) for u, v in enumerate(p)]
    if builder.stop:
        return "local_closure"
    # Bounded preflight only; no externally visible bytes have been emitted.
    root = anchors[0]
    scanned = []
    seen_roots = set()
    seen_groups = set()
    for _ in anchors:
        if root in seen_roots:
            return "root_coverage"
        seen_roots.add(root)
        sink, codes, groups = builder.inspect(root, m, length)
        assert sink >= m
        assert not seen_groups.intersection(groups)
        seen_groups.update(groups)
        scanned += codes
        root = anchors[sink - m]

    if len(scanned) != m or len(seen_groups) != len(builder.chunks):
        return "unvisited_cycle"
    assert root == anchors[0]
    v = root
    for code in scanned:
        assert v == code
        v = f[v][0]
    assert v == root and len(set(scanned)) == m
    return "accepted"


def main():
    for cap in (1, 2, 3):
        counts = Counter()
        for m in range(1, 6):
            for p in permutations(range(m)):
                single = one_cycle(p)
                if m == 5 and not single:
                    continue
                for order in permutations(range(m)):
                    for mask in range(1, 1 << m):
                        reason = trial(p, order, mask, cap, counts)
                        assert (reason == "accepted") == single
                        counts[reason] += 1
        for key, count in sorted(counts.items()):
            print(cap, key, count)

    counts = Counter()
    # Fixed witnesses found on a synthetic 11-cycle. A head-owner repair
    # needs capacity >=4: the left chunk already holds >=2 codes after append
    # and the tie-to-right rule requires at least as many in the right.
    p = tuple(range(1, 11)) + (0,)
    for cap, order in [
        (2, [2, 9, 8, 10, 7, 6, 0, 5, 1, 3, 4]),
        (3, [0, 3, 4, 5, 6, 10, 8, 2, 9, 1, 7]),
        (4, [3, 6, 9, 0, 2, 8, 7, 5, 10, 4, 1]),
    ]:
        assert trial(p, order, 1, cap, counts) == "accepted"
    assert all(
        counts[k]
        for k in (
            "repair_head_owner",
            "repair_tail_owner",
            "repair_prev_neighbor",
            "repair_next_neighbor",
        )
    )
    print("long_paths", dict(sorted(counts.items())))
    # A split singleton plus a separate unanchored cycle in three chunks.
    p = (0, 2, 3, 1)
    reason = trial(p, (0, 1, 2, 3), 1, 1, Counter())
    assert reason == "unvisited_cycle"
    print("multi_chunk_closure", p, reason)


if __name__ == "__main__":
    main()
