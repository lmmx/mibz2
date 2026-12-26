"""F10. Confirm every predicted support bit, charge all stock fallbacks."""
import argparse
from collections import Counter
import json

from admission import total
from control import rows
from group_work import select, table
from lab import FLAGS, HERE, HOME, digest
from wire import ARMS, check_name

SETS=("train","held","c07","c06","c05")
SAVE=HERE/"results/f10"
COUNTS=("groups","exact_short","exact_long","views","clamp")
GROUPED={"group_short":"shorts","group_actions":"selected","exact_calls":"exact_pages"}


def admissions(split):
    path=HOME/f"admission-{split}.tsv"
    receipt=(SAVE.parent/"f8" if split=="train" else SAVE)/("admission-"+split+".json")
    if split=="c04":
        receipt=SAVE.parent/"f13/admission-c04.json"
    assert digest(path)==json.loads(receipt.read_text())["digest"]
    return table(path)


def inspect_rows(arm,pair,layout,split):
    folder=HOME/check_name(arm,pair,layout)
    corpus=split if split.startswith("c") else "wikidata"
    path=folder/(corpus+".tsv")
    raw=table(path)
    reference=rows(corpus,layout)
    assert len(raw)==len(reference)
    for s,r in zip(raw,reference):
        for k in ("i","open","bytes","crc","start","bit","end_bit"):
            assert s[k]==r[k],(split,k,r["i"])
    trial=select(raw,split)
    orig=select(reference,split)
    prior=admissions(split)
    assert len(trial)==len(orig)==len(prior)
    allwork=Counter()
    for s,r,x in zip(trial,orig,prior):
        assert s["open"]==x["open"]
        assert r["raw_words"]==s["dict_start"]
        assert s["dict_start"]==s["dict_end"]-8704+s["ordinals"]-s["returned"]+s["returned_zero"]
        assert s["certified"]==s["ready"]==s["emit"]==x["strict4"],(split,s["i"])
        assert s["literal_mirror"]==256*17
        if split=="train":
            assert s["band_relabel"]==x["bands"]
        x["bands"]=s["band_relabel"]
        if not s["emit"]:
            assert s["seal_overflow"]+s["edit_overflow"]>0
            assert not s["short_visits"] and not s["actions"]
            allwork.update(stock=r["crc_bytes"],stock_mul=8*r["crc_steps"],stock_blocks=1)
            continue
        assert s["edited"]==r["edit_words"] and s["returned"]==x["editing_short"]
        assert s["pages"]==r["pages"] and s["tile_calls"]==r["crc_calls"]
        assert s["long_visits"]==r["long"]
        assert s["short_visits"]+s["long_visits"]==r["visits"]
        assert s["ordinals"]+s["returned_zero"]+x["dict_long"]==x["dict_codes"]
        assert s["group_short"]+s["exact_short"]==s["short_visits"]
        assert s["group_short"]==8*s["groups"]+sum(k*s[f"exit{k}"] for k in range(8))
        exits=sum(s[f"exit{k}"] for k in range(8))
        assert exits==x["h128k8_exits"]==s["long_visits"]-s["exact_long"]
        for field in COUNTS:
            assert s[field]==x["h128k8_"+field],(split,s["open"],field,s[field],x["h128k8_"+field])
        for actual,expected in GROUPED.items():
            assert s[actual]==x["h128k8_"+expected],(split,s["open"],actual)
        assert s["actions"]==s["jump64"]==x["h128_visits"]
        assert s["omitted"]==x["h128_bytes"]
        assert s["seed_words"]==x["h128_codes"] and s["seed_bytes"]==x["h128_code_bytes"]
        assert s["seed_tail"]==x["h128_tail"]
        if arm=="F4h":
            assert s["made_heads"]==x["dict_long"] and s["head_read"]==exits
            assert s["unused_heads"]==s["returned"]
        else:
            assert s["made_heads"]+s["unused_heads"]+s["head_read"]==0
        allwork.update(active_output=x["output"],active_blocks=1)
    x=total(prior)
    c=total(trial)
    assert allwork["stock"]+allwork["active_output"]==x["output"]
    assert allwork["stock_blocks"]+allwork["active_blocks"]==x["blocks"]
    allwork["baseline"]=x["output"]
    allwork["baseline_mul"]=8*x["crc_steps"]
    allwork["read"]=c["output_read"]+allwork["stock"]
    allwork["mul"]=c["poly_mul"]+allwork["stock_mul"]
    keep={k:v for k,v in c.items() if k not in ("start","i","bit","crc","end_bit","open")}
    return (dict(split=split,arm=arm,digest=digest(path),counts=keep,work=allwork,
                 read_saving=1-allwork["read"]/x["output"],
                 poly_saving=1-allwork["mul"]/(8*x["crc_steps"])),prior)


def complete(arm):
    reports=[]
    for split in SETS:
        d,j,p,q=[inspect_rows(arm,pair,k,split)[0] for pair in ("aot","portable") for k in FLAGS]
        assert d==j==p==q
        reports.append(d)
    witnesses=set()
    for pair in ("aot","portable"):
        for layout in FLAGS:
            folder=HOME/check_name(arm,pair,layout)
            witnesses.add(digest(folder/"exact.txt"))
            assert (folder/"cases.tsv").read_bytes()==(SAVE.parent/"f4/cases.tsv").read_bytes()
            one=table(folder/"wikidata.tsv")
            many=table(folder/"wikidata-x4.tsv")
            assert len(many)==4*len(one)
            for i,s in enumerate(many):
                t=one[i%len(one)]
                for k in s.keys()|t.keys():
                    if k not in ("i","open","start","bit","end_bit","packed_zero","spare_zero"):
                        assert s[k]==t[k],(arm,k,i)
            assert digest(folder/"wikidata-x4.tsv") in (folder/"exact.txt").read_text()
    assert len(witnesses)==1
    return reports


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm",nargs="+",choices=ARMS,default=list(ARMS))
    p.add_argument("--first",action="store_true")
    args=p.parse_args()
    res={}
    for arm in args.arm:
        if args.first:
            res[arm]=[inspect_rows(arm,"aot","D",s)[0] for s in SETS]
        else:
            res[arm]=complete(arm)
    print(json.dumps(res,indent=1,sort_keys=True))
