"""Independently total each observed event and check against the F0/F1 replay."""
import csv
import json
from collections import Counter

from control import rows, total, TRAIN
from lab import HOME, HERE, digest

SPLITS = ("train", "held", "c07")
CUTS = {"J129": "129", "W65": "65"}


def select(items, split):
    return [r for r in items if r["open"] and (split=="c07" or
            ((r["open"] <= TRAIN) == (split == "train")))]


def observe(arm, pair, layout, split):
    corpus = "c07" if split=="c07" else "wikidata"
    root = HOME / f"check-{arm}-{pair}-{layout}"
    path = root / (corpus + ".tsv")
    with path.open() as f:
        data = [dict(zip(row, map(int,row.values()))) for row in csv.DictReader(f,delimiter="\t")]
    baseline = select(rows(corpus,layout),split)
    counts = select(data,split)
    assert len(counts)==len(baseline)
    for r,q in zip(counts,baseline):
        for k in ("bit","end_bit","i","open","bytes","crc","start"):
            assert r[k]==q[k],(path,r["i"],k)
        assert r["prepare"]==r["ready"]==r["emit"]==1
        assert r["pages"]==q["pages"] and r["tile_calls"]==q["crc_calls"]
        assert r["short_visits"]+r["long_visits"]==q["visits"]
        assert r["long_visits"]==q["long"]
        assert r["actions"]==r.get("jump64",r.get("weighted_word",0))
        assert r["seed_tail"] + (r["seed_bytes"]-r["seed_tail"])//64*64 == r["seed_bytes"]
    base = total(baseline)
    n = total(counts)
    geom = json.loads(((HERE/"results/train.json") if split=="train" else
                       (HOME/f"geom-{split}.json")).read_text())
    cut = geom["cut"][CUTS[arm]]
    assert n["actions"]==cut["visits"] and n["omitted"]==cut["bytes"]
    assert n["seed_words"]==cut["codes"] and n["seed_bytes"]==cut["code_bytes"]
    assert n["output_read"]>=n["bytes"]-n["omitted"]
    used = {k: v for k,v in n.items() if k not in ("bit","end_bit","crc","i","open","start")}
    return dict(arm=arm, split=split, program_count=len(counts), counters=used,
                mult_ratio=n["poly_mul"]/(8*base["crc_steps"]),
                output_read_drop=1-n["output_read"]/base["crc_bytes"],
                logical_omit=n["omitted"]/base["crc_bytes"],
                seed_share=n["seed_bytes"]/base["crc_bytes"],
                input_digest=digest(path))


def matched(arm):
    result = []
    for split in SPLITS:
        D, J, P, Q = [observe(arm, pair, layout, split)
                      for pair in ("aot","portable") for layout in ("D","J")]
        assert D==J==P==Q
        result.append(D)
    for corpus in ("wikidata", "wikidata-x4", "c07"):
        keys = [digest(HOME/f"check-{arm}-{pair}-{layout}/{corpus}.tsv")
                for pair in ("aot","portable") for layout in ("D","J")]
        assert len(set(keys))==1
    return result


if __name__=="__main__":
    print(json.dumps({k:matched(k) for k in CUTS},indent=2,sort_keys=True))
