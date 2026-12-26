"""Frozen F6 workload charges, with no decoder changes or timing."""
import csv
import io
import json
from dataclasses import dataclass

from paper import A, TRAIN, X, joint, ranking
from prices import Ledger, R, SHAPES, X1

RUN = json.loads((R / "runs-train.json").read_text())
PRED = {1:0, 2:0.025, 4:0.05, 8:0.10, 16:0.19}
# variable view, twelve-bit mask, zero-extension, clamped base, 16-code micro-view
VIEWS = {"V":(4,0,0), "M":(2,4111,3), "Z":(1,65551,3), "C":(1,4111,6), "B":(1,271,3)}
DICTS = {
    "D": "dense prefix", "P":"masked 4096 slots", "L":"slice length",
    "A":"width 9 × 8", "I":"width 9 × 16", "N":"width 8 × 8",
    "T":"literal first", "H":"wide fixed mirror",
}


@dataclass(frozen=True)
class Design:
    slots: str
    view: str
    k: int
    crc: str = "J129"

    @property
    def tag(self):
        return f"{self.slots}{self.view}{self.k}{self.crc[:1]}"


def variants():
    # Compare the relevant scales and rebases without a Cartesian search.
    for k in (1,2,4,8,16):
        yield Design("D","C",k)
        yield Design("P","C",k)
    for view in "VMZB":
        for k in (1,4,8):
            yield Design("D",view,k)
    for slots in "LAINTH":
        for k in (4,8):
            yield Design(slots,"C",k)
    for slots in "DP":
        for k in (4,8):
            yield Design(slots,"C",k,"W65")
    yield Design("P","M",4)
    yield Design("L","V",1)


