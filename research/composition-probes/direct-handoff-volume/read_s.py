#!/usr/bin/env python3
"""Reconcile all S arms, including the observation boundary and the unmodified paths."""
import argparse
from collections import Counter, defaultdict
import csv
from pathlib import Path
import re
import subprocess
import sys

from inputs import PRIMARY, GUARDS, digest
from local import LAYOUTS, ARMS, COUNTED
from stage import ROOT

EVENTS = ("Ir", "Bc", "Bcm", "Bi", "Bim")
SIZES = {"wikidata": 431, "wikidata-x4": 1724, "held-256": 256, "wikidata-distinct": 3532}
DYNAMIC = ("recovered", "keys", "probes")
WIRE = "wire_fwd_edges::<1008, 1024>"
OLD = "wire_fwd_edges_aa::<1008, 1024>"
PLAIN = "wire_fwd_edges_plain_avx2::<1008, 1024>"
SPARSE = "sparse::recover"
BOUNDARY = "handoff_wire"


def match(a, b):
    subprocess.run(["cmp", a, b], check=True)


def parse_blocks(path):
    with path.open() as f:
        for i, row in enumerate(csv.DictReader(f, delimiter=" ")):
            r = {k: v if k in ("route", "crc") else int(v) for k, v in row.items()}
            assert i == r["block"] and r["end"] > r["bit"]
            assert r["recovered"] <= r["ranks"] <= 1
            assert r["probes"] <= r["keys"]
            yield r


def stable(row):
    return {k: v for k, v in row.items() if k not in DYNAMIC}


def group(rows):
    return Counter({k: sum(r[k] for r in rows) for k in rows[0]
                    if k not in ("route", "crc", "level", "bit", "end", "block")})


def pair(out, item, layouts):
    reference = None
    seen = {}
    for layout in layouts:
        folder = out / f"blocks-{layout}"
        paths = [folder/f"{item}-{a}" for a in ARMS]
        for arm, path in zip(ARMS, paths):
            if arm in seen:
                match(path, seen[arm])
            else:
                seen[arm] = path
        before, after = [list(parse_blocks(p)) for p in paths]
        assert len(before) == len(after) and len(after) == SIZES.get(item, len(after))
        assert all(not any(r[k] for k in DYNAMIC) for r in before)
        assert list(map(stable, before)) == list(map(stable, after))
        assert sum(r["len"] for r in after) == (out.parent/"inputs"/f"{item}.raw").stat().st_size
        reference = after
    print("blocks", item, len(reference), "matching", "+".join(layouts),
          "base", digest(seen["base"]), "s", digest(seen["s"]))
    print("routes", *(f"{x}={n}" for x, n in sorted(Counter(r["route"] for r in reference).items())))
    c = group(reference)
    print("counts", *(f"{k}={v}" for k, v in c.items()))
    reached = [r for r in reference if r["recovered"]]
    rest = [r for r in reference if not r["recovered"]]
    if reached:
        d = group(reached)
        print(f"aa/bands {d['aa']/d['bands']:.6f} keys/baseline {d['keys']/d['baseline_keys']:.6f}",
              f"partition/block {d['probes']/d['recovered']:.3f}")
    print("untouched", len(rest), "bytes", sum(r["len"] for r in rest))
    return reference


