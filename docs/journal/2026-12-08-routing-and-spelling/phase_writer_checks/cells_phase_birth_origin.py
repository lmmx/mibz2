"""Classify semantic duplicates using canonical children, independently of storage policy."""

import argparse
from collections import Counter, defaultdict
from pathlib import Path
from itertools import product

from phase_reference import compare_trace, initial, rle1


def origins(text):
    trace, _, _ = compare_trace(*initial(text))
    names = {}
    physical_to_name = {-1: -1}
    sizes = {-1: 1}
    marks = {-1}
    last = None
    previous_pair = None
    local = set()
    phases_by_winner = defaultdict(set)
    counts = Counter()

    def canonical(word):
        if isinstance(word, bytes):
            return word
        return physical_to_name[word]

    def size(word):
        if isinstance(word, bytes):
            return len(word)
        return sizes[word]

    for step, (source, image, a, b, left, right) in enumerate(trace):
        marked = left in marks or right in marks
        strict = a != b and not marked
        winner = (True, source) if a > b else (False, image)
        if last != winner or not strict:
            local.clear()
            previous_pair = None
        last = winner if strict else None
        width = sizes[step] = size(left) + size(right)
        if marked:
            marks.add(step)
            physical_to_name[step] = ("marked", step)
            continue
        pair = canonical(left), canonical(right)
        category = "first"
        if pair in names:
            category = "within phase" if pair in local else "available only historically"
        if width <= 16:
            assert isinstance(left, bytes) and isinstance(right, bytes)
            result = left + right
        else:
            result = names.get(pair, step)
        names[pair] = physical_to_name[step] = result
        counts[category] += 1
        if width > 16:
            counts["long " + category] += 1
        if strict:
            direction = "source" if a > b else "image"
            if category == "within phase":
                local_type = "adjacent" if pair == previous_pair else "separated"
                counts[f"{direction} {local_type}"] += 1
                loser = right if a > b else left
                if size(loser) <= 16:
                    counts[f"{direction} {local_type} inline loser"] += 1
            previous_pair = pair
            if category == "available only historically" and winner in phases_by_winner[pair]:
                counts["history includes this same physical winner and side"] += 1
            local.add(pair)
            phases_by_winner[pair].add(winner)
    assert counts["source separated"] == 0
    assert counts["image adjacent"] == 0
    return counts


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("paths", nargs="*")
    options = ap.parse_args()
    if options.check:
        words = 0
        total = Counter()
        for alphabet, max_length in [(2, 10), (3, 7)]:
            for length in range(1, max_length + 1):
                for letters in product(range(alphabet), repeat=length):
                    text = bytes(letters)
                    if (text + text).find(text, 1) == length:
                        total.update(origins(text))
                        words += 1
        print("primitive fixtures", words, dict(total), flush=True)
    for filename in options.paths:
        print(
            Path(filename).name,
            dict(origins(rle1(Path(filename).read_bytes()[:200000]))),
            flush=True,
        )
