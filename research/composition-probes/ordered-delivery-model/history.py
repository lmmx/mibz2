"""Independent replay of #4232 inputs, then score #4226. No target timing reads."""
import csv
import json
import subprocess
from dataclasses import replace
from functools import cache
from pathlib import Path
from statistics import mean, median

from build import TAG
from model import Block, baselines, replay

ROOT = Path("../../..")
PIN = "1812689a95111c8b0d23be76f0966479d05539f1"
PHASES = ("front", "induction", "wire", "out", "chase", "spell_settle", "other")


@cache
def archive(name):
    return subprocess.check_output(["git", "show", PIN +
        ":research/composition-probes/worker-return-cost/data/" + name], text=True)


@cache
def rows(name):
    return list(csv.DictReader(archive(name + ".tsv").splitlines(), delimiter="\t"))


def stock(layout, corpus):
    a, = [r for r in rows("stock") if r["layout"] == layout and r["corpus"] == corpus
          and r["attempt"] == "2" and int(r["rounds"]) == 60]
    return float(a["wall_ms"])


def physical(layout):
    # #4232 COSTS.md. The extra consumer charge comes from the archived
    # file vs lent CPU difference. Thus ×4 CPU is an input, not a test.
    roles = rows("roles")
    assert len(roles) == 36
    worker = mean(sum(float(r[f"decoder{i}"]) for i in range(1, 7)) for r in roles) / 4
    lent = json.loads(archive("lent.json"))
    def ms(name):
        return lent["stages"][name]["cpu_ms"] / 4

    prices = dict(front=ms("rank_front"), induction=ms("induction"), wire=ms("wiring"),
                  chase=ms("chase_or_walk"), spell_settle=ms("spelling")+ms("rle1")+ms("crc"))
    left = worker - sum(prices.values())
    x4, = [r for r in rows("stock") if r["attempt"] == "2" and r["layout"] == "D"
           and r["corpus"] == "wikidata-x4"]
    prices["scan"] = mean(float(r["scanner"]) for r in roles) / 4
    prices["caller"] = (mean(float(r["consumer"]) for r in roles) +
                        float(x4["cpu_ms"]) - lent["cpu_ms"]) / 4

    def group(name):
        return [b for b in rows("blocks") if b["layout"] == layout and b["corpus"] == name]

    x1 = group("wikidata")
    scale = {k: v / sum(float(b[k]) for b in x1) for k, v in prices.items()}
    scale["out"] = scale["other"] = left / sum(float(b["out"])+float(b["other"]) for b in x1)
    def shape(name):
        lengths = [int(r["bytes"]) for r in rows("lengths") if r["corpus"] == name]
        result = []
        for b, size in zip(group(name), lengths, strict=True):
            assert float(b["block"]) == len(result)
            p = {k: float(b[k]) * s for k, s in scale.items()}
            result.append(Block(p["scan"], sum(p[k] for k in PHASES), p["caller"], size))
        return result

    graph = [r for r in rows("graphs") if r["case"] == "wikidata"
             and r["layout"] == layout and r["accepted"] == "true"]
    m, joins, longs = (sum(int(r[k]) for r in graph) for k in ("m", "joins", "longs"))
    assert (m, m - joins, longs) == (26368392, 10822721, 1699182)
    saving = joins / m * (prices["chase"] + ms("spelling") - longs * 8.685 * 5.3 / lent["ghz"] / 1e6)
    credit = {int(r["place"]): saving * 0.8359 * int(r["joins"]) / joins for r in graph}
    return shape, credit, scale


def packet(layout):
    shape, credit, scale = physical(layout)
    x = shape("wikidata")
    control = replay(x, 6, 10)
    base = stock(layout, "wikidata")
    fixed = base - control["wall"]
    changes = {}
    for arm in ("packet", "scan", "work", "call", "joint", *PHASES):
        altered = []
        data = [b for b in rows("blocks") if b["layout"] == layout and b["corpus"] == "wikidata"]
        for i, b in enumerate(x):
            cut = credit.get(i, 0) if arm in ("packet", "joint") else 0
            if arm in PHASES:
                cut = 0.2 * float(data[i][arm]) * scale[arm]
            if arm == "work":
                cut = 0.2 * b.work
            altered.append(replace(b, work=max(0, b.work - cut),
                                   scan=b.scan * (0.9 if arm in ("scan", "joint") else 1),
                                   call=b.call * (0.8 if arm == "call" else 1)))
        after = replay(altered, 6, 10)
        gain = control["wall"] - after["wall"]
        changes[arm] = dict(gain=gain, percent=100 * gain / base, gate=after["gate"],
                            add_gain=baselines(x, 6, 10)["add"] - baselines(altered, 6, 10)["add"])
    ref, = [r for r in rows("exposure") if r["layout"] == layout and r["arm"] == "packet"
            and all(float(r[k]) == 1 for k in ("copies", "dispersion", "caller", "scanner"))]
    assert abs(changes["packet"]["gain"] - float(ref["delta"])) < 1e-5
    transfer = {}
    for name in sorted({r["corpus"] for r in rows("blocks")}):
        actual = stock(layout, name)
        pred = replay(shape(name), 6, 10, fixed=fixed)["wall"]
        transfer[name] = dict(actual=actual, pred=pred, error=100 * (pred / actual - 1))
    transfer["repeat4"] = dict(actual=stock(layout, "wikidata-x4"),
                               pred=replay(x * 4, 6, 10, fixed=fixed)["wall"])
    return dict(control=control, fixed=fixed, changes=changes, transfer=transfer)


def spread():
    directory = ROOT / "bench/competitors/2026-12-31-stream-wikidata-0.5.42"
    meta = json.loads((directory / "meta.json").read_text())
    assert meta["release_commit"] == TAG and meta["contract"] == "stream"
    calls = [r for r in map(json.loads, (directory / "runs.jsonl").read_text().splitlines())
             if r["decoder"] == "mibz2" and 2 <= r["threads"] <= 10]
    assert len(calls) == 90
    x = physical("D")[0]("wikidata")
    fixed = stock("D", "wikidata") - replay(x, 6, 10)["wall"]
    res = {}
    # src/parallel.rs trim_cell, pinned one CPU per physical core.
    for t, w in enumerate((2, 3, 3, 5, 5, 6, 6, 7, 6), 2):
        files = sorted((r for r in calls if r["threads"] == t), key=lambda r: r["round"])
        assert [r["round"] for r in files] == list(range(10))
        assert all(r["termination"] == "success" and r["hash"] == "a8830caee5c511a6"
                   and r["out"] == 209700196 and len(r["cpus"].split(",")) == t for r in files)
        res[t] = dict(workers=w, samples=[r["wall"] * 1000 for r in files],
                      overlap=replay(x, w, t, fixed=fixed)["wall"],
                      **baselines(x, w, t, fixed=fixed), unchanged=stock("D", "wikidata"))
    return res


def history():
    c = json.loads((ROOT / "research/cost-map/calibrations/v0.5.42/calibration.json").read_text())
    assert c["commit"] == TAG
    context = {}
    for mode in ("stream", "whole"):
        v = c["modes"][mode]
        context[mode] = dict(wall=v["wall_ms"], occupancy=v["parallelism"] / v["threads"],
                             chase_cpu=v["stages"]["chase_or_walk"]["cpu_ms"],
                             backend=v["counters"]["chase_or_walk"]["be_bound_pct"])
    return dict(reference=context, packet={k: packet(k) for k in "DJ"}, spread=spread())


if __name__ == "__main__":
    print(json.dumps(history(), indent=2))
