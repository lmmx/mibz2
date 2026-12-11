"""Count disclosures of Seat C's published interleaved Smart LTR on paired columns."""
from collections import Counter
from itertools import product
from pathlib import Path
from random import Random
from runpy import run_path
from types import FunctionType

PROBES = Path(__file__).resolve().parents[2]
FAMILY = run_path(str(PROBES / "exchange-seat-b/anchor-obstruction/check.py"))
SEAT_C = FAMILY["SEAT_C"]
BITS_READ = run_path(str(PROBES / "exchange-seat-b/orientation-queries/check.py"))["bits_read"]


def read(bits, trace=False):
    m = len(bits)
    n = 2 * m
    _, records, offers = FAMILY["ORACLE"](bits)
    known = [None] * m
    known[0] = known[-1] = 1
    remain = m - 2
    eligible = {0, m, n - 1}
    queried = set()
    solitary = set()
    counts = Counter()
    log = []
    front = 1

    def available(j):
        if j in eligible and j not in queried:
            return j
        if m + j in eligible and m + j not in queried:
            return m + j
        return None

    while remain:
        while known[front] is not None:
            front += 1
        chosen = None
        if front + 1 < m - 1 and known[front + 1] is None:
            chosen = available(front + 1)
        rule = "middle"
        if chosen is None:
            candidates = {r for j in solitary for r in (j, m + j) if r in eligible and r not in queried}
            if candidates:
                chosen = candidates.pop() if len(candidates) == 1 else next(r for r in eligible if r in candidates)
                rule = "singleton"
        if chosen is None:
            chosen = available(front)
            rule = "border"
        if chosen is None:
            left = front - 1
            r = left if known[left] else m + left
            if r in eligible and r not in queried:
                chosen = r
                rule = "left"
        # The left neighbor always provides a productive a route. A b lookup,
        # if chosen at the boundary, has to be the final disclosure.
        assert chosen is not None and chosen in eligible
        assert chosen < m or remain == 1
        queried.add(chosen)
        rec = records[chosen]
        for r in offers[rec]:
            eligible.add(r)
        delta = 0
        for j, bit in BITS_READ(m, chosen, rec).items():
            assert bit == bits[j]
            if known[j] is None:
                delta += 1
                known[j] = bit
                solitary.discard(j)
                for k in (j - 1, j + 1):
                    if 0 < k < m - 1 and known[k] is None and known[k - 1] is not None and known[k + 1] is not None:
                        solitary.add(k)
        assert delta in (1, 2)
        remain -= delta
        counts[rule, delta] += 1
        if trace:
            log.append((front, chosen, rule, delta))
    assert known == list(bits)
    assert len(queried) <= len(set(records[:m]))
    return counts, log


def pattern(n, prefix, suffix, repair=True):
    h = n // 4
    bits = [int(word[i % len(word)]) for word in (prefix, suffix) for i in range(h)]
    bits[0] = bits[-1] = 1
    if repair:
        return FAMILY["join_cycles"](bits)
    return bits, ()


def evaluate(n, prefix, suffix, repair=True):
    bits, flips = pattern(n, prefix, suffix, repair)
    counts, _ = read(bits)
    return sum(counts.values()), counts, len(flips)


def original_queries(bits):
    """Replay the unmodified policy, recording only its raw oracle address reads."""
    function = SEAT_C["run_three_start_reader"]
    ranks = []

    class TracedRecords(list):
        def __getitem__(self, rank):
            ranks.append(rank)
            return super().__getitem__(rank)

    def traced_oracle(tape):
        last, records, offers = FAMILY["ORACLE"](tape)
        return last, TracedRecords(records), offers

    instrumented = FunctionType(function.__code__, {**function.__globals__, "records_for_paired_bits": traced_oracle})
    total, _, _ = instrumented(bits, "smart_ltr", None)
    assert total == len(ranks)
    return ranks


def charge_trace(bits, log):
    """Check each grouped advance against the dyadic accounting on its actual raw offers."""
    m = len(bits)
    _, records, _ = FAMILY["ORACLE"](bits)
    offered = set()
    queried = set()
    for _, rank, _, _ in log:
        if rank >= m:
            continue
        lo, hi, src = records[rank]
        queried.add(rank)
        offered.update(a for a in range(src, src + hi - lo) if a < m)

    def potential(f):
        if f % 2:
            return 1
        return 0 if f + 1 in offered else 2

    i = 0
    charged_parents = set()
    while i < len(log):
        f = log[i][0]
        j = i + 1
        while j < len(log) and log[j][0] == f:
            j += 1
        if 8 <= f < m - 8:
            length = log[j][0] - f
            calls = j - i
            if f + 1 in offered:
                assert (length, calls) in ((2, 1), (3, 2))
            else:
                assert (length, calls) in ((1, 1), (2, 1))
            bad = f % 2 and length == 1 and f + 1 not in offered and f + 2 not in offered
            assert 4 * calls - 3 * length <= potential(f) - potential(f + length) + 2 * bad
            if bad:
                parent = (f + 1) // 2
                assert parent not in queried and parent not in charged_parents
                charged_parents.add(parent)
        i = j
    return len(charged_parents)


