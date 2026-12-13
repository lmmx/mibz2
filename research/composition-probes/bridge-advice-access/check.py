"""Exercise a reader that starts with q and the c bucket's first record."""
from itertools import groupby, product
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[1]
bridge = run_path(str(PROBES / "exchange-seat-c/unbounded-excess/verify.py"))
cycles = bridge["cycles"]
build_column = bridge["build_column"]
records_for = bridge["fast_ternary_primitive_and_records"]


def recover(first, records, primary):
    """Ordinary record offers only, after the one extra start. Unknown L."""
    c_start = first.index("c")
    eligible_starts = {primary, c_start}
    output = ["b"] * len(first)
    lookups = 0
    for letter in ("c", "a"):
        start = first.index(letter)
        assert start in eligible_starts
        rank = start
        while True:
            low, high, target = records[rank]
            assert low == rank
            lookups += 1
            output[target:target + high - low] = [letter] * (high - low)
            # Only keep the extra bucket start used by this policy.
            if target == 0:
                eligible_starts.add(0)
            if high == len(first) or first[high] != letter:
                break
            rank = high  # ordinary same-bucket successor offered by this reply
    return "".join(output), lookups


def binary_bwt(word):
    return "".join("a" if row[-1] == "a" else "c" for row in
                   sorted(word[offset:] + word[:offset] for offset in range(len(word))))


def check(order):
    count = 0
    m = 1 << (order - 1)
    grouped_counts = set()
    primary_transcripts = set()
    columns = set()
    for word in cycles(order):
        last = build_column(binary_bwt(word))
        first, records, counts = records_for(last)
        assert tuple(counts[c] for c in "abc") == (m, 2 * m, m)
        # Following each returned successor reads exactly the compulsory bridge.
        bridge_records = tuple(key for key, _ in groupby(records[m:first.index("c")]))
        assert len(bridge_records) == 2 * m
        primary_transcripts.add(bridge_records)
        output, paid = recover(first, records, m)
        assert output == last
        grouped_counts.add(paid)
        columns.add(last)
        count += 1
    assert len(primary_transcripts) == 1 and grouped_counts == {2 * m}
    assert len(columns) == count == 1 << (m - order)
    print(order, len(first), count, len(primary_transcripts), m - order, grouped_counts.pop())


def check_prefix_certificate():
    tested = 0
    for n in range(3, 10):
        for tail in product("abc", repeat=n - 1):
            last = "c" + "".join(tail)
            if len(set(last)) < 3:
                continue
            data = records_for(last)
            if data is None:
                continue
            first, records, counts = data
            if counts["b"] < max(counts["a"], counts["c"]):
                continue
            # The designated primary is immaterial to this policy.
            output, paid = recover(first, records, first.index("b"))
            assert output == last and paid == counts["a"] + counts["c"]
            tested += 1
    print("primitive ternary prefix-c columns through nine, b most expensive (ties included):", tested)


if __name__ == "__main__":
    print("order rows columns distinct_budget_primary_transcripts passive_bits_needed extra_c_start_calls")
    for d in range(2, 6):
        check(d)
    check_prefix_certificate()
