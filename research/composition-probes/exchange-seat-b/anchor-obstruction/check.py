"""Check the sparse ambiguity behind the two-stage paired-column reader."""

from array import array
from itertools import product
from pathlib import Path
from runpy import run_path


PROBES = Path(__file__).resolve().parents[2]
SEAT_C = run_path(str(PROBES / "exchange-seat-c/three-start-orientation/verify.py"))
ORACLE = SEAT_C["records_for_paired_bits"]
PREVIOUS_READER = run_path(str(PROBES / "exchange-seat-b/three-start-walls/reader.py"))["check_reader"]


def permutation(bits):
    return [2 * j + x for j, x in enumerate(bits)] + [2 * j + 1 - x for j, x in enumerate(bits)]


def cycle_labels(psi):
    labels = [-1] * len(psi)
    count = 0
    for start in range(len(psi)):
        if labels[start] >= 0:
            continue
        q = start
        while labels[q] < 0:
            labels[q] = count
            q = psi[q]
        assert q == start
        count += 1
    return labels, count


def join_cycles(bits):
    labels, count = cycle_labels(permutation(bits))
    parent = list(range(count))

    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    pairs = len(bits)
    flips = []
    joined = list(bits)
    for j in range(1, pairs - 1):
        left = root(labels[j])
        right = root(labels[j + pairs])
        if left != right:
            parent[right] = left
            joined[j] ^= 1
            flips.append(j)
    assert len(flips) == count - 1
    assert cycle_labels(permutation(joined))[1] == 1
    return tuple(joined), tuple(flips)


def tape(blocks):
    suffix = tuple(bit for block in blocks for bit in block)
    return (1,) * len(suffix) + suffix


