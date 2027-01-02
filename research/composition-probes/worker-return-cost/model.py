"""Conditional service model. No timing is run here. Independent prices for work and span."""

import csv
import heapq
import json
from collections import Counter
from statistics import mean, median

from physical import DATA
from timing import PHASES, write

DISCOUNT = 0.8359


def read(name):
    with (DATA / name).open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


lent = json.loads((DATA / "lent.json").read_text())
roles = read("roles.tsv")
assert len(roles) == 36
scan = mean(float(row["scanner"]) for row in roles) / 4
decoder = mean(sum(float(row["decoder" + str(i)]) for i in range(1, 7)) for row in roles) / 4
driver = mean(float(row["consumer"]) for row in roles) / 4
base = {(r["layout"], r["corpus"]): r for r in read("stock.tsv") if r["attempt"] == "2"}
blocks = read("blocks.tsv")
SIZES = [int(row.split()[1]) for row in (DATA / "sizes.txt").read_text().splitlines()]
assert len(SIZES) == 431 and sum(SIZES) == 209700196


def ms(*stages):
    return sum(lent["stages"][s]["cpu_ms"] for s in stages) / 4


prices = dict(
    front=ms("rank_front"),
    induction=ms("induction"),
    wire=ms("wiring"),
    chase=ms("chase_or_walk"),
    spell_settle=ms("spelling", "rle1", "crc"),
)
left = decoder - sum(prices.values())
assert left > 0
# One residual distributed by observed CPU. Do not price allocation a second time.
prices.update(
    scan=scan, caller=driver + (float(base["D", "wikidata-x4"]["cpu_ms"]) - lent["cpu_ms"]) / 4
)
LONG_NS = 8.685 * 5.3 / lent["ghz"]
demand = 0.2 * decoder / DISCOUNT


def oracle(graph):
    tot = Counter()
    for r in graph:
        if r["accepted"] == "true":
            tot.update(
                {
                    k: int(v)
                    for k, v in r.items()
                    if k not in ("case", "layout", "accepted", "place")
                }
            )
    return tot


def prices_for(tot):
    # A gift to the sweep: all row work disappears in proportion to visits.
    long = tot["longs"] * LONG_NS / 1e6
    for which in ("roots", "free"):
        frac = 1 - tot[which] / tot["m"]
        for keep in (True, False):
            gain = frac * (prices["chase"] + ms("spelling") - long * keep)
            yield dict(
                form=which,
                keep_long=int(keep),
                removed=frac,
                fixed_ms=long * keep,
                gross_ms=gain,
                worker_share=gain * DISCOUNT / decoder,
                allowance_ms=gain - demand,
                cycles_per_source=(gain - demand) * 1e6 * lent["ghz"] / tot["m"],
            )


def data(layout, name):
    return [
        {k: float(v) for k, v in b.items() if k not in ("layout", "corpus")}
        for b in blocks
        if b["layout"] == layout and b["corpus"] == name
    ]


def weights(layout):
    x = data(layout, "wikidata")
    sums = {k: sum(r[k] for r in x) for k in PHASES + ["caller", "scan"]}
    scale = {k: v / sums[k] for k, v in prices.items()}
    scale["out"] = scale["other"] = left / (sums["out"] + sums["other"])
    return scale


def shapes(layout, name):
    scale = weights(layout)
    return [{k: r[k] * v for k, v in scale.items()} for r in data(layout, name)]


def replay(
    rows, gain=None, scanner=1.0, caller=1.0, dispersion=1.0, workers=6, copies=1, lengths=None
):
    # Greedy equal servers with jobs in issue order, no preemption. Model both
    # admission checks. A place is freed *at take*, before reading the bytes.
    n = len(rows) * copies
    busy = [sum(r[k] for k in PHASES) for r in rows]
    avg = mean(busy)
    if lengths is None:
        assert len(rows) == len(SIZES)
        lengths = SIZES
    assert len(lengths) == len(rows)
    sizes = lengths * copies
    issue = job = take = 0
    producer = consumer = now = delayed = 0.0
    flowing = reading = False
    done = set()
    peak = held = high = 0
    last = -1
    events = []
    running = 0
    cap = 12 << 20
    while take < n:
        if not reading and take in done:
            if now > consumer:
                last = take
                delayed += now - consumer
            done.remove(take)
            held -= sizes[take]
            consumer = now + caller * rows[take % len(rows)]["caller"]
            reading = True
            heapq.heappush(events, (consumer, "read", take))
            take += 1
        if (
            not flowing
            and issue < n
            and issue - take < 4 * workers
            and (held < cap or issue - take < workers + 2)
        ):
            flowing = True
            producer = now + scanner * rows[issue % len(rows)]["scan"]
            heapq.heappush(events, (producer, "issue", issue))
        while job < issue and running < workers and (held < cap or job - take < workers + 2):
            j = job % len(rows)
            g = (gain or {}).get(j, 0.0)
            end = now + max(0.0, busy[j] * dispersion + (1 - dispersion) * avg - g)
            heapq.heappush(events, (end, "done", job))
            running += 1
            job += 1
        now, kind, i = heapq.heappop(events)
        if kind == "read":
            reading = False
        elif kind == "issue":
            flowing = False
            issue += 1
        else:
            done.add(i)
            running -= 1
            held += sizes[i]
            high = max(held, high)
            peak = max(peak, len(done))
    return dict(
        span=consumer, producer=producer, final_gate=last, late=delayed, peak=peak, ready_bytes=high
    )


