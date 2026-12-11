"""Exercise the prefix-and-gap reader against the raw maximal-run-record oracle."""

from itertools import product
from pathlib import Path
from random import Random
from runpy import run_path


PROBES = Path(__file__).resolve().parents[2]
ORACLE = run_path(str(PROBES / "exchange-seat-c/three-start-orientation/verify.py"))["records_for_paired_bits"]


def check_reader(tape):
    pairs = len(tape)
    halfway = pairs // 2
    last, records, offers = ORACLE(tape)
    run_count = len(set(records[:pairs]))
    falls = sum(a > b for a, b in zip(tape, tape[1:]))
    assert run_count == pairs - falls
    known = {0: 1, pairs - 1: 1}
    eligible = {0, pairs, 2 * pairs - 1}
    read = {}
    calls = 0

    def lookup(q):
        nonlocal calls
        if q in read:
            return read[q]
        assert q in eligible
        record = records[q]
        eligible.update(offers[record])
        low, high, source = record
        for j in range(low, high):
            read[j] = record
            bit = source + j - low - 2 * j
            known[j] = bit
            # The queried a lies on this side. Being in the same a-run
            # or ending that run determines the facing letter next door.
            neighbor = j + (1 if bit else -1)
            if 0 <= neighbor < pairs:
                known[neighbor] = 1 - bit if low <= neighbor < high else bit
        calls += 1
        return record

    q = 0
    while q < halfway:
        q = lookup(q)[1]
    anchors = [2 * j + known[j] for j in range(pairs // 4, halfway)]
    for anchor in anchors:
        lookup(anchor)

    # Complete the open intervals between the anchors from their left
    # record, querying its legal successor only when something is unknown.
    left = halfway - 1
    for right in anchors:
        if any(j not in known for j in range(left + 1, right)):
            q = read[left][1]
            while q < right and any(j not in known for j in range(q, right)):
                q = lookup(q)[1]
        left = right
    decoded = [known[j] for j in range(pairs)]
    assert decoded == list(tape)
    rebuilt = "".join(("ba" if bit else "ab") for bit in decoded[:-1]) + "ca"
    assert rebuilt == last
    assert calls <= 3 * pairs // 4 + falls + 1
    assert calls <= run_count
    assert calls <= 7 * pairs / 8 + 1
    return calls


if __name__ == "__main__":
    for pairs in (4, 8, 16):
        costs = [check_reader((1, *center, 1)) for center in product((0, 1), repeat=pairs - 2)]
        print(f"{pairs:4} pairs: all {len(costs):5} tapes, maximum {max(costs)} paid calls.")
    rng = Random(20261211)
    for pairs in (32, 64, 128, 256, 512, 1024):
        costs = []
        for period in (1, 2, 4, 8, 16, 32, 64, 128):
            for _ in range(20):
                bits = [1]
                for j in range(pairs - 2):
                    bits.append(bits[-1] ^ (rng.randrange(period) == 0))
                costs.append(check_reader([*bits, 1]))
        print(f"{pairs:4} pairs: {len(costs)} seeded tapes, maximum {max(costs)} paid calls.")
