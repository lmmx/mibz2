"""Synthetic offset cases, independent of the two measured splits."""
import csv
from pathlib import Path
import struct
import subprocess
import sys

work = Path(sys.argv[1])
# Atom doubling, offsets 256,258,262,270,286,318. Last length 64.
events = []
p = 0
stop = 256
for k in [1, 2, 4, 8, 16, 32]:
    events.append((p, k, p, k, 1, 1))
    p = stop
    stop += 2 * k
assert (stop, p) == (382, 318)
# Append at the tail, then buy a reservation away from the tail.
# Use an identity copy of that descriptor twice. Only the first may spend it.
base = events + [(318, 64, 0, 1, 1, 2), (318, 64, 1, 1, 2, 1), (447, 65, 0, 0, 1, 1)]
left = (2, 1, 447, 65, 1, 1)
right = (447, 65, 2, 1, 1, 1)
cases = [
    (base + [left, left], 644, 0),
    (base + [right, right], 644, 0),
    (base + [left, left, (0, 1, 578, 66, 1, 1)], 644, 1),
]
# Retain stock escape prefixes, including repeated consumption.
large = events[:]
for k in [64, 128, 256, 512, 1024, 2048, 4096, 8192]:
    large.append((p, k, p, k, 1, 1))
    p = stop + 4 * (k >= 4096)
    stop = p + 2 * k
cases.append((large, stop, 0))
data = bytearray()
for events, cursor, failed in cases * 7:
    header = (len(events), cursor if failed else 524288, cursor, failed, len(events), 0)
    for row in [header, *events]:
        data.extend(struct.pack("<6I", *row))
path = work / "synthetic.trace"
path.write_bytes(data)
rows = list(csv.DictReader(subprocess.check_output([work / "bound", path], text=True).splitlines()))
for i, side in enumerate([1, 0, 1]):
    row = rows[i * 25 + 1 + side]
    assert int(row["hits"]) == 1 and int(row["prepend"]) == side
    assert int(row["tails"]) == 1 and int(row["identity"]) == 1
    assert int(row["D"]) == (0 if i == 2 else 192)
    assert int(row["failed"]) == (i == 2)
assert all(int(row["escape"]) == 2 for row in rows[75:100])
print("alias, single use, both sides, capacity refusal and escape assertions passed")
