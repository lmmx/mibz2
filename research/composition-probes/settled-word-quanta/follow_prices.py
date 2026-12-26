"""F34. Pay for the restored-link sample, alternate payload and changed consumer."""

from __future__ import annotations

import argparse
import csv
import io
import json
from collections import Counter
from dataclasses import asdict

from follow_mass import ROOT
from follow_options import rules
from lab import FLAGS
from page_prices import FACTOR, PRED
from prices import ANCHOR, X1, Ledger, op, wall
from views import PRED as DISPATCH


def delivery(f, q, b):
    medium = q["probes"]
    all0 = b["head_read"]
    wide = q["continuations"]
    assert medium + wide == all0
    active = q["provisions"]
    last = q["medium_end"]
    taken = q["taken"]
    out = Counter()
    checks = medium
    if f.family == "Index":
        out.update(test=8 * medium, second_load=wide)
    elif f.family == "Length":
        out.update(test=9 * medium)
    elif f.family == "Mask":
        out.update(test=10 * medium, second_load=wide)
    elif f.family == "Branch":
        out.update(test=4 * medium, taken=4 * taken)
    elif f.family == "Within":
        out.update(test=(11 if f.cap == 126 else 10) * medium, escape=all0)
    elif f.family == "Select":
        out.update(key=2 * all0, test=8 * active)
        checks = active
    elif f.family == "Look":
        # Share one ID load with each early exit. Only exit7 can
        # lack a following ID inside that group.
        out.update(lookahead=all0, last=3 * last, test=6 * medium, second_load=wide)
        checks = all0
    elif f.family == "End":
        # No assumed overlap between skipping exit7 and a large word.
        out.update(lookahead=all0 - last, last=last, test=6 * medium, second_load=wide)
        checks = all0 - last
    elif f.family == "Two":
        out.update(test=8 * medium, second_load=wide)
    elif f.family == "Prefix":
        out.update(test=15 * medium)
    elif f.family == "Reverse":
        out.update(test=9 * medium, second_load=wide)
    elif f.family == "Side":
        out.update(test=11 * medium)
    elif f.family == "Add":
        out.update(test=10 * medium, second_load=wide)
    elif f.family == "Bias":
        out.update(test=9 * medium, second_load=wide)
    else:
        raise ValueError(f.family)
    return out, checks


def setup(f, q, p):
    # No reduction when the source or a later edit disqualifies the block.
    attempts = p["attempted"]
    short = p["medium"]
    records = q["peak_records"]
    h = q["sample_rows"]
    assert q["made"] + q["holes"] == records
    n = q["candidate_count"]
    a = Counter(
        stamp=2 * attempts + (1 if f.loc == "middle" else 0) * short,
        sentinel=2 * records,
        eligible=2 * q["lower"],
        row=7 * h,
        width=4 * h,
        long_lookup=5 * q["first_probe_long"],
        combine=3 * n,
    )
    if f.cut > 1:
        a["smaller"] = 2 * q["tested"]
    if f.band != "first":
        a["later"] = (7 if f.band == "biggest" else 4) * p["attempted_more"]
    if f.number == 2:
        a.update(
            next_row=3 * h,
            next_width=4 * h,
            next_long=5 * q["next_probe_long"],
            join=4 * q["candidate_pairs"],
        )
    if f.target in ("full", "literal"):
        a["payload"] = 5 * q["pieces"]
    else:
        a["payload"] = 9 * q["pieces"] + 3 * q["long_pieces"]
    if f.family == "Within":
        a["pack"] = 4 * q["lower"] + 3 * n
    elif f.family == "Side":
        a["side"] = 4 * records + 18 * p["active"]
    elif f.family in ("Bias", "Reverse", "Add", "Mask"):
        a["pack"] = 2 * n + q["lower"]
    elif f.family in ("Length", "Branch"):
        a["full_length"] = records
    elif f.family == "Prefix":
        a["partial"] = 2 * n
    return a


