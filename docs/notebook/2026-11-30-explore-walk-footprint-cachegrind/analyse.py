"""LL misses (read + write) per output byte, for the Segmented walk alone and the whole program."""

import re, sys

OUT = {"text": 7937675, "random": 2000000}  # `ab gen DIR 1` at master 89c8dc8b
LLS = [
    "16777216,16",
    "8388608,16",
    "6291456,12",
    "4194304,16",
    "3145728,12",
    "2097152,16",
    "1048576,16",
]
rows = {}
for line in open(sys.argv[1]):
    c, ll, rest = line.split(" ", 2)
    name = (
        "TOTAL"
        if "PROGRAM TOTALS" in rest
        else ("walk" if "room_segments" in rest else rest.split()[-1])
    )
    if (c, ll, name) in rows:  # the file:function summary comes first; skip later sections
        continue
    toks = re.sub(r"\([^)]*\)", "", rest).split()
    rows[(c, ll, name)] = [int(t.replace(",", "")) for t in toks if re.fullmatch(r"[\d,]+", t)][:4]
for c in OUT:
    print(f"{c}: LL MiB | walk LL misses/out byte | program LL misses/out byte")
    for ll in LLS:
        w, t = rows[(c, ll, "walk")], rows[(c, ll, "TOTAL")]
        print(
            f"  {int(ll.split(',')[0]) / 2**20:4.0f} | {(w[2] + w[3]) / OUT[c]:.3f} | {(t[2] + t[3]) / OUT[c]:.3f}"
        )