def charges(d, p, x=X, data=RUN, bands=A["bands"]):
    prefix = d.slots in "DAIN"
    r = data["prefix" if prefix else "runs"]
    h = r["all"]
    u,c = p["issue"],p["clk"]
    s,l = h["shorts"], h["exceptions"]
    assert x["visits"] == s+l and h["pages"] == x["pages"]
    fee, credit, free = {}, {}, {}
    loc, win, rebase = VIEWS[d.view]
    tail = r[f"window{win}"]["tail_short"] if win else 0
    hot = s-tail
    fee["destination"] = hot*loc*u
    fee["stop and rebase"] = h["runs"]*rebase*u
    fee["exact short suffix"] = tail*13*u
    if win:
        q = r[f"window{win}"]
        fee["terminal control"] = (q["tail_hit"]*4+q["end_pages"]*12+q["extra_views"]*6)*u
    if d.k != 1:
        count = r[f"group{d.k}"]["full"]
        # No credit for complete groups on the charged terminal suffix.
        eligible = max(0,count-tail//d.k)
        free["group edges"] = credit["group edges"] = 3*(d.k-1)*eligible*u
        fee["extra group control"] = (count + 3*l + 5*h["pages"])*u
        fee["changed predictors"] = PRED[d.k]*l*p["miss"]
    z, dense = p["zero"], data["dense"]
    if d.slots == "D":
        # Size-preserving permutation of sealed IDs before wiring.
        # Swap 17 bytes/direction, translate metadata and restore the
        # literal prefix in every block. Post-edit shorts never enter.
        fee["make map"] = dense["sealed"]*(4*u+2*z)
        fee["swaps"] = dense["swaps"]*(16*u+34*p["copy"])
        fee["remap bands and interior"] = 6*u*bands+8*u*x["edit_words"]
        fee["rare exact exits"] = h["except_short"]*(p["long"]+p["miss"])
        fee["test outside prefix"] = 2*u*l
        risk = "permutation"
    elif d.slots == "P":
        fee["mask"] = hot*u
        fee["pad"] = dense["pad4096"]*z
        fee["dispatch"] = x["blocks"]*32*u
        risk = "bounds"
    elif d.slots == "L":
        fee["bounds cmp jcc"] = 2*u*(hot+l)
        risk = "branch"
    elif d.slots in "AIN":
        tag = {"A":"b9s8","N":"b8s8","I":"b9s16"}[d.slots]
        q = data["buckets"][tag]
        sh = 8 if d.slots != "I" else 16
        assert q["fit"] == h["blocks"]
        spill = h["except_short"]+q["overflow_visits"]
        fee["ordinal and reverse map"] = dense["sealed"]*(p["cursor"]+5*u)
        fee["mirror"] = (q["common_ids"]*16+q["suffix_bytes"])*p["copy"]+q["hole_bytes"]*z
        fee["rewrite"] = 6*u*bands
        fee["exact exits"] = spill*(p["long"]+p["miss"])
        fee["crowded lines"] = q["at_ninth"]*0.1*c
        fee["split allowance"] = 0.5*c*q["split+0"]
        fee["suffix bounds"] = (l+spill)*4*u
        # Width lookup becomes one shift, addition becomes an LEA.
        # Only scale=8 can save the payload address shift.
        if sh == 8:
            free["address shift"] = credit["address shift"] = u*max(hot-spill,0)
        risk = "alias"
    elif d.slots == "T":
        literal = x["literals"]
        free["literal body"] = credit["literal body"] = 3*u*max(literal-tail,0)
        fee["nonliteral test"] = 5*u*(l+s-literal)
        fee["extra miss"] = 0.45*p["miss"]*(s-literal)
        risk = "more exits"
    elif d.slots == "H":
        # Entire u16 ID space. Charge holes on the first ten workers,
        # writes for all blocks and extra active bytes on the live queue.
        fee["initialize"] = 10*17*65536*z
        fee["repeat population"] = 17*dense["post"]*p["copy"]
        fee["extra pending"] = 10*17*65536*z
        risk = "footprint"
    else:
        raise ValueError(d)
    return free, credit, fee, risk


def price(b, d):
    mode = "four" if d.crc == "J129" else "weighted"
    n = 129 if mode == "four" else 65
    base = Ledger(b.output,b.layout)
    joint(base,d.crc,n,mode,d.crc,"")
    orig = base.entries[d.crc]
    scale = X1/b.output/1e6
    rec = [{k:v/scale for k,v in orig[z].items()} for z in ("ceiling","removed","added")]
    del rec[2]["short bound premium"]
    free, credit, fee, risk = charges(d,b.rates)
    for q,extra in zip(rec, (free, credit, fee)):
        assert not q.keys() & extra.keys()
        q.update(extra)
    name = f"{DICTS[d.slots]}, view {d.view}, group {d.k}, {d.crc}"
    b.price(d.tag,name,*rec,risk,d.crc)
    a = b.entries[d.tag]
    short = X["visits"]-X["long"]
    a["extra_per_short"]=(sum(fee.values())-sum(credit.values()))/(b.rates["issue"]*short)
    a["incremental"] = dict(removed={k: v*scale for k,v in credit.items()},
                            added={k:v*scale for k,v in fee.items()})
    return a


def main():
    entries = {}
    for layout in SHAPES:
        b = Ledger(X["output"],layout)
        for d in variants():
            price(b,d)
        entries[layout] = b.entries
    records = ranking(entries)
    assert len(records) == 40
    for row in records:
        pair = [entries[layout][row["tag"]] for layout in SHAPES]
        row["extra_ops"] = max(v["extra_per_short"] for v in pair)
        row["eligible"] = row["eligible"] and row["extra_ops"] < 1
    stream=io.StringIO()
    out=csv.DictWriter(stream,fieldnames=list(records[0]),delimiter="\t",lineterminator="\n")
    out.writeheader()
    for row in records:
        out.writerow({k: f"{v:.8f}" if isinstance(v,float) else v for k,v in row.items()})
        print(f'{row["tag"]:6} {row["free_D"]:5.2f} {row["save_D"]:7.3f} '
              f'{row["save_J"]:7.3f} {row["stress_D"]:7.3f} {row["extra_ops"]:6.3f} '
              f'{row["eligible"]!s:5}')
    (R/"views.tsv").write_text(stream.getvalue())
    # Store changes from J129 or W65. Reconstruct all other terms from F3.
    deltas={k:{i:v["incremental"] for i,v in arm.items()} for k,arm in entries.items()}
    (R/"views.json").write_text(json.dumps(deltas,sort_keys=True,indent=2)+"\n")


if __name__=="__main__":
    main()