def risk(f, q):
    # Count changes of outcomes, including paid tests on failed setups.
    z = Counter(
        limits=q["fit_changes"],
        probe_width=q["lookup_changes"],
        last=q["boundary"],
        full=q["payload_changes"],
    )
    if f.cut > 1:
        z["span"] = q["fan_changes"]
    if f.number == 2:
        z["second"] = q["second_changes"]
    if f.family == "Branch":
        z["match"] = q["changed"]
    elif f.family == "Select":
        z["provision"] = q["key_changes"]
    elif f.family == "End":
        z["last"] = 0
    if f.family == "Within":
        z["too_long"] = max(0, q["lower"] - q["tested"])
    return z


def quote(p, l, f, source, parent, data):
    b = Ledger(source["output"], l)
    r = b.rates
    v = Counter(data["stats"])
    a = Counter(parent["stats"])
    q = Counter(data["meta"])
    assert p["output"] == source["output"] and p["programs"] == source["active"]
    assert a["long_visits"] - v["long_visits"] == v["fused_long"]
    assert a["short_visits"] - v["short_visits"] == v["fused_short"]
    assert a["stores_long"] - v["stores_long"] == 128 * v["fused_long"]
    assert q["probes"] + q["continuations"] == v["head_read"]
    assert q["taken"] == v["fused"]
    assert q["pieces"] == q["long_pieces"] + q["short_pieces"]
    assert q["follower_lookups"] + q["lookup_more"] == sum(
        q["samples_" + k] for k in ("l1", "l2", "l3")
    )
    u, c, h, m = r["issue"], r["clk"], r["hot"], r["copy"]
    free = dict(short=v["fused_short"] * r["short"], long=v["fused_long"] * r["long"])
    path = parent["issues"][l] - data["issues"][l]
    heads = a["head_read"] - v["head_read"]
    grant = max(0, path) * u + max(0, heads) * r["miss"] * DISPATCH[8]
    saved = dict(grouped=FACTOR * min(sum(free.values()), grant))
    before = setup(f, q, source)
    after, checks = delivery(f, q, v)
    exposed = risk(f, q)
    other = Counter(
        exact_short=13 * q["exact_short_extra"],
        exact_long=36 * q["exact_long_extra"],
        exact_calls=12 * q["exact_calls_extra"],
        more_paths=max(0, -path),
    )
    costs = {
        "prepare": sum(before.values()) * u,
        "decode": sum(after.values()) * u,
        "tail": sum(other.values()) * u,
    }
    costs["more exits"] = max(0, -heads) * DISPATCH[8] * r["miss"]
    costs["source slot"] = source["medium"] * (4 if f.cut == 1 else 8) * m
    costs["new space"] = (
        q["peak_records"] * f.extra * m + min(20, source["active"]) * q["peak_bytes"] * r["zero"]
    )
    copies = 16 * q["pieces"] if f.target == "full" else q["candidate_bytes"]
    costs["payload"] = copies * (h + m)
    costs["descriptor"] = (q["first_probe_long"] + q["next_probe_long"]) * r["l1"] + q[
        "pieces"
    ] * r["l1"]
    costs["ID loads"] = checks * (2 * f.number) * h
    costs["head bytes"] = v["head_read"] * f.extra * h
    costs["split loads"] = (q["split4"] * 0.25 * c + q["line4"] * r["l1"]) / 4
    costs["branch"] = PRED * sum(exposed.values()) * r["miss"]
    loads = 0
    serial = 0
    for tier, name in zip(("l1", "l2", "l3"), ("l1_32k", "l2_128k", "l3_1m"), strict=True):
        n = q["samples_" + tier]
        loads += n * op("rand_hop_mlp_open_" + tier)
        serial += n * op("rand_hop_" + name)
    costs["links"] = loads
    if f.family == "Side":
        costs["indirection"] = q["probes"] * r["l1"]
    b.price(
        f.key,
        f.label,
        free,
        saved,
        costs,
        f.family,
        "Only actual in-page consumption can end the current visit",
    )
    charge = b.entries[f.key]
    scale = X1 / source["output"] / 1e6
    rm = p["removed"] + charge["cost"]["removed"]
    ad = p["added"] + charge["cost"]["added"]
    total = ANCHOR - wall(rm, ad)
    delta = total - p["estimate"]
    assert delta <= charge["free_ms"] + 1e-9

    def gain(debit):
        return ANCHOR - wall(rm, ad + debit * scale) - p["estimate"]

    return dict(
        rule=asdict(f),
        issues=path,
        heads=heads,
        setup=before,
        consumer=after,
        other=other,
        exposure=exposed,
        grant=grant,
        charge=charge,
        checks=int(checks),
        skipped=v["fused_long"] + v["fused_short"],
        long=v["fused_long"],
        peak=q["peak_bytes"],
        forecast=delta,
        total=total,
        parent=p["estimate"],
        removed=rm,
        added=ad,
        read=p["read"],
        products=p["products"],
        high=gain((1 - PRED) * sum(exposed.values()) * r["miss"]),
        serial=gain(serial - loads),
        stress=ANCHOR - wall(0.9 * rm, 1.25 * ad),
        break_even=(charge["cost"]["removed"] - charge["cost"]["added"]) / (scale * u),
        no_test=gain(-costs["decode"]),
    )


