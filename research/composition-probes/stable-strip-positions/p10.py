"""How much matching can a one-sided design pay for on the training slice?"""
from collections import Counter
from pathlib import Path
import csv
import json
import sys

import p4
import p6
from profile import save
from score import EVENTS

P = Path(__file__).resolve().parent
R = P/"results"
S = 375_526
# Builders compiled from 53318b54d. Relative to the same binary's image.
# (tag x, tag y, G gap, singleton and expansion branch interval,
#  root latch, I gap, sink latch)
PC = {"D":(0xace69,0xacf23,0xad14b,0xad1ef,0xad390,0xad473,0xad66b,0xad75b),
      "J":(0xb1189,0xb124a,0xb148b,0xb152f,0xb16e0,0xb17c3,0xb19cf,0xb1ac3)}


def read(file, **fields):
    with (R/(file+".tsv")).open() as f:
        return [d for d in csv.DictReader(f,delimiter="\t") if all(d[k]==v for k,v in fields.items())]


def single(file, **fields):
    r, = read(file,**fields)
    return r


def sites(work, out):
    p6.FN = "::build_hints"
    rows = []
    for l in "DJ":
        tx,ty,g,lo,hi,rg,i,ri = PC[l]
        ops = {tx:"tag_x",ty:"tag_y",g:"G",i:"I",rg:"root",ri:"sink"}
        code = p4.asm(work/f"h10-sim-{l}.asm", p6.FN)
        data = {}
        total = Counter()
        for pc, arc, v in p6.observe(work/f"h10-sim-{l}-wiki-217.cg"):
            total.update(v)
            if not arc:
                data.setdefault(pc,Counter()).update(v)
        parts = single("H10/parts", layout=l,stage="nodes")
        assert all(total[k]==int(parts[k]) for k in EVENTS)
        misses = Counter()
        for pc, v in sorted(data.items()):
            if not v["Bc"]:
                continue
            op,args = code[pc]
            if pc in ops:
                assert v["Bc"] == (S if pc in (tx,ty) else S-113714)
            name = ops.get(pc, "path" if lo<=pc<hi and op in ("js","jns") else "other")
            rows.append([l,hex(pc),op,args.split()[0],name,v["Bc"],v["Bcm"]])
            misses[name] += v["Bcm"]
        print(l,"tags",misses["tag_x"]+misses["tag_y"],"path",misses["path"],dict(misses))
    save(out/"branches.tsv",["layout","pc","op","dest","site","Bc","Bcm"],rows)


def transfer(out):
    report = []
    inputs = json.loads((R/"prices2/ledger.json").read_text())
    items = inputs["items"]
    full_strips = inputs["inputs"]["S"]
    norm = 4.881*S/full_strips
    def setup(name, fraction=1):
        d = items[name]
        r = d["removed_ns"]
        return norm*(sum(d["charged_ns"].values())-r["avoided nodes"]-r["borrow"]
                     -r.get("I misses",0)*fraction)
    iz = []
    for l,pc in [("D","0x88616"), ("J","0x8b863")]:
        orig = int(single("P6/parts",layout=l,region="I")["Bcm"])
        now = int(single("Z3/branches",layout=l,pc=pc)["Bcm"])
        iz.append(1-now/orig)
    def change(name):
        n = int(single("P5/prices",rule="stock")[name])
        def diff(k):
            return n-int(single("P7/prices",rule=k)[name])
        return diff("T")/diff("D")
    for l in "DJ":
        vs = {r["scope"]:r for r in read("H10/score", layout=l)}
        def old(k):
            return float(vs[k]["U_stock"])
        def saving(k):
            return old(k)-float(vs[k]["U_candidate"])
        base = float(single("Z3/worker_score",layout=l,scope="train-total")["U_stock"])
        calibrate = -saving("setup") / setup("H10")
        after_setup = (saving("eliminate")*change("steps") +saving("bottom")*change("tt")
                       +saving("seal")*change("bands"))
        after_wire = after_setup+saving("wire+edit")*change("bands")
        print(l,"H10",round(calibrate,5),"Z3 I",min(iz),"savings",after_setup,after_wire)
        for label, rate in (("original",.85), ("zero",0), ("Z3",min(iz))):
            for stress in (.85,1,1.15):
                charge = setup("X1",rate/.85)*calibrate*stress
                ratios = [1+(charge-after_setup)/old("through-seal"),
                          1+(charge-after_wire)/old("middle"), 1+(charge-after_wire)/base]
                if label=="Z3":
                    print(l,label,stress,"cost",round(charge),*[round(r,6) for r in ratios])
                report.append([l,label,rate,stress,calibrate,-saving("setup"),setup("H10"),
                               charge,after_setup,after_wire,*ratios])
    save(out/"transfer.tsv",["layout","I","avoided_I_misses","charge_stress","calibration",
         "H10_observed","H10_model","X1_setup","X1_to_seal_saving","X1_to_edit_saving",
         "through_seal","middle","train_worker"],report)


if __name__=="__main__":
    work, out = map(Path, sys.argv[1:])
    out.mkdir(parents=True, exist_ok=True)
    sites(work,out)
    transfer(out)
