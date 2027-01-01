"""Replay without requiring binaries, git history or benchmark files."""
import csv
import json
import math
from pathlib import Path
from random import Random
from statistics import median
import sys

P = Path(__file__).parent
manifest = json.loads((P/"files.json").read_text())


def ci(x):
    rng = Random(4201)
    rep = sorted(median(rng.choices(x, k=len(x))) for i in range(10000))
    return median(x), rep[249], rep[9749]


def ratios(pairs, a, b):
    def ratio(key):
        d = [(key(r[a]), key(r[b])) for r in pairs]
        return [x/y for x, y in d if y] or [math.nan]
    wall = ci(ratio(lambda x:x["ns"]))
    cpu = median(ratio(lambda x:x["user"]+x["sys"]))
    rss = median(ratio(lambda x:x["rss"]))
    def med(k, name):
        return median(p[k][name] for p in pairs)
    vals = [f"{med(k, 'ns')/1e6:.3f}" for k in (b, a)]
    return [a+"/"+b, *vals, *(f"{x:.5f}" for x in (*wall, cpu, rss)),
            *(f"{med(k, field):g}" for field in ("user", "sys", "rss", "minflt") for k in (b, a))]


def score(series):
    config = json.loads((P/"evidence"/(series+".json")).read_text())
    arms = config["arms"].split(",")
    keys = {}
    rows = list(csv.DictReader((P/"evidence"/(series+".tsv")).open(), delimiter="\t"))
    for r in rows:
        c = r["cell"], r["mode"], r["w"], r["layout"]
        idx = c, int(r["round"]), r["arm"]
        assert idx not in keys and r["arm"] in arms
        assert int(r["size"]) == manifest[c[0]][2] and int(r["ns"]) > 0
        keys[idx] = {k:int(r[k]) for k in "order ns user sys rss minflt size fallback".split()}
    print("cell mode w layout pairs contrast base_ms arm_ms ratio lo hi ticks rss u0 u1 s0 s1 rss0 rss1 faults0 faults1")
    for spec in config["cells"]:
        name, mode, w, n = spec.split(":")
        for layout in "DJ":
            c = name, mode, w, layout
            pairs = [{a:keys.pop((c, i, a)) for a in arms} for i in range(int(n))]
            for p in pairs:
                assert sorted(x["order"] for x in p.values()) == list(range(len(arms)))
            if int(n) == 1:
                print(*c, "exact", *[p[a]["fallback"] for a in arms])
                continue
            assert int(n) >= 8
            for a in arms:
                assert sorted(p[a]["order"] for p in pairs) == sorted(list(range(len(arms))) * (int(n)//len(arms)))
            for a in arms[1:]:
                print(*c, n, *ratios(pairs, a, arms[0]))
            if len(arms) == 4:
                x, a, b, ab = arms
                for ref in (a,b):
                    print(*c, n, *ratios(pairs, ab, ref))
                interaction = [math.log(p[x]["ns"]*p[ab]["ns"]/(p[a]["ns"]*p[b]["ns"])) for p in pairs]
                print(*c, n, "log-interaction", *[f"{z:.6f}" for z in ci(interaction)])
    assert not keys


if __name__ == "__main__":
    for name in sys.argv[1:]:
        score(name)
