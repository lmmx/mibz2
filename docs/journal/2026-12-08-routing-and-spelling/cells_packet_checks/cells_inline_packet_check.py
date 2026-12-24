"""Check bounded equal-word packets against marked right-end scalar induction.

Each unmarked product of at most sixteen bytes is inline. Every other product
keeps a private logical identity. Verification expands a bulk operation into
its elementary cuts outside the measured algorithm.
"""

from __future__ import annotations

import argparse
from collections import Counter, deque
from itertools import product
from pathlib import Path
from random import Random

import numpy as np

from w16_proxy_overlay_check import BandList, marked_grammar, rle1, sa_doubling


def initial(text):
    ranks = sa_doubling(text, True)
    primary = int(np.nonzero(ranks == 0)[0][0])
    last = np.frombuffer(text, np.uint8)[(ranks - 1) % len(text)]
    boundaries = (1 + np.nonzero(last[1:] != last[:-1])[0]).tolist()
    cuts = sorted({0, len(text), primary, primary + 1, *boundaries})
    return last[cuts[:-1]].tolist(), np.diff(cuts).tolist(), cuts.index(primary)


def join(left, right, step):
    if isinstance(left, bytes) and isinstance(right, bytes) and len(left) + len(right) <= 16:
        return left + right
    return step


def compare_trace(labels, widths, primary):
    width = widths.copy()
    ids = list(range(len(width)))
    source = BandList(ids)
    image = BandList(sorted(ids, key=labels.__getitem__))
    words = [bytes([byte]) for byte in labels]
    words[primary] = -1
    trace = []
    while source.last != image.last:
        x, v = source.last, image.last
        a, b = width[x], width[v]
        word = join(words[x], words[v], len(trace))
        trace.append((x, v, a, b, words[x], words[v]))
        if a > b:
            width[x] -= b
            image.remove(v)
            image.insert_after(v, x)
            words[v] = word
        elif b > a:
            width[v] -= a
            source.remove(x)
            source.insert_after(x, v)
            words[x] = word
        else:
            image.remove(v)
            source.remove(x)
            source.replace(v, x)
            words[x] = word
    return trace, source.last, words[source.last]


class Packet:
    def __init__(self, word):
        self.word = word
        self.mass = 0
        self.members = deque()
        self.prev = None
        self.next = None


def link_after(left, packet):
    right = left.next
    packet.prev, packet.next = left, right
    left.next, right.prev = packet, packet


def unlink(packet):
    packet.prev.next = packet.next
    packet.next.prev = packet.prev


