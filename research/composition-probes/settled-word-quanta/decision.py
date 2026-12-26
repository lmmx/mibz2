"""F4. Translate observed work and the additional short-loop issue slots."""
import json
from lab import FLAGS, HERE
from paper import joint
from prices import ANCHOR, Ledger, wall
from work import CUTS, SPLITS, observe

DIR = HERE / "results/f4"


def geometry(split):
    file = HERE/"results/train.json" if split=="train" else DIR/f"geom-{split}.json"
    return json.loads(file.read_text())


def estimate(arm, layout, split, counts, machine):
    g = geometry(split)
    x = g["all"]
    cut = CUTS[arm]
    n = counts["counters"]
    q = g["cut"][cut]
    cap = {"actions":{cut+"..16384":dict(entries=n["seed_words"], entry_bytes=n["seed_bytes"],
                                         entry_tail=n["seed_tail"])}}
    b = Ledger(x["output"],layout)
    mode = "four" if arm=="J129" else "weighted"
    joint(b,arm,int(cut),mode,arm,"",data=g,cap=cap)
    pre = b.entries[arm]
    # Re-evaluate the two explicit stream charges with measured counts.
    per = 209691304 / x["output"] / 1e6
    p = b.rates
    observed = dict(pre["added"])
    if mode=="weighted":
        assert n["full16"]<=q["tile_full16"]
        # Each no-action tile used stock. Preserve the originally charged
        # per-vector addresses even there, and charge the real epoch count.
        observed["epoch reduction"] = (n["epoch"]+n["tile_calls"]-n["empty_tiles"])*8*p["clk"]*per
    else:
        observed["one jump incl mask loads"] = (n["initial64"]+n["jump64"])*64*p["crc"]*per
    a, r = sum(observed.values()), pre["cost"]["removed"]
    base = machine[layout]["control"]["operations"]
    extra = machine[layout][arm]["operations"]-base
    assert extra>=0
    premium = max(0,extra*p["issue"] - 0.2*p["clk"])
    # Exclude both outer edges of every possible short run from the
    # disassembly charge. Only words surrounded by shorts are charged.
    inner = max(0,x["fast_short"]-2*(x["pages"]+x["long"]))
    added = premium*inner*per
    return dict(split=split,arm=arm,layout=layout,control_ops=base,extra_ops=extra,
                interior_short_lower_bound=inner,ns_per_interior_short=premium,
                original_paper_ms=pre["saved_ms"],replayed_paper_ms=ANCHOR-wall(r,a),
                missed_short_cost_core_ms=added,remaining_x4_ms=ANCHOR-wall(r,a+added),
                break_even_extra_ops=(r-a)/(inner*per*p["issue"])+0.6,
                logical_omit=counts["logical_omit"],output_read_drop=counts["output_read_drop"],
                mult_ratio=counts["mult_ratio"])


def main():
    machine=json.loads((DIR/"machine.json").read_text())
    report=[]
    for arm in CUTS:
        for split in SPLITS:
            q=observe(arm,"aot","D",split)
            for layout in FLAGS:
                report.append(estimate(arm,layout,split,q,machine))
    print(json.dumps(report,indent=2,sort_keys=True))


if __name__=="__main__":
    main()