def prices(rows):
    sys.path.insert(0, str(ROOT/"research"/"cost-map"))
    from plan import CostPlanner, apply_composition_overlap
    cm = CostPlanner(release="0.5.35")
    t = cm._base_stage_table("10t_direct")["wiring"]
    plain = cm._base_stage_table("10t_par_fused")["wiring"]
    with (ROOT/"research"/"cost-map"/"results"/"block-costs.tsv").open() as f:
        prior = list(csv.DictReader(f, delimiter="\t"))
    assert len(prior)*4 == len(rows)
    for r, p in zip(rows, prior*4):
        assert r["len"] == int(p["out_bytes"])
    for full in [True, False]:
        ordinary = [p for r, p in zip(rows, prior*4)
                    if not r["recovered"] and int(p["is_open"]) == int(full)]
        totals = {k: sum(int(p[k]) for p in ordinary)
                  for k in ("m", "bands", "huff_syms", "out_bytes", "num_pages", "rle1_runs")}
        print("ordinary", "open" if full else "small", len(ordinary), totals,
              f"wiring-proxy-ms={t['ns']*totals['m']/1e7:.6f}")
    n_full = sum(int(p["is_open"]) for p in prior) * 4
    a = group([r for r in rows if r["recovered"]])
    n = a["recovered"]
    f = n / n_full
    assert t["unit_key"] == plain["unit_key"] == "m"
    gross = (t["ns"] - plain["ns"]) * cm.c4["m"] / 1e7 * f
    print(f"reach {n}/{n_full} {f:.6f} projected gross-ms {gross:.6f}")
    paid = {}
    for k in ["probes", "keys"]:
        charge = (6*a[k] + 6*a["aa"] + 2*256*n)/1e7 + 0.025
        net = gross - charge
        paid[k] = net
        adj, _ = apply_composition_overlap(125.7675, 125.7675 - net)
        print(f"charge {k}-ms {charge:.6f} net-ms {net:.6f} adjusted-ms {adj:.6f}",
              f"ratio {adj/125.7675:.6f}")
    return f >= .90 and paid["probes"] > 0


def vector(values):
    assert 1 <= len(values) <= len(EVENTS)
    return Counter(dict(zip(EVENTS, map(int, values))))


def cost(v):
    return v["Ir"] + 12*v["Bcm"]


def counters(path, arm, n):
    lines = (path/"ir").read_text().splitlines()
    trace = (path/"trace").read_text()
    assert "creator: callgrind-3.24.0" in lines
    assert "positions: line" in lines
    assert "events: " + " ".join(EVENTS) in lines
    assert "desc: Trigger: Program termination" in lines
    totals, summary = (next(vector(l.split()[1:]) for l in lines if l.startswith(name))
                       for name in ("totals:", "summary:"))
    logged = vector(re.search(r"Collected : ([0-9 ]+)", trace)[1].split())
    assert summary == totals == logged
    names, calls = {}, Counter()
    inclusive = defaultdict(Counter)
    for line in lines:
        m = re.match(r"c?fn=\((\d+)\) (.+)$", line)
        if m:
            names[m[1]] = m[2]
    for i, line in enumerate(lines):
        ident = re.match(r"cfn=\((\d+)\)", line)
        if not ident:
            continue
        name = names[ident[1]]
        for key in (BOUNDARY, WIRE, OLD, PLAIN, SPARSE):
            if name.endswith(key):
                assert lines[i+1].startswith("calls=")
                calls[key] += int(lines[i+1].split()[0].split("=")[1])
                inclusive[key].update(vector(lines[i+2].split()[1:]))
    assert calls[BOUNDARY] == calls[WIRE] == n
    assert inclusive[BOUNDARY] == summary
    # Callgrind can report an edge traversal during disabled collection
    # (the baseline's extra ordinary AA call). Use bracketed events.
    active, inactive = (OLD, PLAIN) if arm == "base" else (PLAIN, OLD)
    assert calls[active] >= n and cost(inclusive[inactive]) == 0
    assert calls[SPARSE] == (0 if arm == "base" else n)
    assert 0 < cost(inclusive[active]) <= cost(inclusive[WIRE])
    assert 0 < cost(inclusive[WIRE]) + cost(inclusive[SPARSE]) <= cost(summary)
    print(arm, "events", *[summary[k] for k in EVENTS],
          "boundary", n, active, calls[active], "wire-score", cost(inclusive[WIRE]),
          "recover-score", cost(inclusive[SPARSE]), "score", cost(summary))
    return summary, inclusive[SPARSE]


