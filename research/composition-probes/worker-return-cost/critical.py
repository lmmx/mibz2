"""Check the max-plus form of the ordered waits on each existing trace.

Sensitivity after the frozen stop. Do not use these diagnostics for selection.
"""

import gzip
from collections import defaultdict
from statistics import median

from model import (
    DISCOUNT,
    PHASES,
    decoder,
    left,
    oracle,
    prices,
    prices_for,
    read,
    replay,
)
from physical import DATA
from timing import parse, write


def fixed_starts(path, service, fractions, agg):
    t = defaultdict(dict)
    with gzip.open(path, "rt") as f:
        for line in f:
            _, ns, _, name, place = line.split()
            if name in ("wait", "take", "ready", "start"):
                t[int(place)][name] = int(ns) / 1e6
    # From the first request until the final request. Leave EOF and drop alone.
    # w[i+1] = max(w[i], ready[i]) + cost[i]. Unroll in reverse to expose
    # the block setting the maximum and its margin over the next constraint.
    n = len(service)
    tail = 0.0
    terms = []
    for i in reversed(range(n)):
        r = t[i]
        tail += t[i + 1]["wait"] - max(r["ready"], r["wait"])
        terms.append((r["ready"] + tail, i, r["ready"] - r["start"]))
    terms.append((t[0]["wait"] + tail, -1, 0.0))
    terms.sort(reverse=True)
    finish, gate, _ = terms[0]
    assert abs(finish - t[n]["wait"]) < 1e-6
    rows = service + [dict.fromkeys(PHASES, 0.0)]

    def gain(credit):
        return finish - max(val - min(cap, credit(i, rows[i])) for val, i, cap in terms)

    direct20 = gain(lambda i, s: 0.2 * sum(s[p] for p in PHASES))
    assert abs(direct20 - agg["earlier20"]) < 1e-6
    # Deliberately over-credit every spelling and verification cost, even LONG,
    # in proportion to the measured joins on that same block. No correction.
    packet = gain(lambda i, s: fractions.get(i, 0.0) * (s["chase"] + s["spell_settle"]))
    return dict(
        gate=gate,
        margin=finish - terms[1][0],
        gate_rows=rows[gate].get("m", 0),
        gate_cpu=sum(rows[gate][p] for p in PHASES),
        direct20=direct20,
        packet_gift=packet,
        **{"free_" + p: gain(lambda i, s: s[p]) for p in PHASES},
    )


def rescale(rows):
    # Hold physical stage totals exactly fixed, vary the distribution over
    # blocks using one whole observed call at a time. No wall fit.
    scale = {k: v / sum(r[k] for r in rows) for k, v in prices.items()}
    scale["out"] = scale["other"] = left / sum(r["out"] + r["other"] for r in rows)
    result = [{k: r[k] * v for k, v in scale.items()} for r in rows]
    assert abs(sum(r[k] for k in PHASES for r in result) - decoder) < 1e-6
    return result


def main():
    graphs = read("graphs.tsv")
    fixed, stress = [], []
    for layout in "DJ":
        for corpus in ("wikidata", "wikidata-h06"):
            g = [r for r in graphs if r["layout"] == layout and r["case"] == corpus]
            fractions = {int(r["place"]): int(r["joins"]) / int(r["m"]) for r in g}
            for trial in range(10):
                key = dict(layout=layout, corpus=corpus, trial=trial)
                path = DATA / "traces" / f"{layout}-{corpus}-{trial}.gz"
                agg, rows = parse(path)
                assert set(fractions) == {r["block"] for r in rows if r["m"]}
                fixed.append(dict(**key, **fixed_starts(path, rows, fractions, agg)))
                if corpus != "wikidata":
                    continue
                x = rescale(rows)
                tot = oracle(g)
                gain = next(prices_for(tot))["gross_ms"] * DISCOUNT
                credit = {int(r["place"]): int(r["joins"]) * gain / tot["joins"] for r in g}
                before = replay(x)
                after = replay(x, credit)
                zero = replay(x, dict.fromkeys(range(len(x)), decoder))
                stress.append(
                    dict(
                        **key,
                        span=before["span"],
                        gate=before["final_gate"],
                        peak=before["ready_bytes"],
                        packet_gain=before["span"] - after["span"],
                        zero_gain=before["span"] - zero["span"],
                    )
                )
            group = fixed[-10:]
            print(layout, corpus, "observed last gates", [r["gate"] for r in group])
            print("median optimistic fixed-start credit", median(r["packet_gift"] for r in group))
        values = [r["packet_gain"] for r in stress[-10:]]
        print(
            layout,
            "individual shape gains (min median max)",
            min(values),
            median(values),
            max(values),
        )
    write("critical.tsv", fixed)
    write("stress.tsv", stress)


if __name__ == "__main__":
    main()