def order(cells):
    def merit(k):
        values = [cells[l][k]["forecast"] for l in FLAGS]
        return (-min(values), -max(values), cells["D"][k]["peak"], k)

    all0 = sorted(cells["D"], key=merit)
    leaders = {}
    for key in all0:
        item = cells["D"][key]
        if min(cells[l][key]["no_test"] for l in FLAGS) > 0 and merit(key)[0] <= 0.20:
            leaders.setdefault(item["rule"]["family"], key)
    lead = list(leaders.values())
    chosen = lead[:2]
    if len(lead) > 2 and merit(lead[2])[0] < 0 and merit(lead[2])[0] - merit(lead[0])[0] <= 0.02:
        chosen.append(lead[2])
    return dict(ranked=all0, leaders=leaders, selected=chosen)


def sheet(cells, ordered):
    output = io.StringIO()
    w = csv.writer(output, delimiter="\t", lineterminator="\n")
    w.writerow(
        "id family visits long peak free_D free_J charged_x1 D J high_D high_J serial_D serial_J total_D total_J stress_D stress_J note".split()
    )
    for k in ordered:
        a = cells["D"][k]
        b = cells["J"][k]
        assert (
            a["charge"]["cost"]["added"] == b["charge"]["cost"]["added"]
            or a["issues"] <= 0
            or b["issues"] <= 0
        )
        numbers = [x["charge"]["free_ms"] for x in (a, b)] + [a["charge"]["cost"]["added"]]
        for z in ("forecast", "high", "serial", "total", "stress"):
            numbers.extend([x[z] for x in (a, b)])
        w.writerow(
            [
                k,
                a["rule"]["family"],
                a["skipped"],
                a["long"],
                a["peak"],
                *[f"{v:.8f}" for v in numbers],
                a["rule"]["label"],
            ]
        )
    return output.getvalue()


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", default="train", choices=("train", "held", "c07", "c06"))
    a = p.parse_args()
    s = a.split
    data = json.loads((ROOT / f"events-{s}.json").read_bytes())
    control = json.loads((ROOT.parent / f"f27/base-{s}.json").read_bytes())
    cells = {
        l: {
            f.key: quote(
                control[l]["before"], l, f, data["source"], data["parent"], data["options"][f.key]
            )
            for f in rules()
            if f.key in data["options"]
        }
        for l in FLAGS
    }
    if s == "train":
        assert len(cells["D"]) == len(rules())
        selection = order(cells)
        print(selection["leaders"], selection["selected"])
        (ROOT / "choice.json").write_text(json.dumps(selection, indent=1, sort_keys=True) + "\n")
        ordered = selection["ranked"]
    else:
        ordered = json.loads((ROOT / "choice.json").read_bytes())["selected"]
        assert set(ordered) == set(cells["D"])
    (ROOT / f"prices-{s}.json").write_text(json.dumps(cells, indent=1, sort_keys=True) + "\n")
    text = sheet(cells, ordered)
    (ROOT / f"prices-{s}.tsv").write_text(text)
    print("\n".join(text.splitlines()[:5]))
