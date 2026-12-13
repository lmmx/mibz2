"""Report matched logical traffic and per-block tails from check.cpp's CSV."""

import csv
import sys


def price(row, count, record=16, probe=4):
    checkpoints = (row["r"] - 1) // row["B"]
    source_bytes = row["index_bytes"] - 4 * checkpoints
    reads = row["fourth_runs"] + (row["count_runs"] if count else 0)
    words = row["fourth_dir_words"] + (row["count_dir_words"] if count else 0)
    baseline = row["r"] * ((row["n"] >= 4) + int(count and row["k"] > 0))
    cost = reads * record + words * probe + row["index_bytes"] + source_bytes
    return cost, baseline * record


def report(rows):
    def total(key):
        return sum(x[key] for x in rows)

    b = rows[0]["B"]
    print(f"B={b}  blocks={len(rows)}  starts={total('k')}")
    checkpoints = sum((x["r"] - 1) // b for x in rows)
    print("  checkpoint groups / source bytes / payload bytes / peak payload / peak reserved:",
          checkpoints, total("index_bytes") - 4 * checkpoints, total("index_bytes"),
          max(x["index_bytes"] for x in rows), max(x["reserved_bytes"] for x in rows))
    for phase in ("fourth", "count"):
        print(f"  {phase}: queries / run reads / independent run reads / directory word reads:",
              *(total(f"{phase}_{key}") for key in ("queries", "runs", "scalar", "dir_words")))
    for count in (False, True):
        name = "fourth + count" if count else "fourth"
        pairs = [(x, *price(x, count)) for x in rows]
        paid = sum(p for _, p, _ in pairs)
        base = sum(s for _, _, s in pairs)
        large = [e for e in pairs if e[0]["n"] >= 65536]
        print(f"  {name}: priced / baseline = {paid} / {base} = {paid / base:.4f};",
              "wins / ties / losses", sum(p < s for _, p, s in pairs),
              sum(p == s for _, p, s in pairs), sum(p > s for _, p, s in pairs))
        print("    233 large wins:", sum(p < s for _, p, s in large))
        for tag, pop, metric in (("max ratio", pairs, lambda p, s: p / s),
                                 ("max extra bytes", pairs, lambda p, s: p - s),
                                 ("max large ratio", large, lambda p, s: p / s)):
            x, p, s = max((e for e in pop if e[2]), key=lambda e: metric(e[1], e[2]))
            print(f"    {tag}: block={x['block']} n={x['n']} r={x['r']} {p}/{s}={p/s:.3f}")
        values = []
        for width in (4, 8, 12, 16):
            sums = [price(x, count, record=width) for x in rows]
            values.append(f"{sum(p for p, _ in sums) / sum(s for _, s in sums):.3f}")
        print("    cost ratios at 4/8/12/16 bytes per run:", " ".join(values))
        words = total("fourth_dir_words") + (total("count_dir_words") if count else 0)
        print("    break-even bytes per directory word read with a 16-byte run:",
              f"{(base - paid + 4 * words) / words:.2f}")
    early = total("early_join_runs")
    fourth_read = sum(x["r"] for x in rows if x["n"] >= 4)
    reference = 16 * (fourth_read + early)
    hybrid = sum(price(x, False)[0] for x in rows) + 16 * early
    # Route blocks with at most 512 runs through the full scan. A decision at
    # histogram close must still pay for any snapshots taken before the switch.
    gated = 0
    for x in rows:
        if x["r"] <= 512:
            copy_bytes = 2 * x["index_bytes"] - 4 * ((x["r"] - 1) // b)
            gated += price(x, False)[1] + copy_bytes
        else:
            gated += price(x, False)[0]
        gated += 16 * x["early_join_runs"]
    maximum = max(rows, key=lambda x: x["early_join_runs"])
    print(f"  early physical count join: {early} runs, worst {maximum['early_join_runs']} "
          f"on block {maximum['block']}")
    print(f"  sampled fourth + early join versus full scan + early join: "
          f"{hybrid}/{reference} = {hybrid/reference:.4f}")
    print(f"  same hybrid, full scan when r <= 512, with sunk checkpoints: "
          f"{gated}/{reference} = {gated/reference:.4f}")


with open(sys.argv[1]) as f:
    data = [{k: int(v) for k, v in row.items()} for row in csv.DictReader(f)]
assert len(data) == 3 * 431
for spacing in (64, 256, 1024):
    group = [row for row in data if row["B"] == spacing]
    assert [row["block"] for row in group] == list(range(431))
    assert sum(row["k"] for row in group) == 12029
    assert sum(row["r"] for row in group) == 15148086
    if spacing != 64:
        print()
    report(group)
