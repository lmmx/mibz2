"""Score the frozen stream and line questions separately."""

import csv
from pathlib import Path
from statistics import median
import sys


def score(root):
    with (root / "rows.tsv").open() as file:
        data = list(csv.DictReader(file, delimiter="\t"))
    assert len(data) == 48
    times = {a: [] for a in "DFGH"}
    for j, row in enumerate(data):
        r, i = divmod(j, 4)
        assert (int(row["round"]), int(row["position"])) == (r, i)
        a = "DFGH"[(r + [0, 1, 3, 2][i]) % 4]
        assert row["arm"] == a
        assert int(row["bytes"]) == 209_700_196 and int(row["fold"]) == 9_775_254_206_421_024_466
        assert int(row["ns"]) > 0
        times[a].append(int(row["ns"]) / 1e6)
    for a, t in times.items():
        print(a, f"{median(t):.4f} ms, range {min(t):.4f}–{max(t):.4f}")
    gates = {}
    for pair in ("DG", "FH", "DH", "DF", "GH"):
        x, y = (times[a] for a in pair)
        wins = sum(i > j for i, j in zip(x, y))
        diff = median(i - j for i, j in zip(x, y))
        ratio = median(j / i for i, j in zip(x, y))
        print(f"{pair[0]} minus {pair[1]} {diff:+.4f} ms, second/first {ratio:.5f}, second faster {wins}/12")
        gates[pair] = wins >= 10 and (pair != "DH" or ratio < 0.95)
    print("Stream test", all(gates[x] for x in ("DG", "FH", "DH")))
    bounds = {}
    for line in (root / "bounds.txt").read_text().splitlines():
        a, m, *rest = line.split()
        if a not in ("D", "F"):
            continue
        info = {s.split("=")[0]: int(s.split("=")[1]) for s in rest}
        assert info["bytes"] == 186_630_309 and 0 < info["lower"] <= info["upper"]
        assert (a, m) not in bounds
        bounds[a, m] = info
    assert len(bounds) == 6
    free = bounds["D", "free"]["upper"]
    for m in ("free", "line0", "line32"):
        d, f = (bounds[a, m] for a in "DF")
        l, h = d["lower"] / f["upper"], d["upper"] / f["lower"]
        print(m, f"D/F [{l:.6f}, {h:.6f}]", "reversal", l > 1,
              "D lower / free D upper", f'{d["lower"] / free:.6f}', "above 1.10", d["lower"] > 1.1 * free)


if __name__ == "__main__":
    assert __debug__
    score(Path(sys.argv[1]))