def compare(out, rows, layout, item):
    reached = [r for r in rows if r["recovered"]]
    data = group(reached)
    print("pair", layout, item, "Ir Bc Bcm Bi Bim")
    raw = out.parent/"inputs"/f"{item}.raw"
    readings = []
    for arm in ARMS:
        path = out/f"count-{layout}-{arm}-{item}"
        match(raw, path/"raw")
        readings.append(counters(path, arm, len(reached)))
    (base, _), (trial, part) = readings
    r = {k: trial[k]/base[k] for k in EVENTS[:3]}
    key = data["keys"]/data["baseline_keys"]
    score = cost(trial)/cost(base)
    gross = cost(base) - cost(trial) + cost(part)
    share = cost(part)/gross if gross > 0 else None
    passes = key < .5 and r["Ir"] <= .85 and score <= .90
    print("ratios", *(f"{k}={v:.6f}" for k, v in r.items()),
          f"keys={key:.6f} paid={score:.6f}",
          f"recover/gross={share:.6f}" if share is not None else "gross<=0",
          "filter", passes)
    print("forecast-range", "Ir", .52 <= r["Ir"] <= .78, "Bcm", .55 <= r["Bcm"] <= 1.05,
          "keys", key < .30 if item == "wikidata" else key <= .45)
    return passes, share is not None and share >= .5


def public(out, layouts):
    baseline = out/f"errors-{layouts[0]}"/"base"
    n = len((out.parent/"inputs"/"cases.tsv").read_text().splitlines())
    assert n >= 1500
    for layout in layouts:
        for arm in ARMS:
            path = out/f"errors-{layout}"/arm
            match(path, baseline)
            match(path.with_suffix(".raw"), baseline.with_suffix(".raw"))
            suffix = f"{layout}-{arm}"
            native = (out/f"policy-native-{suffix}").read_text()
            policy = re.search(r"\d+ cores of \d+ CPUs", native)
            if not policy:
                assert "1 passed; 0 failed" in native
            witness = (out/f"programs-{suffix}").read_text()
            assert "1 passed; 0 failed" in witness
            print(layout, arm, "native topology", policy[0] if policy else "passed",
                  "consistent affinity, x4 witness passed")
            lib = (out/f"consistent-{suffix}").read_text()
            lines = [l for l in lib.splitlines() if l.startswith("test result:")]
            assert len(lines) == 1 and lines[0].startswith("test result: ok.")
            print(layout, arm, "lib", " ".join(lines[0].split("; finished")[0].split()[3:]))
            if arm == "s":
                assert re.search(r"open::sparse::tests::.*\.\.\. ok", lib)
    counts = Counter()
    lines = baseline.read_text().splitlines()
    assert len(lines) == n
    for i, line in enumerate(lines):
        index, status, details = line.split(maxsplit=2)
        assert int(index) == i and status in ("ok", "error")
        counts[status if status == "ok" else details.split()[0]] += 1
    print("mutants", n, "matching", "+".join(layouts), dict(counts))
    print("outcomes", digest(baseline), "framed-bytes", digest(baseline.with_suffix(".raw")))
    for item in PRIMARY + GUARDS:
        expected = out/f"valid-{layouts[0]}"/f"{item}-base"
        rows = expected.read_text().splitlines()
        assert len(rows) == (7 if item == "wikidata" else 5 if item in PRIMARY else 2)
        for layout in layouts:
            for arm in ARMS:
                path = out/f"valid-{layout}"/f"{item}-{arm}"
                match(path, expected)
        print("public", item, *(line.split()[1] for line in rows), rows[0].split()[-1])


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("root", type=Path)
    cli.add_argument("--layouts", choices=LAYOUTS, nargs="+", default=LAYOUTS)
    cli.add_argument("--part", choices=["blocks", "count", "public"])
    a = cli.parse_args()
    out = a.root / "out"
    stages = [a.part] if a.part else ["blocks", "count", "public"]
    rows = {}
    if "blocks" in stages:
        for item in PRIMARY + GUARDS:
            rows[item] = pair(out, item, a.layouts)
        print("paper-charge-filter", prices(rows["wikidata-x4"]))
    if "count" in stages:
        results = []
        for layout in a.layouts:
            for item in COUNTED:
                if item not in rows:
                    rows[item] = pair(out, item, a.layouts)
                results.append(compare(out, rows[item], layout, item))
        print("all-collected-cells-pass", all(p for p, _ in results),
              "any-recover-at-least-half", any(r for _, r in results))
    if "public" in stages:
        public(out, a.layouts)


if __name__ == "__main__":
    main()