def run(labels, widths, primary, cap, minimum, reference=None, verify_packets=False):
    if not 2 <= minimum <= cap:
        raise ValueError("expected 2 <= minimum <= cap")
    width = widths.copy()
    ids = list(range(len(width)))
    source = BandList(ids)
    head, tail = Packet(None), Packet(None)
    head.next, tail.prev = tail, head
    owner = [None] * len(ids)
    for band in sorted(ids, key=labels.__getitem__):
        word = -1 if band == primary else bytes([labels[band]])
        packet = tail.prev
        if packet.word != word or len(packet.members) == cap:
            packet = Packet(word)
            link_after(tail.prev, packet)
        packet.members.append(band)
        packet.mass += width[band]
        owner[band] = packet

    def remove_last(band):
        packet = owner[band]
        assert packet.members[-1] == band
        packet.mass -= width[band]
        packet.members.pop()
        if packet.members:
            return packet
        before = packet.prev
        unlink(packet)
        return before

    def insert_birth(band, word, before):
        after = before.next
        if not (isinstance(word, bytes) and after.word == word and len(after.members) < cap):
            after = Packet(word)
            link_after(before, after)
        after.members.appendleft(band)
        after.mass += width[band]
        owner[band] = after

    logical = 0
    counts = Counter()
    while True:
        winner = source.last
        winner_packet = owner[winner]
        packet = tail.prev
        loser = packet.members[-1]
        if loser == winner:
            break
        assert winner_packet.members[-1] == winner and winner_packet is not packet
        winner_width, loser_width = width[winner], width[loser]
        left, right = winner_packet.word, packet.word
        word = join(left, right, logical)
        if (
            len(packet.members) >= minimum
            and winner_width > packet.mass
            and isinstance(word, bytes)
        ):
            size = len(packet.members)
            if reference is not None:
                remaining = winner_width
                for member in reversed(packet.members):
                    assert reference[0][logical] == (
                        winner,
                        member,
                        remaining,
                        width[member],
                        left,
                        right,
                    )
                    remaining -= width[member]
                    logical += 1
            else:
                logical += size
            winner_packet.mass -= packet.mass
            width[winner] -= packet.mass
            unlink(packet)
            link_after(winner_packet, packet)
            packet.word = word
            counts["batches"] += 1
            counts["eliminated"] += size - 1
            if size >= 8:
                counts["eliminated in packets >=8"] += size - 1
            counts["max packet"] = max(counts["max packet"], size)
        else:
            if reference is not None:
                assert reference[0][logical] == (
                    winner,
                    loser,
                    winner_width,
                    loser_width,
                    left,
                    right,
                )
            logical += 1
            if winner_width > loser_width:
                winner_packet.mass -= loser_width
                width[winner] -= loser_width
                remove_last(loser)
                insert_birth(loser, word, winner_packet)
            elif loser_width > winner_width:
                packet.mass -= winner_width
                width[loser] -= winner_width
                source.remove(winner)
                source.insert_after(winner, loser)
                before = remove_last(winner)
                insert_birth(winner, word, before)
            else:
                remove_last(loser)
                source.remove(winner)
                source.replace(loser, winner)
                before = remove_last(winner)
                insert_birth(winner, word, before)
        if verify_packets:
            here = head.next
            while here is not tail:
                assert 0 < len(here.members) <= cap
                assert here.mass == sum(width[member] for member in here.members)
                assert all(owner[member] is here for member in here.members)
                here = here.next
    if reference is not None:
        trace, final_band, final_word = reference
        assert logical == len(trace)
        assert (winner, winner_packet.word) == (final_band, final_word)
    counts["elementary"] = logical
    return counts


def check_word_oracle(text, reference):
    labels, widths, primary = initial(text)
    _, _, rules, sizes, raw_labels, marks = marked_grammar(text)
    assert labels == raw_labels
    words = [bytes([byte]) for byte in labels]
    words[primary] = -1
    trace = reference[0]
    for step, row in enumerate(trace):
        left, right = rules[len(labels) + step]
        assert (words[left], words[right]) == row[4:]
        value = join(words[left], words[right], step)
        if isinstance(value, bytes):
            assert sizes[len(labels) + step] == len(value)
            assert not marks[len(labels) + step]
        words.append(value)
    assert words[-1] == reference[2]


def tests():
    comparisons = 0
    for alphabet, maximum in ((2, 9), (3, 6)):
        for length in range(1, maximum + 1):
            for letters in product(range(alphabet), repeat=length):
                text = bytes(letters)
                if (text + text).find(text, 1) != length:
                    continue
                args = initial(text)
                reference = compare_trace(*args)
                check_word_oracle(text, reference)
                for cap in (2, 4, 8):
                    run(*args, cap, 2, reference, True)
                    comparisons += 1
    print(comparisons, "packet/scalar comparisons", flush=True)
    rng = Random(421)
    for trial in range(400):
        motif = bytes(rng.randrange(5) for _ in range(rng.randint(8, 37)))
        text = motif * rng.randint(3, 24) + bytes([8])
        args = initial(text)
        reference = compare_trace(*args)
        check_word_oracle(text, reference)
        run(*args, 8, 2, reference, True)
    print("400 seeded long-word grammar and trace comparisons", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("paths", nargs="*")
    args = parser.parse_args()
    if args.check:
        tests()
    for path in args.paths:
        text = rle1(Path(path).read_bytes()[:200000])
        initials = initial(text)
        reference = compare_trace(*initials)
        print(path, len(text), flush=True)
        for cap, minimum in ((4, 2), (8, 2), (8, 8), (16, 2), (16, 8), (32, 8), (64, 8)):
            counts = run(*initials, cap, minimum, reference)
            print(" cap", cap, "min", minimum, dict(counts), flush=True)
