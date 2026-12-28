import sys
for f in sys.argv[1:]:
    r = [(100 * (int(p[2]) / int(p[1]) - 1), int(p[2]) - int(p[1]), " ".join(p[1:4])) for p in map(str.split, open(f))]
    print(f"{f}: {len(r)} files, mean {sum(x[0] for x in r) / len(r):+.2f}%; most bytes above {max(x[1] for x in r)}; the highest: " + "; ".join(f"{a:+.3f}% ({b} bytes) {c}" for a, b, c in sorted(r, reverse=True)[:4]))
