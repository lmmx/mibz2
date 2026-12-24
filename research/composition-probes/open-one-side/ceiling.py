"""Post-STOP diagnostic. Ignore tickets after the first chance to earn space."""
import csv
from pathlib import Path
from struct import iter_unpack
import sys


def size(k):
    return 32 if k <= 32 else 32 * (k // 32 + 1)


def inspect(path):
    stream = iter_unpack("<6I", path.read_bytes())
    traces = zero = cold = donor = total = count = 0
    with path.with_suffix(".csv").open() as f:
        controls = [r for r in csv.DictReader(f) if r["N"] == "0"]
    for row, header in zip(controls, stream):
        nevents, limit, end, failed, _, _ = header
        assert not failed and end <= limit
        cursor, base, free, tail_upper = 256, 0, 0, 0
        seed = False
        for _ in range(nevents):
            a, m, b, n, aw, bw = next(stream)
            if not m or not n:
                continue
            assert a + m <= cursor and b + n <= cursor
            base += size(m) + size(n)
            if max(m, n) > 32:
                cold += 1
                k = max(m, n) if aw == bw else (m if aw < bw else n)
                if k > 32:
                    free += size(k)
                # Before seed all offsets and the cursor must equal stock.
                seed |= m > 32 and a + m == cursor and m + n < 8191
                if seed:
                    tail_upper += size(max(m, n))
                    count += 1
            cursor += m + n + 4 * (m + n >= 8191)
        assert (base, free, cursor) == (int(row["B"]), int(row["free"]), end)
        assert (int(row["tails"]) > 0) == seed
        zero += not seed
        donor += tail_upper
        traces += 1
        total += base
    assert next(stream, None) is None and len(controls) == traces
    print(path.stem, "unseeded", zero, "/", traces, "cold after or at first seed", count, "/", cold,
          "donor ceiling", donor, "/", total, "%.5f%%" % (100 * donor / total))


for arg in sys.argv[1:]:
    inspect(Path(arg))
