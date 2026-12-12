"""Exploratory bridge to independent synthesis 2ea883a33 and page sensitivity."""

import csv
import sys
from pathlib import Path

from reserve import Cost, _check, _digest, budget, inputs, prices, schedule

CASES = "f53888cd2260dfd101dafbbc04682d4a5d6970452c55a62eacb5e6515f5f2eb6"
TABLE = "aa072dd1db38d767d0e7e425198de2c7dac0a3ddaa1825a9529f0631ac3b1b39"


def compare(path, extents, source):
    """Replay the eight side permissions, then add one to eight output pages."""
    x, y, groups = inputs(extents)
    _check(_digest(source / "case.csv") == CASES and _digest(source / "traces.csv") == TABLE)
    with (source / "case.csv").open() as f:
        a = [{k: int(v) for k, v in row.items()} for row in csv.DictReader(f)]
    full = [
        int(not (v["selectors"] <= 20 and 0 < v["n"] <= 65536 and v["tight_bound"] <= 32768))
        for v in a
    ] * 4
    _check(full == [int(z > 1) for z in y])
    # Among all legal previous windows, at most eight jobs can drop to one page.
    _check(max(y[j : j + 15].count(1) for j in range(len(y) - 14)) == 8)
    _check(budget(x, y, 8) == Cost(16, 533, 7 * 220 + 1))
    with (source / "traces.csv").open() as f:
        old = {
            (a["arm"] + a["w"], int(a["round"]), a["mode"]): (float(a["low"]), float(a["fifo"]))
            for a in csv.DictReader(f)
            if a["k"] == "8"
        }
    print("cell", "round", "model", "policy", "lower_ms", "fifo_ms", sep="\t")
    for cell in ("C8", "T8", "C32", "T32"):
        w = int(cell[1:])
        for rnd in range(13, 17):
            s, d, r, _ = prices(path / f"{rnd}-{cell}.gz", w)

            def pair(label, policy, syms, out, cap):
                ends = []
                for fifo in (False, True):
                    t, _ = schedule(s, d, r, syms, out, groups, w, policy, fifo=fifo, cap=cap)
                    ends.append((t[-1] + r[-1]) / 1e6)
                _check(ends[0] <= ends[1])
                print(cell, rnd, label, policy, *(f"{e:.6f}" for e in ends), sep="\t")
                return ends

            for policy, key in (("advance", "before"), ("scanned", "side"), ("completed", None)):
                ends = pair("typed8", policy, [0] * len(x), full, Cost(w + 8, 0, w))
                if key:
                    _check(
                        all(
                            abs(i - j) <= 0.00000051
                            for i, j in zip(ends, old[cell, rnd, key], strict=True)
                        )
                    )
            base = budget(x, y, w)
            for n in range(9):
                pair(f"pages+{n}", "completed", x, y, base._replace(out=base.out + n))


if __name__ == "__main__":
    compare(*(Path(v) for v in sys.argv[1:]))