def check_small():
    tapes = replays = 0
    for pairs in (4, 8, 16):
        max_calls = 0
        final_b = 0
        for index, center in enumerate(product((0, 1), repeat=pairs - 2)):
            bits = (1, *center, 1)
            _, log = read(bits, trace=True)
            ranks = [r for _, r, _, _ in log]
            if pairs <= 8 or index % 127 == 0:
                charge_trace(bits, log)
                assert ranks == original_queries(bits)
                replays += 1
            max_calls = max(max_calls, len(ranks))
            final_b += ranks[-1] >= pairs
            tapes += 1
        print(f"{pairs} pairs: maximum {max_calls} calls; tapes ending with a b call {final_b}.")
    print(f"All {tapes} small tapes pass the disclosure and run-count bounds, {replays} complete upstream traces agree.")


def check_blocks(raw, changes, verify_original=False):
    bits = list(raw)
    for j in changes:
        bits[j] ^= 1
    m = len(bits)
    counts, log = read(bits, trace=True)
    charge_trace(bits, log)
    if verify_original:
        assert [r for _, r, _, _ in log] == original_queries(bits)
    queries = Counter(r // 4 for _, r, _, _ in log if r < m)
    touched = set(changes)
    good = 0
    for start in range(16, m - 8, 4):
        parent = 4 * ((start // 2) // 4)
        if any(j in touched for j in (*range(start - 1, start + 5), *range(parent - 1, parent + 5))):
            continue
        assert queries[start // 4] == 3
        good += 1
    return good, counts


def check_repaired_family():
    print("N joins good-blocks calls  one-bit two-bit  difference-from-3N/8  [1110 / 1100]")
    for order in (7, 9, 11, 13, 15, 17):
        n = 2**order
        raw, _ = pattern(n, "1110", "1100", False)
        _, flips = FAMILY["join_cycles"](raw)
        good, counts = check_blocks(raw, flips, order <= 13)
        one = sum(v for (_, delta), v in counts.items() if delta == 1)
        two = sum(v for (_, delta), v in counts.items() if delta == 2)
        print(f"{n:6} {len(flips):5} {good:11} {one+two:5} {one:8} {two:7} {one+two-3 * n // 8:22}")
    rng = Random(20261211)
    checked = 0
    for order in (7, 9, 11):
        n = 2**order
        for _ in range(30):
            suffix = tuple(b for _ in range(n // 16) for b in rng.choice(((1, 1, 1, 0), (1, 1, 0, 0))))
            raw = (1, 1, 1, 0) * (n // 16) + suffix
            changes = set(rng.sample(range(1, n // 2 - 1), order // 2))
            changes.add(n // 2 - 1)
            perturbed = tuple(x ^ (j in changes) for j, x in enumerate(raw))
            _, flips = FAMILY["join_cycles"](perturbed)
            check_blocks(raw, changes.symmetric_difference(flips))
            checked += 1
    print(f"{checked} mixed suffixes, with additional fixed-seed edits and single-cycle repairs, pass the block certificate.")
    total_bad = 0
    for n in (128, 512, 2048):
        for _ in range(40):
            raw = [1, *(rng.randrange(2) for _ in range(n // 2 - 2)), 1]
            bits, _ = FAMILY["join_cycles"](raw)
            _, log = read(bits, trace=True)
            total_bad += charge_trace(bits, log)
    print(f"120 repaired random tapes pass every macro-step inequality, including {total_bad} charged missing-parent events.")


def short_periods():
    words = []
    for length in range(1, 7):
        for letters in product("01", repeat=length):
            word = "".join(letters)
            if not any(word == word[:k] * (length // k) for k in range(1, length)):
                words.append(word)
    scores = sorted(((evaluate(256, p, s)[0], p, s) for p, s in product(words, repeat=2)), reverse=True)
    print(f"All {len(scores)} period-1..6 choices at N=256: maximum {scores[0][0]}, cutoff {3 * 256 // 8}.")
    leaders = scores[:160]
    for n in (1024, 4096, 16384):
        scores = sorted(((evaluate(n, p, s)[0], p, s) for _, p, s in leaders), reverse=True)
        print(f"Top {len(leaders)} replayed at N={n}: max {scores[0]}, cutoff {3 * n // 8}.")
        leaders = scores[:max(12, len(scores) // 3)]


if __name__ == "__main__":
    check_small()
    check_repaired_family()
    short_periods()
