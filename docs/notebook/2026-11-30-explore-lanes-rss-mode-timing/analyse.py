"""Judge cells.jsonl by rule.txt: medians, floors, 900 KiB-bin histograms, walls, verdict."""

import json, statistics as st, sys
from collections import Counter

rows = [json.loads(l) for l in open(sys.argv[1])]
assert all(not r["err"] for r in rows)
shas = {r["sha256"] for r in rows if r["drain"] == "slow"}
hashes = {r["hash"] for r in rows}
cell = {}
for r in rows:
    cell.setdefault((r["arm"], r["drain"]), []).append(r)
print(f"rows {len(rows)}; output 64-bit hashes {sorted(hashes)}; slow-drain SHA-256s {len(shas)}")
med = {}
for (a, d), rs in sorted(cell.items()):
    rss = sorted(r["rss_kb"] for r in rs)
    med[a, d] = st.median(rss)
    lo = rss[0]
    hist = Counter((x - lo) // 900 for x in rss)
    print(
        f"{a:5} {d:4} n={len(rs)} rss median {st.median(rss):8.0f} min {lo} max {rss[-1]}"
        f" | modes above floor (900 KiB bins) {dict(sorted(hist.items()))}"
        f" | wall median {st.median(r['wall'] for r in rs):.3f} s"
    )
p3 = med["base", "slow"] - med["base", "fast"]
p2 = med["lanes", "slow"] - med["base", "slow"]
fast = med["lanes", "fast"] - med["base", "fast"]
print(f"fast-drain lanes-base median delta {fast:+.0f} KiB")
print(f"P3 base slow-fast {p3:+.0f} KiB (>= +512: {p3 >= 512})")
print(f"P2 slow-drain lanes-base {p2:+.0f} KiB (<= +128: {p2 <= 128})")
v = "CONFIRMED" if p2 <= 128 and p3 >= 512 else "REFUTED" if p2 > 512 else "INCONCLUSIVE"
print("verdict", v)
