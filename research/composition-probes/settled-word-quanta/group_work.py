"""F7 counts and exact cross-checks. Pair control evidence by block."""
import argparse
import csv
import json
from collections import Counter

from control import TRAIN, rows, total
from grouped import NAMES, check_name
from lab import FLAGS, HERE, HOME, digest

SETS=("train","held","c07","c06")
ROOT=HERE/"results/f7"
OLD=HERE/"results/f4"


def data(split):
    f="geom-"+split+".json"
    path=HERE/"results/train.json" if split=="train" else OLD/f
    if split=="c06":
        path=HOME/f
    return json.loads(path.read_text())


def select(blocks, split):
    return [r for r in blocks if r["open"] and
            (split not in ("train","held") or (r["open"]<=TRAIN)==(split=="train"))]


def table(path):
    with path.open() as f:
        return [Counter({k:int(v) for k,v in r.items()}) for r in csv.DictReader(f,delimiter="\t")]


def observe(arm,pair,layout,split):
    name=check_name(arm,pair,layout)
    corpus=split if split.startswith("c") else "wikidata"
    path=HOME/name/(corpus+".tsv")
    raw=table(path)
    baseline=rows(corpus,layout)
    assert len(raw)==len(baseline)
    for s,r in zip(raw,baseline):
        for k in ("bit","end_bit","start","crc","bytes","open"):
            assert s[k]==r[k], (k,r["i"])
    ref=select(baseline,split)
    trial=select(raw,split)
    for s,r in zip(trial,ref):
        assert s["pages"]==r["pages"] and s["emit"]==1
        assert s["emit"]==s["ready"]==s["prepare"]
        assert s["tile_calls"]==r["crc_calls"]
        assert r["raw_words"]==s["dict_start"]
        assert r["long"]==s["long_visits"]
        assert r["visits"]==s["short_visits"]+s["long_visits"]
        assert s["group_short"]==8*s["groups"]+sum(k*s["exit"+str(k)] for k in range(8))
        assert s["group_short"]+s["exceptional_short"]+s["exact_short"]==s["short_visits"]
        assert sum(s["exit"+str(k)] for k in range(8))==(
            s["long_visits"]+s["exceptional_short"]-s["exact_long"])
        if arm=="AC8J":
            assert s["ordinals"]+s["dict_end"]-8192==s["dict_start"]
            assert s["short_bound"]==8192
            assert s["construction_restored"]==int(s["dict_end"]>(1<<(31-r["bits"])))
        if arm=="DB8J":
            assert s["dict_start"]==s["dict_end"]
            assert s["short_bound"]>=256
    x=total(trial)
    b=total(ref)
    g=data(split)
    cut=g["cut"]["129"]
    for k,v in (("actions","visits"),("omitted","bytes"),("seed_words","codes"),
                ("seed_bytes","code_bytes")):
        assert x[k]==cut[v], (arm,split,k,x[k],cut[v])
    assert x["actions"]==x["jump64"]
    if split!="c06":
        prior,=[y["counters"] for y in json.loads((OLD/"work.json").read_text())["J129"]
                if y["split"]==split]
        for k in ("actions","omitted","seed_bytes","seed_words","seed_tail","full64","jump64",
                  "initial64","poly_mul","output_read","stores_long","tile_calls","empty_tiles"):
            assert x[k]==prior[k], (arm,split,k,x[k],prior[k])
    keep={k:v for k,v in x.items() if k not in ("i","bit","end_bit","start","crc","open")}
    return dict(arm=arm,split=split,blocks=len(ref),digest=digest(path),counts=keep,
                logical_omit=x["omitted"]/b["crc_bytes"],
                output_read_drop=1-x["output_read"]/b["crc_bytes"],
                multiply_ratio=x["poly_mul"]/(8*b["crc_steps"]),
                exact_short_fraction=x["exact_short"]/x["short_visits"],
                grouped_short_fraction=x["group_short"]/x["short_visits"])


def summary(arm):
    reports=[]
    for split in SETS:
        d,j,p,q=[observe(arm,pair,layout,split) for pair in ("aot","portable") for layout in FLAGS]
        assert d==j==p==q
        reports.append(d)
    witnesses=[digest(HOME/check_name(arm,pair,layout)/"exact.txt")
               for pair in ("aot","portable") for layout in FLAGS]
    assert len(set(witnesses))==1
    for pair in ("aot","portable"):
        for layout in FLAGS:
            root=HOME/check_name(arm,pair,layout)
            assert (root/"cases.tsv").read_bytes()==(OLD/"cases.tsv").read_bytes()
            with (root/"wikidata-x4.tsv").open() as f:
                four=list(csv.DictReader(f,delimiter="\t"))
            with (root/"wikidata.tsv").open() as f:
                once=list(csv.DictReader(f,delimiter="\t"))
            assert len(four)==4*len(once)
            for i,s in enumerate(four):
                row=once[i%len(once)]
                for k in row:
                    if k not in ("open","bit","end_bit","start","i","packed_zero","spare_zero"):
                        assert row[k]==s[k],(split,k,i,row[k],s[k])
            assert digest(root/"wikidata-x4.tsv") in (root/"exact.txt").read_text()
    return reports


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arm",nargs="+",choices=NAMES,default=list(NAMES))
    p=parser.parse_args()
    print(json.dumps({a:summary(a) for a in p.arm},indent=2,sort_keys=True))
