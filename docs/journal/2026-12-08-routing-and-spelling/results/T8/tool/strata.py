import json, sys, statistics as st
from collections import defaultdict

rows = [json.loads(l) for l in open(sys.argv[1])]


def nl(r):
    return sum(
        1 for c in r["symbols"] if c not in ("1", "10")
    )  # weighted count letters other than byte 10


for h in (True, False):
    g = [r for r in rows if ("10" in r["symbols"]) == h]
    print(
        "with byte-10 counts" if h else "without byte-10 counts",
        len(g),
        "blocks; weighted count letters other than 10: median",
        st.median(nl(r) for r in g),
        "mean",
        round(sum(nl(r) for r in g) / len(g), 2),
    )
s = defaultdict(lambda: [0, 0, 0, 0])
for r in rows:
    k = min(nl(r), 4)
    h = "10" in r["symbols"]
    s[k][2 * h] += 1
    s[k][2 * h + 1] += bool(r["rel_l1"])
print(
    "letters other than 1 and 10 (4 means 4+): [blocks, obstructed] without byte-10 counts | with"
)
for k in sorted(s):
    print(k, s[k][:2], s[k][2:])
