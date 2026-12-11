"""Price a repeating dyadic gadget and replay the published Smart LTR reader."""

from collections import defaultdict
from pathlib import Path
from random import Random
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))
PREFIX = "1110"
WORDS = ("11000000", "1111110001111000", "11000001100111100011000000011100")


def price_word(word, parent, parent_paid):
    """Read between two equal cuts, starting with the virgin cut legally offered."""
    width = len(word)
    assert width % (2 * len(parent)) == 0

    def orientation(j):
        return int(word[j % width])

    def is_target(j):
        return int(parent[(j // 2) % len(parent)]) == j % 2

    cut = next(j for j in range(width)
               if orientation(j - 1) == 0 and orientation(j) == 1 and not is_target(j))
    end = cut + width
    eligible = {j for j in range(cut, end + 1)
                if is_target(j) and (j // 2) % len(parent) in parent_paid}
    eligible.add(cut)
    disclosed = set()
    paid = set()
    queries = []
    f = cut
    while f < end:
        if f + 1 not in disclosed and f + 1 in eligible:
            chosen = f + 1
        elif f in eligible:
            chosen = f
        else:
            chosen = f - 1
        assert cut <= chosen < end and chosen in eligible
        neighbor = chosen + (1 if orientation(chosen) else -1)
        assert cut <= neighbor < end
        record = {chosen}
        if orientation(neighbor) != orientation(chosen):
            record.add(neighbor)
        assert paid.isdisjoint(record)
        paid.update(record)
        eligible.add(max(record) + 1)
        disclosed.update((chosen, neighbor))
        queries.append(chosen % width)
        while f in disclosed:
            f += 1
    return cut, queries, {j % width for j in paid}


def certificate(words):
    parent = PREFIX
    paid = set(range(len(parent)))
    traces = []
    for word in words:
        cut, queries, paid = price_word(word, parent, paid)
        print(f"width {len(word):2}, cut {cut}, calls {len(queries):2}, "
              f"paid mask {''.join('1' if j in paid else '0' for j in range(len(word)))}")
        traces.append(queries)
        parent = word
    return traces


def repaired(copies, extra_changes=()):
    raw = list(map(int, PREFIX * (2 * copies) + "".join(w * copies for w in WORDS)))
    for j in extra_changes:
        raw[j] ^= 1
    raw[-1] = 1
    joined, joins = MODEL["FAMILY"]["join_cycles"](raw)
    changes = set(extra_changes) ^ set(joins) ^ {len(raw) - 1}
    return raw, joined, changes, len(joins)


def check_clean_copies(bits, changes, log, traces):
    """Check every address in every tile certified clean by the proof."""
    prefix_end = len(bits) // 8
    by_level = defaultdict(list)
    for _, rank, _, _ in log:
        if rank >= len(bits) or rank < prefix_end:
            continue
        level = (rank // prefix_end).bit_length() - 1
        width = len(WORDS[level])
        by_level[level, rank // width * width].append(rank % width)

    def untouched(start, end):
        return all(j not in changes for j in range(start, end))

    good_parents = set()
    for k in range(8, prefix_end - 4, 4):
        parent_block = k // 2 // 4 * 4
        if untouched(k - 1, k + 5) and untouched(parent_block - 1, parent_block + 5):
            good_parents.add(k)
    checked = 0
    for level, word in enumerate(WORDS):
        width = len(word)
        start = prefix_end << level
        good = set()
        for k in range(start + width, 2 * start - width, width):
            end = k + width
            if (k // 2 in good_parents and end // 2 not in changes
                    and untouched(k - 1, end + 1)):
                assert by_level[level, k] == traces[level]
                good.add(k)
        checked += len(good)
        good_parents = good
    return checked


def main():
    print("Three-level certificate")
    traces = certificate(WORDS)
    assert [len(trace) for trace in traces] == [6, 12, 25]
    print("Four-level slice of Seat A's published 2,048-pair tape")
    source = PROBES / "exchange-seat-a/smart-ltr-search/twolevel-tape-2048-f16.txt"
    tape = source.read_text().strip()
    slices = [tape[128 << level:136 << level] for level in range(4)]
    assert [len(trace) for trace in certificate(slices)] == [6, 12, 24, 50]

    print("rows   raw   joined   joins   joined minus 3N/8")
    checked = replays = 0
    for copies in (1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024):
        raw, joined, changes, joins = repaired(copies)
        _, raw_log = MODEL["read"](raw, trace=True)
        _, log = MODEL["read"](joined, trace=True)
        assert len(raw_log) == 49 * copies - 1
        checked += check_clean_copies(joined, changes, log, traces)
        if copies <= 16:
            for bits, trace in ((raw, raw_log), (joined, log)):
                assert [rank for _, rank, _, _ in trace] == MODEL["original_queries"](bits)
                replays += 1
        print(f"{2 * len(raw):6} {len(raw_log):6} {len(log):7} {joins:7} "
              f"{len(log) - 48 * copies:10}")

    rng = Random(727)
    for _ in range(24):
        changes = rng.sample(range(1, 64 * 64 - 1), rng.randrange(1, 24))
        _, joined, changes, _ = repaired(64, changes)
        _, log = MODEL["read"](joined, trace=True)
        checked += check_clean_copies(joined, changes, log, traces)
    print(f"{checked} clean tile traces agree, including 24 additionally perturbed repairs.")
    print(f"{replays} complete address traces agree with the original Seat C policy.")


if __name__ == "__main__":
    main()
