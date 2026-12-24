"""Execute maximal inline image groups, pricing explicit membership relabels.

The oracle trace checks all elementary cuts represented by a bulk move.
The whole-group arm batches an entire group only. The partial arm scans its
widths and selects a fitting suffix. This deliberately simple implementation
charges member relabelling at splits and merges. endpoint_packet_check.py
uses boundary handles to remove those member updates.
"""

from argparse import ArgumentParser
from collections import Counter, deque
from pathlib import Path
from itertools import product
from cells_inline_packet_check import initial, compare_trace, join, rle1
from w16_proxy_overlay_check import BandList


class Group:
    def __init__(self, word):
        self.word = word
        self.members = deque()
        self.mass = 0
        self.prev = self.next = None
        self.alive = True


def maximal(labels, widths, primary, reference=None, verify=False, partial=False):
    width = widths.copy()
    ids = list(range(len(width)))
    sources = BandList(ids)
    head, tail = Group(None), Group(None)
    head.next, tail.prev = tail, head
    owner = [None] * len(ids)
    count = Counter()

    def link(left, group):
        right = left.next
        left.next = group
        group.prev = left
        group.next = right
        right.prev = group

    def unlink(group):
        group.prev.next = group.next
        group.next.prev = group.prev
        group.alive = False

    def merge(left, right):
        assert left.next is right and left.word == right.word
        count["merges"] += 1
        moved = min(len(left.members), len(right.members))
        count["members relabelled by merges"] += moved
        if len(left.members) >= len(right.members):
            for band in right.members:
                owner[band] = left
            left.members.extend(right.members)
            left.mass += right.mass
            unlink(right)
            return left
        for band in left.members:
            owner[band] = right
        right.members.extendleft(reversed(left.members))
        right.mass += left.mass
        unlink(left)
        return right

    def coalesce(group):
        if not group.alive or not isinstance(group.word, bytes):
            return group
        if group.prev.word == group.word:
            group = merge(group.prev, group)
        if group.next.word == group.word:
            group = merge(group, group.next)
        return group

    for band in sorted(ids, key=labels.__getitem__):
        word = -1 if band == primary else bytes([labels[band]])
        packet = tail.prev
        if packet.word != word:
            packet = Group(word)
            link(tail.prev, packet)
        owner[band] = packet
        packet.members.append(band)
        packet.mass += width[band]

    def pop(band, touched):
        packet = owner[band]
        assert packet.members[-1] == band
        packet.members.pop()
        packet.mass -= width[band]
        if packet.members:
            return packet
        left = packet.prev
        touched.extend((left, packet.next))
        unlink(packet)
        return left

    def born(band, word, left):
        packet = Group(word)
        packet.members.append(band)
        packet.mass = width[band]
        owner[band] = packet
        link(left, packet)
        return coalesce(packet)

    logical = 0
    while True:
        x = sources.last
        px = owner[x]
        group = tail.prev
        v = group.members[-1]
        if x == v:
            break
        assert px.members[-1] == x and px is not group
        a, b = width[x], width[v]
        u, h = px.word, group.word
        word = join(u, h, logical)
        touched = []
        k = len(group.members) if a > group.mass else 0
        selected_mass = group.mass if k else 0
        if partial and not k and isinstance(word, bytes):
            for band in reversed(group.members):
                count["width probes for partial suffix"] += 1
                if selected_mass + width[band] >= a:
                    break
                selected_mass += width[band]
                k += 1
        if k >= 2 and isinstance(word, bytes):
            if k < len(group.members):
                old_group = group
                group = Group(h)
                for _ in range(k):
                    band = old_group.members.pop()
                    group.members.appendleft(band)
                    owner[band] = group
                group.mass = selected_mass
                old_group.mass -= selected_mass
                count["members relabelled by splits"] += k
                link(tail.prev, group)
            if reference is not None:
                remaining = a
                for band in reversed(group.members):
                    assert reference[0][logical] == (x, band, remaining, width[band], u, h)
                    remaining -= width[band]
                    logical += 1
            else:
                logical += k
            width[x] -= group.mass
            px.mass -= group.mass
            unlink(group)
            group.alive = True
            link(px, group)
            group.word = word
            coalesce(group)
            count["batches"] += 1
            count["eliminated"] += k - 1
            count["max batch"] = max(count["max batch"], k)
        else:
            if reference is not None:
                assert reference[0][logical] == (x, v, a, b, u, h)
            logical += 1
            if a > b:
                px.mass -= b
                width[x] -= b
                pop(v, touched)
                born(v, word, px)
            elif b > a:
                group.mass -= a
                width[v] -= a
                sources.remove(x)
                sources.insert_after(x, v)
                left = pop(x, touched)
                born(x, word, left)
            else:
                pop(v, touched)
                sources.remove(x)
                sources.replace(v, x)
                left = pop(x, touched)
                born(x, word, left)
        for old in touched:
            coalesce(old)
        if verify:
            group = head.next
            while group is not tail:
                assert group.alive and group.members
                assert group.mass == sum(width[i] for i in group.members)
                assert all(owner[i] is group for i in group.members)
                assert not isinstance(group.word, bytes) or group.next.word != group.word
                group = group.next
    if reference is not None:
        assert logical == len(reference[0])
        assert (x, owner[x].word) == reference[1:]
    count["elementary cuts"] = logical
    return count


def tests():
    cases = 0
    for alphabet, cap in ((2, 10), (3, 7)):
        for n in range(1, cap + 1):
            for word in product(range(alphabet), repeat=n):
                text = bytes(word)
                if (text + text).find(text, 1) != n:
                    continue
                args = initial(text)
                reference = compare_trace(*args)
                for partial in (False, True):
                    maximal(*args, reference, True, partial)
                    cases += 1
    print(cases, "primitive maximal-group/scalar comparisons", flush=True)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("paths", nargs="*")
    args = parser.parse_args()
    if args.check:
        tests()
    for path in args.paths:
        text = rle1(Path(path).read_bytes()[:200000])
        params = initial(text)
        reference = compare_trace(*params)
        for partial in (False, True):
            print(
                Path(path).name,
                "partial" if partial else "whole",
                dict(maximal(*params, reference, partial=partial)),
                flush=True,
            )