def read_stages(bits, prefix_letter):
    """Return the legally paid record set, the mandatory count and public run vector."""
    pairs = len(bits)
    halfway = pairs // 2
    _, records, offers = ORACLE(bits)
    base = 0 if prefix_letter == "a" else pairs
    eligible = {0, pairs, 2 * pairs - 1}
    paid = set()

    def lookup(q):
        record = records[q]
        if record not in paid:
            assert q in eligible
            paid.add(record)
            eligible.update(offers[record])
        return record

    q = base
    anchors = []
    while q < base + halfway:
        lo, hi, source = lookup(q)
        for rank in range(max(lo, base + pairs // 4), min(hi, base + halfway)):
            anchors.append(source + rank - lo)
        q = hi
    assert len(anchors) == pairs // 4
    for q in anchors:
        lookup(q)
    counts = (len(set(records[:pairs])), len(set(records[pairs:-1])), 1)
    return frozenset(paid), len(paid), counts


def check_repairs():
    # Every attainable unit crossing on small tapes, including initially disconnected cycles.
    cases = 0
    for pairs in (4, 8, 16):
        for middle in product((0, 1), repeat=pairs - 2):
            join_cycles((1, *middle, 1))
            cases += 1
    print(f"All {cases} endpoint-fixed tapes of 4, 8, 16 pairs: exactly cycles-1 flips; result is one cycle.")


def cycle_positions(psi):
    positions = [-1] * len(psi)
    q = 0
    for step in range(len(psi)):
        assert positions[q] < 0
        positions[q] = step
        q = psi[q]
    assert q == 0
    return positions


def good_sites(pairs, flips, letter):
    changed = set(flips)
    sites = []
    for start in range(pairs // 2 + 4, pairs - 4, 4):
        if any(j in changed for j in range(start - 1, start + 5)):
            continue
        if start // 2 in changed or start // 2 + 1 in changed:
            continue
        sites.append(start + (2 if letter == "a" else 1))
    return sites


def chord(site, pairs, position):
    return tuple(sorted((position[site], position[site + pairs])))


def interlace(left, right):
    a, b = left
    c, d = right
    return a < c < b < d or c < a < d < b


def noncrossing_set(sites, pairs, position):
    """Maximum number of nonalternating chords, by interval dynamic programming."""
    endpoints = sorted((p, site) for site in sites for p in chord(site, pairs, position))
    indices = {p: i for i, (p, _) in enumerate(endpoints)}
    mates = [None] * len(endpoints)
    for site in sites:
        x, y = chord(site, pairs, position)
        a, b = indices[x], indices[y]
        mates[a], mates[b] = b, a
    size = len(endpoints)
    best = [array("H", [0]) * (size + 1) for _ in range(size + 1)]
    # Half-open intervals. Taking the first chord separates its interior and exterior.
    for lo in range(size - 1, -1, -1):
        k = mates[lo]
        for hi in range(lo + 1, size + 1):
            score = best[lo + 1][hi]
            if lo < k < hi:
                score = max(score, 1 + best[lo + 1][k] + best[k + 1][hi])
            best[lo][hi] = score
    chosen = []
    stack = [(0, size)]
    while stack:
        lo, hi = stack.pop()
        if lo >= hi:
            continue
        if best[lo][hi] == best[lo + 1][hi]:
            stack.append((lo + 1, hi))
        else:
            chosen.append(endpoints[lo][1])
            k = mates[lo]
            stack.extend(((lo + 1, k), (k + 1, hi)))
    assert len(chosen) == best[0][size]
    return chosen


def toggled(bits, sites):
    changed = list(bits)
    for j in sites:
        changed[j] ^= 1
    return changed


def check_obstruction():
    pairs_tested = 0
    alternatives = 0
    print("N  prefix  join-flips  prescribed  hidden  max-noncrossing  certificate  previous-a-reader")
    for order in (7, 8, 9, 11, 13, 15, 17):
        n = 2**order
        pairs = n // 2
        bits, flips = join_cycles(tape([(0, 0, 1, 1)] * (n // 16)))
        position = cycle_positions(permutation(bits))
        previous = PREVIOUS_READER(bits)
        for letter in ("a", "b"):
            view, prescribed, public = read_stages(bits, letter)
            sites = good_sites(pairs, flips, letter)
            if order <= 9:
                for i, x in enumerate(sites):
                    one = toggled(bits, [x])
                    assert read_stages(one, letter) == (view, prescribed, public)
                    for y in sites[i + 1:]:
                        pairs_tested += 1
                        alt = toggled(one, [y])
                        crossing = interlace(chord(x, pairs, position), chord(y, pairs, position))
                        assert cycle_labels(permutation(alt))[1] == (1 if crossing else 3)
                        if crossing:
                            alternatives += 1
                            assert read_stages(alt, letter) == (view, prescribed, public)
            if order <= 13:
                chosen = noncrossing_set(sites, pairs, position)
                assert cycle_labels(permutation(toggled(bits, chosen)))[1] == len(chosen) + 1
                certificate = prescribed + len(sites) - len(chosen)
                if letter == "a":
                    assert certificate <= previous
                result = f"{len(chosen):15} {certificate:12}"
            else:
                result = f"{'omitted':>15} {'omitted':>12}"
            print(f"{n:6} {letter:>6} {len(flips):10} {prescribed:11} {len(sites):7} {result} {previous:17}")
    print(f"Exhaustive two-site tests through N=512: {pairs_tested} pairs, {alternatives} interlaced single-cycle alternatives.")
    print("Every interlaced alternative preserves the public counts and all prescribed raw replies.")
    print("Same repaired inputs, two actual readers (paid calls):")
    for order in (7, 9, 11, 13):
        n = 2**order
        bits, _ = join_cycles(tape([(0, 0, 1, 1)] * (n // 16)))
        smart, _, _ = SEAT_C["run_three_start_reader"](bits, "smart_ltr", None)
        print(f"N={n:5}: prescribed a reader {PREVIOUS_READER(bits):4}, interleaved Smart LTR {smart:4} ({smart/n:.6f}N).")


def periodic_cost(n, prefix, suffix):
    half = n // 4
    bits = [int(word[i % len(word)]) for word in (prefix, suffix) for i in range(half)]
    bits[0] = bits[-1] = 1
    repaired, _ = join_cycles(bits)
    return SEAT_C["run_three_start_reader"](repaired, "smart_ltr", None)[0]


def check_short_periods():
    words = []
    for length in range(1, 5):
        for letters in product("01", repeat=length):
            word = "".join(letters)
            if not any(word == word[:k] * (length // k) for k in range(1, length)):
                words.append(word)
    scores = [(periodic_cost(256, p, s), p, s) for p, s in product(words, repeat=2)]
    maximum = max(calls for calls, _, _ in scores)
    leaders = [(p, s) for calls, p, s in scores if calls == maximum]
    print(f"Smart LTR, all {len(scores)} period-1..4 choices at N=256: maximum {maximum}, {len(leaders)} ties.")
    for n in (1024, 4096):
        scores = [(periodic_cost(n, p, s), p, s) for p, s in leaders]
        print(f"  Replayed all N=256 leaders at N={n}: {max(scores)} (calls, prefix, suffix).")


if __name__ == "__main__":
    check_repairs()
    check_obstruction()
    check_short_periods()
