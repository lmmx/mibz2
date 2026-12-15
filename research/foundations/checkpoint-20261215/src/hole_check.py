"""Reject missing worker work. VM exploratory profiles only."""

import sys
import statistics as st

data = []
marks = []
for line in open(sys.argv[1]):
    if line.startswith("endpoint "):
        marks.append(list(map(int, line.split()[1:])))
        data.append({})
    elif line.startswith("local "):
        t, side, size, ns = map(int, line.split()[1:])
        assert size == marks[-1][1] and (t, side) not in data[-1]
        data[-1][t, side] = ns / 4e6
    else:
        raise ValueError(line)
assert len(marks) == 233
print("strips n nodes steps retained admitted", list(map(sum, zip(*marks))))
assert sum(row[4] for row in marks) == 26567581
assert all(row[-1] == 1 for row in marks)
if any(data):
    assert all(len(b) == 12 for b in data)
    for t in range(6):
        print(t, [round(sum(b[t, side] for b in data), 3) for side in range(2)])

    def mid(b, s):
        return st.median([b[t, s] for t in range(6)])

    a, z = [sum(mid(b, s) for b in data) for s in range(2)]
    print(
        "sum of block medians ms",
        round(a, 3),
        round(z, 3),
        "ratio",
        round(z / a, 5),
        "wins",
        sum(mid(b, 1) < mid(b, 0) for b in data),
    )
