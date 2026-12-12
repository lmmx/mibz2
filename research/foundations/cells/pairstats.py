import csv, sys, statistics


def quartets(p):
    rows = list(csv.DictReader(open(p), delimiter=" "))
    arms = set(r["arm"] for r in rows)
    n = len(arms)
    assert len(rows) % n == 0
    sets = [{a["arm"]: a for a in rows[i : i + n]} for i in range(n, len(rows), n)]
    assert all(set(r) == arms for r in sets)
    print(p, "".join(r["arm"] for r in rows), len(sets))
    pairs = [("P", "M"), ("R", "M")] if "M" in arms else [("Q", "P"), ("S", "R")]
    for x, y in pairs:
        for c in ("wall_ns", "build_ns", "walk_ns"):
            a = [int(z[x][c]) / 1e6 for z in sets]
            b = [int(z[y][c]) / 1e6 for z in sets]
            r = [i / j for i, j in zip(a, b)]
            u = sorted(r)
            m = statistics.median
            print(
                f"{x}/{y} {c[:4]} {m(a):.5f} {m(b):.5f} ratio {m(r):.5f} [{u[2]:.5f}, {u[-3]:.5f}] wins {sum(x < 1 for x in r)}"
            )


for p in sys.argv[1:]:
    quartets(p)
