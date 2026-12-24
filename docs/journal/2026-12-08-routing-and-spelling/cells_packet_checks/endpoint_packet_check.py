"""Maximal inline packets with valid member handles only at packet ends.

Every group owns a singly linked member list in image order. Concatenation and
suffix splits write only list boundaries. Interior member-to-header handles may
be stale. The two front bands are always packet ends, and popping refreshes the
new end before it can become a front. The verifier checks the scalar trace.
"""

from argparse import ArgumentParser
from collections import Counter
from itertools import product
from pathlib import Path

from cells_inline_packet_check import compare_trace, initial, join, rle1
from w16_proxy_overlay_check import BandList


class Packet:
    def __init__(self, word):
        self.word = word
        self.count = 0
        self.mass = 0
        self.first = -1
        self.last = -1
        self.prev = None
        self.next = None
        self.alive = True


def run(labels, widths, primary, partial=False, reference=None, verify=False):
    width = widths.copy()
    ids = list(range(len(width)))
    source = BandList(ids)
    owner = [None] * len(ids)
    previous = [-1] * len(ids)
    head, tail = Packet(None), Packet(None)
    head.next, tail.prev = tail, head
    counts = Counter()

    def link(left, packet):
        right = left.next
        left.next = packet
        packet.prev = left
        packet.next = right
        right.prev = packet
        packet.alive = True

    def unlink(packet):
        packet.prev.next = packet.next
        packet.next.prev = packet.prev
        packet.alive = False

    def refresh(packet):
        owner[packet.last] = packet
        counts["endpoint handle writes"] += 1

    def merge(left, right):
        assert left.next is right and left.word == right.word
        previous[right.first] = left.last
        left.last = right.last
        left.count += right.count
        left.mass += right.mass
        refresh(left)
        unlink(right)
        counts["merges"] += 1
        return left

    def coalesce(packet):
        if not packet.alive or not isinstance(packet.word, bytes):
            return packet
        if packet.prev.word == packet.word:
            packet = merge(packet.prev, packet)
        if packet.next.word == packet.word:
            packet = merge(packet, packet.next)
        return packet

    for band in sorted(ids, key=labels.__getitem__):
        word = -1 if band == primary else bytes([labels[band]])
        packet = tail.prev
        if packet.word != word:
            packet = Packet(word)
            link(tail.prev, packet)
        if packet.count:
            previous[band] = packet.last
        else:
            packet.first = band
        packet.last = band
        packet.count += 1
        packet.mass += width[band]
        refresh(packet)

    def pop(band, touched):
        packet = owner[band]
        assert packet.alive and packet.last == band
        packet.count -= 1
        packet.mass -= width[band]
        if packet.count:
            packet.last = previous[band]
            refresh(packet)
            return packet
        left = packet.prev
        touched.extend((left, packet.next))
        unlink(packet)
        return left

    def born(band, word, left):
        packet = Packet(word)
        packet.count = 1
        packet.mass = width[band]
        packet.first = packet.last = band
        previous[band] = -1
        refresh(packet)
        link(left, packet)
        return coalesce(packet)

    def verify_packets():
        seen = set()
        packet = head.next
        source_position = {}
        band = source.last
        position = 0
        while band >= 0:
            source_position[band] = position
            position += 1
            band = source.prev[band]
        while packet is not tail:
            assert packet.alive and packet.count > 0
            assert owner[packet.last] is packet
            assert not isinstance(packet.word, bytes) or packet.next.word != packet.word
            band = packet.last
            mass = 0
            position = -1
            for i in range(packet.count):
                assert band >= 0 and band not in seen
                assert source_position[band] > position
                position = source_position[band]
                seen.add(band)
                mass += width[band]
                if i:
                    # Any accidental lookup of a packet-interior handle fails
                    # on the next step, rather than silently reading an old
                    # but coincidentally still valid header.
                    owner[band] = None
                if i == packet.count - 1:
                    assert band == packet.first
                band = previous[band]
            assert band == -1 and mass == packet.mass
            packet = packet.next
        assert seen == set(source_position)

    logical = 0
    while True:
        winner = source.last
        winner_packet = owner[winner]
        packet = tail.prev
        loser = packet.last
        assert winner_packet.alive and winner_packet.last == winner
        if winner == loser:
            break
        assert winner_packet is not packet
        a, b = width[winner], width[loser]
        left_word, right_word = winner_packet.word, packet.word
        result = join(left_word, right_word, logical)
        touched = []
        count = packet.count if a > packet.mass else 0
        selected_mass = packet.mass if count else 0
        first_selected = packet.first if count else -1
        if partial and not count and a > b and packet.count >= 2 and isinstance(result, bytes):
            count = 1
            selected_mass = b
            first_selected = loser
            band = previous[loser]
            while band >= 0:
                counts["additional widths read for partial selection"] += 1
                if selected_mass + width[band] >= a:
                    break
                selected_mass += width[band]
                count += 1
                first_selected = band
                band = previous[band]
        if count >= 2 and isinstance(result, bytes):
            if count < packet.count:
                old = packet
                packet = Packet(right_word)
                packet.first = first_selected
                packet.last = old.last
                packet.count = count
                packet.mass = selected_mass
                old.last = previous[first_selected]
                old.count -= count
                old.mass -= selected_mass
                previous[first_selected] = -1
                refresh(old)
                refresh(packet)
                link(old, packet)
                counts["partial splits"] += 1
            if reference is not None:
                remaining = a
                band = packet.last
                for _ in range(count):
                    assert reference[0][logical] == (
                        winner,
                        band,
                        remaining,
                        width[band],
                        left_word,
                        right_word,
                    )
                    remaining -= width[band]
                    band = previous[band]
                    logical += 1
            else:
                logical += count
            width[winner] -= packet.mass
            winner_packet.mass -= packet.mass
            unlink(packet)
            link(winner_packet, packet)
            packet.word = result
            coalesce(packet)
            counts["batches"] += 1
            counts["eliminated"] += count - 1
            counts["max batch"] = max(counts["max batch"], count)
        else:
            if reference is not None:
                assert reference[0][logical] == (winner, loser, a, b, left_word, right_word)
            logical += 1
            if a > b:
                winner_packet.mass -= b
                width[winner] -= b
                pop(loser, touched)
                born(loser, result, winner_packet)
            elif b > a:
                packet.mass -= a
                width[loser] -= a
                source.remove(winner)
                source.insert_after(winner, loser)
                left = pop(winner, touched)
                born(winner, result, left)
            else:
                pop(loser, touched)
                source.remove(winner)
                source.replace(loser, winner)
                left = pop(winner, touched)
                born(winner, result, left)
        for old in touched:
            coalesce(old)
        if verify:
            verify_packets()
    if reference is not None:
        assert logical == len(reference[0])
        assert (winner, owner[winner].word) == reference[1:]
    counts["elementary cuts"] = logical
    return counts


def tests():
    count = 0
    for alphabet, maximum in ((2, 10), (3, 7)):
        for length in range(1, maximum + 1):
            for letters in product(range(alphabet), repeat=length):
                text = bytes(letters)
                if (text + text).find(text, 1) != length:
                    continue
                args = initial(text)
                reference = compare_trace(*args)
                for partial in (False, True):
                    run(*args, partial=partial, reference=reference, verify=True)
                    count += 1
    print(count, "endpoint-only packet/scalar comparisons", flush=True)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("paths", nargs="*")
    options = parser.parse_args()
    if options.check:
        tests()
    for path in options.paths:
        text = rle1(Path(path).read_bytes()[:200000])
        args = initial(text)
        reference = compare_trace(*args)
        for partial in (False, True):
            print(
                Path(path).name,
                "partial" if partial else "whole",
                dict(run(*args, partial=partial, reference=reference)),
                flush=True,
            )
