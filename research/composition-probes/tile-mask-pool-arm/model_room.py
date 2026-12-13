"""Paired contrasts from the validated i9 ideal-parts rows (x4, 10T, 12 rounds).

Usage: python3 -B model_room.py [ROWS]   (default: the receipt's rows file)
Prints, per contrast, the median paired ratio and difference with the 3rd and 10th of
12 ordered paired differences (a ~96% sign-test interval for the median).
"""
import collections, json, statistics, sys
from pathlib import Path

root = Path(__file__).resolve().parents[3]
rows_path = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "frontier/model/2026-12-08-wikidata-x4-10T-unpinned-i9-scmrd.jsonl"
by = collections.defaultdict(dict)
hashes = set()
for line in rows_path.read_text().splitlines():
    r = json.loads(line)
    assert r["termination"] == "success" and r["out"] == 838800784
    hashes.add(r["hash"])
    by[r["round"]]["".join(sorted(r["ideal"]))] = r["wall"]
assert len(hashes) == 1 and len(by) == 12
print(f"rows {rows_path.name}: 12 rounds, one output hash {hashes.pop()[:16]}")
print("arm medians ms:", " ".join(f"{a or 'none'}={1000*statistics.median(d[a] for d in by.values()):.2f}"
                                   for a in sorted({k for d in by.values() for k in d}, key=lambda s: (len(s), s))))

def contrast(a, b, label):
    d = sorted(1000 * (by[k][a] - by[k][b]) for k in by)
    r = sorted(by[k][a] / by[k][b] for k in by)
    print(f"{label:<44} {a or 'none'}/{b or 'none'} ratio {statistics.median(r):.4f}"
          f"  diff {statistics.median(d):+.2f} ms [{d[2]:+.2f}, {d[9]:+.2f}]")
    return statistics.median(d)

s = contrast("S", "", "free scanner, all else real")
m = contrast("M", "", "free MTF/RLE2, scanner real")
sm = contrast("MS", "S", "free MTF/RLE2, scanner already free")
contrast("CS", "C", "free scanner, construction already free")
contrast("DS", "D", "free scanner, delivery already free")
contrast("RS", "R", "free scanner, RLE1/CRC already free")
print(f"S x M interaction (MS - S - M + none) {sm - m:+.2f} ms (median-of-differences form)")
