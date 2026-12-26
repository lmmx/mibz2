"""F13. Differential replay of exact route, work and fallback on every block."""
import argparse
from collections import Counter
import json
from admission import total
from control import rows
from direct import ARMS,check_name
from group_work import select,table
from lab import FLAGS,HERE,HOME,digest

SAVE=HERE/"results/f13"
SETS=("train","held","c07","c06","c05","c04")
SAME=("i","open","bytes","crc","start","bit","end_bit")
WORK={"group_short":"shorts","group_actions":"selected","exact_calls":"exact_pages",
      "groups":"groups","exact_short":"exact_short","exact_long":"exact_long",
      "views":"views","clamp":"clamp"}


def estimates(split):
    path=HOME/("reservation-"+split+".tsv")
    check=SAVE.parent/"f11/guards.json" if split=="train" else SAVE/f"guards-{split}.json"
    assert digest(path)==json.loads(check.read_text())["sha"]
    return table(path)


def inspect(arm,pair,layout,split):
    folder=HOME/check_name(arm,pair,layout)
    corpus="wikidata" if not split.startswith("c") else split
    path=folder/(corpus+".tsv")
    reference=rows(corpus,layout)
    trial=table(path)
    assert len(reference)==len(trial)
    for s,r in zip(trial,reference):
        for k in SAME:
            assert s[k]==r[k],(split,k,s["i"])
        if not r["open"]:
            assert s["preflight"]==s["seed_words"]==s["emit"]==0
    trial=select(trial,split)
    base=select(reference,split)
    prior=estimates(split)
    assert len(trial)==len(base)==len(prior)
    work=Counter()
    for s,r,x in zip(trial,base,prior):
        def require(k,v):
            assert s[k]==v,(arm,pair,layout,split,s["i"],k,s[k],v)
        assert x["open"]==s["open"]
        require("preflight",1)
        require("direct_seal",x["u16_try"])
        require("early_dense",1-x["u16_try"])
        require("late_dense",x["u16_reseal"])
        require("retry",x["u16_second"])
        if s["direct_seal"]:
            require("raw_words",x["raw"])
            require("band_count",x["bands"])
            require("preflight_nodes",x["sq_allocated"])
            assert s["direct_short"]+s["seal_overflow"]==x["sq_short_bands"]
            require("seal_overflow",x["raw_spill"])
        for k in ("ready","emit"):
            require(k,x["u16_ok"])
        if arm[1]=="I" and x["maximum"]<=16384:
            require("joined_words",s["direct_seal"]*x["sq_words129"])
            require("joined_bytes",s["direct_seal"]*x["sq_bytes129"])
        if arm[1]=="W":
            require("joined_words",0)
            require("joined_bytes",0)
        if not s["emit"]:
            require("actions",0)
            require("short_visits",0)
            work.update(stock=r["crc_bytes"],stock_mul=8*r["crc_steps"],stock_blocks=1)
            continue
        require("certified",1)
        require("edited",r["edit_words"])
        require("returned",x["editing_short"])
        require("high",x["maximum"])
        require("long_visits",r["long"])
        require("short_visits",r["visits"]-r["long"])
        require("pages",r["pages"])
        require("tile_calls",r["crc_calls"])
        require("group_short",s["groups"]*8+sum(k*s[f"exit{k}"] for k in range(8)))
        assert sum(s[f"exit{k}"] for k in range(8))==x["whole8_exits"]
        for k,name in WORK.items():
            require(k,x["whole8_"+name])
        require("continuation64",x["whole8_more"])
        require("actions",x["h128_visits"])
        require("jump64",x["h128_visits"])
        require("omitted",x["h128_bytes"])
        require("seed_bytes",x["h128_code_bytes"])
        require("seed_words",x["h128_codes"])
        require("final_words",s["seed_words"])
        require("final_bytes",s["seed_bytes"])
        require("retained_seed",s["joined_words"])
        require("weighted_vectors",x["sq_vec129"]+x["late_vec129"])
        require("weighted_partial",x["sq_part129"]+x["late_part129"])
        if arm[0]=="F":
            require("made_heads",x["dict_long"])
            require("head_read",x["whole8_exits"])
            require("unused_heads",s["returned"])
        else:
            assert s["made_heads"]+s["unused_heads"]+s["head_read"]==0
        work.update(active_output=x["output"],active_blocks=1)
    q=total(prior)
    t=total(trial)
    assert work["active_output"]+work["stock"]==q["output"]
    assert work["active_blocks"]+work["stock_blocks"]==len(prior)
    work["baseline"]=q["output"]
    work["baseline_mul"]=8*q["crc_steps"]
    work["read"]=t["output_read"]+work["stock"]
    work["mul"]=t["poly_mul"]+work["stock_mul"]
    omit={"i","bit","end_bit","start","open","crc"}
    return dict(arm=arm,split=split,digest=digest(path),work=work,
                counts={k:v for k,v in t.items() if k not in omit},
                read_saving=1-work["read"]/work["baseline"],
                poly_saving=1-work["mul"]/work["baseline_mul"])


def review(arm,pairs,layouts,sets):
    checks=set()
    results=[]
    for split in sets:
        r=[inspect(arm,p,l,split) for p in pairs for l in layouts]
        assert all(x==r[0] for x in r)
        results.append(r[0])
    if tuple(sets)!=SETS:
        return results
    for pair in pairs:
        for layout in layouts:
            folder=HOME/check_name(arm,pair,layout)
            checks.add(digest(folder/"exact.txt"))
            assert (folder/"cases.tsv").read_bytes()==(SAVE.parent/"f4/cases.tsv").read_bytes()
            one=table(folder/"wikidata.tsv")
            four=table(folder/"wikidata-x4.tsv")
            assert len(four)==len(one)*4
            for i,s in enumerate(four):
                r=one[i%len(one)]
                for k in s.keys()|r.keys():
                    if k not in ("i","open","start","bit","end_bit","packed_zero","spare_zero"):
                        assert s[k]==r[k],(arm,pair,layout,i,k)
            assert digest(folder/"wikidata-x4.tsv") in (folder/"exact.txt").read_text()
    assert len(checks)==1
    return results


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm",nargs="+",choices=ARMS,default=ARMS)
    p.add_argument("--pair",nargs="+",choices=("aot","portable"),default=("aot","portable"))
    p.add_argument("--layout",nargs="+",choices=FLAGS,default=list(FLAGS))
    p.add_argument("--split",nargs="+",choices=SETS,default=SETS)
    a=p.parse_args()
    print(json.dumps({arm:review(arm,a.pair,a.layout,a.split) for arm in a.arm},indent=1,sort_keys=True))
