"""Address counts or repeated CPU comparisons on the trusted pin."""

from collections import Counter, defaultdict
import csv, statistics as st, sys


def load(path):
    with open(path) as f:
        return [
            {k: v if k == "mode" else int(v) for k, v in r.items()}
            for r in csv.DictReader(f, delimiter=" ")
        ]


def measure(path):
    data = load(path)
    assert len(data) == 431 * 4 * 13
    tab = {(r["block"], r["round"], r["mode"]): r for r in data}
    assert len(tab) == len(data)
    for b in range(431):
        prev = Counter()
        positions = Counter()
        for i in range(12):
            parts = sorted([tab[b, i, x] for x in "RCMA"], key=lambda r: r["pos"])
            assert [r["pos"] for r in parts] == list(range(4))
            positions.update((r["mode"], r["pos"]) for r in parts)
            prev.update((v["mode"], w["mode"]) for v, w in zip(parts, parts[1:]))
        assert list(prev.values()) == [3] * 12 and list(positions.values()) == [3] * 16
    print("checked", len(data), "records and all first-order balances")
    for clk in ["cpu", "wall"]:
        total = defaultdict(lambda: [0] * 12)
        for v in "RCMA":
            for i in range(12):
                assert sum(tab[b, i, v]["bytes"] for b in range(431)) == 209700196
                total[v][i] = sum(tab[b, i, v][clk] for b in range(431))
            print(
                clk,
                v,
                "median ms",
                round(st.median(total[v]) * 1e-6, 3),
                *[round(x / 1e6, 3) for x in total[v]],
            )
        for x, y in ["CR", "MA", "AC", "AR", "MC"]:
            s = sorted(a / b for a, b in zip(total[x], total[y]))
            print(
                x + "/" + y,
                "median, 3rd, 10th, wins",
                *[round(r, 6) for r in (st.median(s), s[2], s[9])],
                sum(r < 1 for r in s),
            )


def quant(values):
    a = list(values)
    return sum(a), min(a), st.median(a), max(a)


def costs(one, two, three):
    price, direct, live = [load(x) for x in (one, two, three)]
    assert len(direct) == len(live) == 431 * 5
    for a, b in zip(direct, live):
        for x, y in [
            ("block", "block"),
            ("k", "k"),
            ("m", "visits"),
            ("active", "active"),
            ("moving", "alias"),
            ("target", "front"),
        ]:
            assert a[x] == b[y]
        assert a["active"] <= b["written"] <= a["active"] + 1
        assert b["written"] <= 576 * 64 and b["front"] <= 28 * 64
    print("view count, sum min median max")
    for k in (1, 2, 4, 8, 16):
        full = [w for w in live if w["k"] == k]
        assert len(full) == 431
        for x, y in [("visits", 71778529), ("active", 6717577), ("alias", 539920)]:
            assert sum(w[x] for w in full) == y
        print(
            "power",
            k,
            "full totals",
            *(
                f"{v}={sum(w[v] for w in full)}"
                for v in full[0]
                if v not in ("block", "k")
            ),
        )
        large = [w for w in full if w["visits"] >= 100000]
        for v in ["written", "front", "old_pages", "physical_pages", "virtual_pages"]:
            print(v, *quant(w[v] for w in large))
        print(
            "excess virtual",
            *quant(w["virtual_pages"] - w["physical_pages"] for w in large),
        )
        if k > 4:
            continue
        for step in (0, 1, 2, 99):
            z = [
                r
                for r in price
                if r["k"] == k and r["H"] == min(step, r["depth"]) and r["m"] >= 100000
            ]
            assert len(z) == 233 and sum(w["ranking"] for w in z) == 35310
            print(
                "round",
                step,
                "pages",
                *quant(w["need"] for w in z),
                "fail",
                sum(w["need"] > w["free"] for w in z),
                "open",
                sum(w["open"] for w in z),
                "redirects",
                sum(w["redirects"] for w in z),
            )
        print(
            "block 376 need by round",
            *[w["need"] for w in price if w["k"] == k and w["block"] == 376],
        )


if __name__ == "__main__":
    if len(sys.argv) == 2:
        measure(sys.argv[1])
    else:
        costs(*sys.argv[1:])
