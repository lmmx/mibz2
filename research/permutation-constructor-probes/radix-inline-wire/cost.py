"""An executable cost-map extension for radix literal chains.

Number rows in construction order. Let p be the original successor
permutation. If i prepends its literal to the already complete short word
at j=p(i), mark j for deletion. Its whole old path is taken in one step.
Only an earlier j < i can be marked. An index can be marked once because
p is injective. Hence the marked edges are disjoint directed paths.
Every p-cycle has a surviving head (its last constructed row suffices).
On the surviving heads the new map is precisely the first return of p.
Following it emits the same concatenation in forward order. Other slots
retain suffix records and are never visited. Protecting a root by giving it
a non-extendible code makes it a surviving head in every construction order.

The cut is the number of successful prepends, NOT the sum of the lengths
of all materialised suffixes minus one. If H_j counts visited code lengths
j, including opaque records as one original edge, the exact identities are

    m = H_opaque + H_1 + 2 H_2 + 3 H_3
    cuts = H_2 + 2 H_3
    visited = m - cuts.

The code 16 + d + 16*c prepends digit d to a tail code c.
For c<16 this gives 16..271 and for c<272 it gives 16..4367.
The boundary is disjoint from opaque codes 4368+raw. Every short code
decodes uniquely by mod 16 and (code-16)//16. There is no step through a
nonliteral, hence every LONG visit and every output byte is unchanged.
"""
import csv
from collections import Counter
from itertools import permutations, product
from pathlib import Path
import statistics
import sys

HERE = Path(__file__).resolve().parent
MAP = HERE.parents[1] / "cost-map"
sys.path.insert(0, str(MAP))
from plan import CostPlanner, IdeaSpec

MODE = "10t_direct"


def expand(c):
    if c >= 4368:
        return (c - 4368,)
    if c < 16:
        return (c,)
    return (c % 16,) + expand((c - 16) // 16)


def validate():
    for c in range(272):
        for d in range(16):
            assert expand(16 + d + 16 * c) == (d,) + expand(c)
    checked = 0
    # Renaming by arrival order covers every wire order. Each position
    # is either opaque (also models a protected anchor) or extendible.
    for n in range(1, 7):
        for p in permutations(range(n)):
            for active in product((False, True), repeat=n):
                for cap in (16, 272):
                    q = list(p)
                    code = [None] * n
                    removed = set()
                    for i, j in enumerate(p):
                        code[i] = i if active[i] else 4368 + i
                        if active[i] and j < i and code[j] < cap:
                            code[i] = 16 + i + 16 * code[j]
                            q[i] = q[j]
                            assert j not in removed
                            removed.add(j)
                    heads = set(range(n)) - removed
                    assert {q[h] for h in heads} == heads
                    seen = []
                    for h in heads:
                        x = h
                        for d in expand(code[h]):
                            assert d == x
                            seen.append(x)
                            x = p[x]
                        assert x == q[h]
                    assert sorted(seen) == list(range(n))
                    checked += 1
    return checked


def read_rows(path):
    with (MAP / "results/block-costs.tsv").open() as f:
        blocks = [b for b in csv.DictReader(f, delimiter="\t") if int(b["is_open"])]
    rows = [list(map(int, line.split())) for line in path.read_text().splitlines()]
    assert len(rows) == len(blocks) == 233
    for row, b in zip(rows, blocks, strict=True):
        m, bands, dictionary, bits, mark = row[:5]
        assert len(row) == 49 and min(row[13:]) > 0
        assert (m, bands) == (int(b["m"]), int(b["bands"]))
        assert 0 <= mark < m <= (1 << bits)
        assert dictionary + 4368 < min(65535, (2**32 - 1) >> bits)
        for i in (5, 9):
            opaque, single, pair, triple = row[i:i+4]
            assert opaque + single + 2 * pair + 3 * triple == m
            assert i == 5 or triple == 0
    return rows


def estimate(planner, fraction, ratio, wire_ns):
    # m is still physically wired. Changing m globally would also bill
    # fewer Pass 1 stores and a fictitious cache shrink. Apply only the
    # price-equivalent drop in chase and the row part of spelling.
    w = planner._base_stage_table(MODE)["spelling"]["weights"]["m"]
    extra = wire_ns * (ratio - 1) * planner.c1["m"] / 1e6
    spec = IdeaSpec(
        name="radix-inline-wire",
        price_deltas={"chase_or_walk": f"{1 - fraction}x", "spelling": f"{1 - fraction*w}x"},
        extra_ms_x1=extra,
        chase_l2_curvature=False,
    )
    answer = planner.predict(spec, MODE)
    for key, stage in answer["stages"].items():
        if key not in {"chase_or_walk", "spelling"}:
            assert stage["delta_ms"] == 0, key
    return answer["delta"]["wall_pct"]


def report(directory):
    planner = CostPlanner(release="0.5.35")
    print("Exhaustive cases", validate())
    with (MAP / "results/all-corpora-blocks.tsv").open() as f:
        panel = list(csv.DictReader(f, delimiter="\t"))
    print("10T Open", Counter(b["corpus"] for b in panel if int(b["is_open_10t"])))
    print("Blocks", Counter(b["corpus"] for b in panel))
    previous = None
    print("build split arm m H0 H1 H2 H3 cuts pct base_ms arm_ms ratio free% .294% .453%")
    for name in ("default", "jcc32"):
        rows = read_rows(directory / (name+".tsv"))
        signature = [r[:13] for r in rows]
        assert previous is None or signature == previous
        previous = signature
        for split, sample in (("train",rows[:117]), ("held",rows[117:]), ("all",rows)):
            m = sum(r[0] for r in sample)
            times = [sum(statistics.median(r[13+i::3]) for r in sample)/1e6 for i in range(3)]
            for arm, pos in enumerate((5,9), 1):
                hist = [sum(r[pos+k] for r in sample) for k in range(4)]
                cuts = hist[2]+2*hist[3]
                ratio = times[arm]/times[0]
                gains = [estimate(planner, cuts/m, ratio, ns) for ns in (0, .294, .453)]
                print(name,split,4-arm,m,*hist,cuts,
                      *(f"{x:.4f}" for x in (100*cuts/m,times[0],times[arm],ratio,*gains)))


if __name__ == "__main__":
    report(Path(sys.argv[1]) if len(sys.argv) > 1 else HERE)