def projections(layout, graph):
    x = shapes(layout, "wikidata")
    # Allocate the optimistic physical credit per actual removed rank.
    tot = oracle(graph)
    gain = next(prices_for(tot))["gross_ms"] * DISCOUNT
    benefit = {
        int(r["place"]): int(r["joins"]) * gain / tot["joins"]
        for r in graph
        if r["accepted"] == "true"
    }
    # No negative block times. Excess credit on one block cannot transfer.
    a = base[layout, "wikidata"]
    raw = float(a["wall_ms"])
    residual = raw - replay(x)["span"]
    for c in (1, 4):
        measured = float(base[layout, "wikidata" if c == 1 else "wikidata-x4"]["wall_ms"])
        for d in (1.0, 0.8):
            for call in (1.0, 0.7, 1.35):
                before = replay(x, caller=call, dispersion=d, copies=c)
                for arm, credit in [
                    ("packet", benefit),
                    ("minus20", {j: 0.2 * sum(r[k] for k in PHASES) for j, r in enumerate(x)}),
                    ("zero", {j: decoder for j in range(len(x))}),
                ]:
                    for factor in (1.0, 0.97, 0.90):
                        after = replay(
                            x, credit, scanner=factor, caller=call, dispersion=d, copies=c
                        )
                        yield dict(
                            layout=layout,
                            copies=c,
                            dispersion=d,
                            caller=call,
                            arm=arm,
                            scanner=factor,
                            measured=measured,
                            fixed=residual,
                            model_stock=before["span"] + residual,
                            predicted=after["span"] + residual,
                            delta=before["span"] - after["span"],
                            gate=after["final_gate"],
                            peak_blocks=max(before["peak"], after["peak"]),
                        )


def main():
    print("Physical ms per copy", scan, decoder, prices, "residual", left)
    print("20% threshold before correction", demand, "LONG ns", LONG_NS)
    print(
        "sampled unoccupied fraction",
        median(1 - float(r["scanner"]) / float(r["wall"]) for r in roles),
    )
    lengths = read("lengths.tsv")
    assert [int(b["bytes"]) for b in lengths if b["corpus"] == "wikidata"] == SIZES
    shapecheck = []
    for layout, case in base:
        rows = shapes(layout, case)
        original = replay(rows, lengths=[int(b["bytes"]) for b in lengths if b["corpus"] == case])
        observed = base[layout, case]
        shapecheck.append(
            dict(
                layout=layout,
                corpus=case,
                wall=float(observed["wall_ms"]),
                cpu=float(observed["cpu_ms"]),
                service=sum(sum(r.values()) for r in rows),
                **original,
            )
        )
        if case == "wikidata":
            print(layout, "shape", original, "penultimate", rows[-2])
    write("service_sizes.tsv", shapecheck)
    if not (DATA / "graphs.tsv").exists():
        return
    graphs = read("graphs.tsv")
    tests = []
    sensitivity = []
    counts = []
    for layout in "DJ":
        for name in ("wikidata", "wikidata-h06", "wikidata-x4"):
            group = [r for r in graphs if r["layout"] == layout and r["case"] == name]
            totals = oracle(group)
            counts.append(dict(layout=layout, corpus=name, graphs=len(group), **totals))
            if name == "wikidata":
                assert len(group) == 232 and totals["m"] == 26368392 and totals["longs"] == 1699182
                tests.extend(dict(layout=layout, **row) for row in prices_for(totals))
                sensitivity.extend(projections(layout, group))
    write("counts.tsv", counts)
    write("price.tsv", tests)
    write("exposure.tsv", sensitivity)


if __name__ == "__main__":
    main()
