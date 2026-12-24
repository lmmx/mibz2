"""Marked W16 phase records with the one-scan owner writer.

Checks the stored records and every deferred command against the original
binary descriptor rule. A strict long winner's command destination overwrites
the processed loser slot. Singleton ties and marked cuts remain separate.
Use --check for primitive small texts or pass raw proxy paths.
"""

from __future__ import annotations

import argparse
from collections import Counter
from dataclasses import dataclass, field
from itertools import product
from pathlib import Path
from random import Random

from phase_reference import compare_trace, initial
from phase_reference import marked_grammar, rle1

Word = int | bytes


@dataclass
class Phase:
    side: str
    winner: Word
    base: int
    entries: list[Word] = field(default_factory=list)


def compile_phases(text):
    _, _, rules, lengths, labels, marked = marked_grammar(text)
    steps, _, _ = compare_trace(*initial(text))
    physical = [bytes([b]) for b in labels]
    sizes = []
    binary = []
    phases = []
    previous_key = None
    group = None
    for birth, (source, image, a, b, _, _) in enumerate(steps):
        raw = len(labels) + birth
        left_raw, right_raw = rules[raw]
        left, right = physical[left_raw], physical[right_raw]
        side = "left" if a > b else "right" if a < b else "tie"
        if side == "tie" or marked[raw]:
            key = ("single", birth)
        else:
            key = (side, source if side == "left" else image)
        if key != previous_key:
            group = None
        previous_key = key
        if lengths[raw] <= 16 and not marked[raw]:
            physical.append(left + right)
            continue
        winner, loser = (right, left) if side == "right" else (left, right)
        if group is None:
            group = Phase(side, winner, len(sizes))
            phases.append(group)
        assert group.side == side and group.winner == winner
        group.entries.append(loser)
        binary.append((left, right))
        physical.append(len(sizes))
        sizes.append(lengths[raw])
    root = len(rules) - 1
    offset = 0
    while rules[root]:
        a, b = rules[root]
        if marked[a]:
            root = a
        else:
            offset += lengths[a]
            root = b
    return phases, binary, sizes, (-offset - 1) % len(text)


def emit(text):
    phases, binary, sizes, start = compile_phases(text)
    g = len(binary)
    counts = Counter(retained=g)
    if not g:
        assert len(text) == 1
        return counts
    pos = [None] * g
    pos[-1] = start
    out = bytearray(len(text))
    later = (None, None)
    commands = []

    def length(word):
        return sizes[word] if isinstance(word, int) else len(word)

    def own(word, dest):
        if isinstance(word, int):
            assert pos[word] is None
            pos[word] = dest
        else:
            assert dest + len(word) <= len(out)
            out[dest : dest + len(word)] = word

    for group in reversed(phases):
        size = len(group.entries)
        if size >= 2:
            counts["multi-entry headers"] += 1
            counts["retained entries in those headers"] += size
            counts["winner descriptors saved"] += size - 1
        for i in reversed(range(size)):
            loser = group.entries[i]
            winner = group.winner
            left, right = (loser, winner) if group.side == "right" else (winner, loser)
            j = group.base + i
            assert binary[j] == (left, right)
            left_pos = pos[j]
            assert left_pos is not None
            right_pos = (left_pos + length(left)) % len(out)
            if group.side == "right":
                winner_pos, loser_pos = right_pos, left_pos
            else:
                winner_pos, loser_pos = left_pos, right_pos
            reference = [
                (child, dest)
                for side, (child, dest) in enumerate(((left, left_pos), (right, right_pos)))
                if isinstance(child, int) and child == later[side]
            ]
            own(loser, loser_pos)
            if group.side != "tie" and isinstance(winner, int):
                assert reference == [(winner, winner_pos)]
                commands.append((winner, winner_pos))
                group.entries[i] = winner_pos
            else:
                assert not reference
                own(winner, winner_pos)
            later = (left, right)

    for group in phases:
        if group.side != "tie" and isinstance(group.winner, int):
            counts["command phases"] += 1
            for dest in group.entries:
                winner, src = group.winner, pos[group.winner]
                assert commands.pop() == (winner, dest)
                size = sizes[winner]
                assert 0 <= src <= len(out) - size and 0 <= dest <= len(out) - size
                assert src + size <= dest or dest + size <= src
                out[dest : dest + size] = out[src : src + size]
                counts["commands"] += 1
    assert not commands and out == text
    return counts


def tests():
    count = 0
    for alphabet, cap in ((2, 10), (3, 6)):
        for size in range(1, cap + 1):
            for letters in product(range(alphabet), repeat=size):
                text = bytes(letters)
                if (text + text).find(text, 1) == size:
                    emit(text)
                    count += 1
    random = Random(421)
    trials = 0
    for i in range(400):
        motif = bytes(random.randrange(5) for _ in range(random.randint(8, 37)))
        text = motif * random.randint(3, 24) + bytes([8])
        emit(text)
        trials += 1
    print(count, "small and", trials, "repetitive marked phase-writer replays")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("paths", nargs="*")
    options = parser.parse_args()
    if options.check:
        tests()
    for path in options.paths:
        text = rle1(Path(path).read_bytes()[:200000])
        print(path, dict(emit(text)), flush=True)
