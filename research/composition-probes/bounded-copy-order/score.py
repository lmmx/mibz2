"""Descriptive screen on six fixed schedules. PLAN.md at 154f8f5d0."""

import csv
import statistics
import sys
from pathlib import Path


def check(ok):
    """Require a complete observation."""
    if not ok:
        raise ValueError("incomplete or inconsistent trial")


def panel(path, arms):
    """Require every planned position and an identical complete output."""
    with Path(path).open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    check(len(rows) == len(arms) * 12)
    check({int(r["fold"]) for r in rows} == {9775254206421024466})
    rounds = []
    for r in range(12):
        order = arms if len(arms) == 2 or r < 6 else arms[::-1]
        group = {}
        for j in range(len(order)):
            row = rows[len(order) * r + j]
            a = order[(j + r) % len(order)]
            check((int(row["round"]), int(row["position"]), row["arm"]) == (r, j, a))
            check(int(row["bytes"]) == 209700196 and int(row["ns"]) > 0)
            group[a] = int(row["ns"]) / 1e6
        rounds.append(group)
    return rounds


def screen(path):
    """Price the six supplied schedules and apply the frozen threshold."""
    rows = panel(path, "NCLVHT")
    med = statistics.median
    for a in "NCLVHT":
        print(f"{a} median {med(r[a] for r in rows):.4f} ms")
    for s, t in ("CH", "CL", "LH", "CT", "CV", "VT", "HV", "HT", "NT"):
        diff = [r[s] - r[t] for r in rows]
        print(f"{s}-{t} {med(diff):+.4f} ms, positive {sum(x > 0 for x in diff)}/12")
    contrast = med((r["C"] - r["T"]) - 0.75 * (r["C"] - r["H"]) for r in rows)
    earned = (
        med(r["C"] - r["H"] for r in rows) > 0
        and contrast >= 0
        and sum(r["C"] > r["T"] for r in rows) >= 10
    )
    print(f"median (C-T) - 0.75*(C-H) {contrast:+.4f} ms")
    print("Bounded construction", "earned" if earned else "not earned")
    return earned


def charge(path):
    """Apply the compact-history comparison after the bounded replay earns it."""
    rows = panel(path, "NB")
    med = statistics.median
    for a in "NB":
        print(f"{a} median {med(r[a] for r in rows):.4f} ms")
    delta = med(r["N"] - r["B"] for r in rows)
    ratio = med(r["B"] / r["N"] for r in rows)
    wins = sum(r["B"] < r["N"] for r in rows)
    print(f"N-B {delta:+.4f} ms, positive {wins}/12, median B/N {ratio:.5f}")
    print("Compact history reduction", "supported" if wins >= 10 and ratio <= 0.95 else "stop")


if __name__ == "__main__":
    proceed = screen(sys.argv[1])
    if len(sys.argv) == 3:
        check(proceed)
        charge(sys.argv[2])
