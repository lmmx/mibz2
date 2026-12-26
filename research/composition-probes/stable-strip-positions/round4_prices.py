"""Round 4. Position supply and exact empty matches. No decoder implementations."""
from pathlib import Path
import json
import sys

import prices as p

R=p.R
S,G,I,N,A,L=[R[k] for k in ("strips","G","I","blocks","active_bytes","nodes")]
Z=256*N
W=3*S+2*N-L
unit=p.S/S*p.tick
u=.25
miss=14
copy=S*p.copy/p.tick
loose=S*12*.045/p.tick
w1=next(float(r["gain_ms"]) for r in p.tsv("prices/rank") if r["key"]=="W1")
q3=next(float(r["gain_ms"]) for r in p.tsv("prices3/rank") if r["key"]=="Q3")
p.base-=w1+q3
p.old_anchor={k:v-w1-q3 for k,v in p.old_anchor.items()}
visibility={r["rule"]:{k:int(v) for k,v in r.items() if k!="rule"}
            for r in p.tsv("P20/summary")}
chains=p.tsv("P21/chains")[-1]
C={k:int(v) for k,v in chains.items() if k not in ("block","ordered_sha256")}
B={r["variant"]:int(r["estimate"]) for r in p.tsv("P21/variants")}


def mean(file,key="U",**where):
    a=[float(r[key]) for r in p.tsv(file) if all(r[k]==v for k,v in where.items())]
    assert len(a)==2
    return sum(a)/len(a)


def part(s):
    return mean("P22/machine",part=s)


def add(key,title,cap,credit,debit,note):
    def scale(x):
        if isinstance(x,dict):
            return {k:v*unit for k,v in x.items()}
        return x*unit
    p.put(key,title,scale(cap),scale(credit),scale(debit),note)


contacts=mean("P19/savings","saving",projection="whole")/R["GI_exact"]
partial=mean("P19/savings","saving",projection="all")
ip=part("insert_I")/(I-C["trailing"])
pool=part("pool")
# Smaller of the G and I miss counts across the actual layouts.
def choice(name):
    return miss*min(int(r["actual_"+l]) for l in "DJ" for r in p.tsv("P21/branches")
                    if r["predicate"]=="stock_"+name)


gm,im=choice("G"),choice("I")
seam=(B["seams"]*miss+Z*9*u+A*(50*u+2.2)+C["extend"]*(10*u+1.0)
      +C["create"]*(30*u+2)+N*92)
dist=(C["S_patch"]-C["S_le128"]+C["I_patch"]-C["I_le128"])*.85
# Contingency for changing a caller near BM8. See P17. Include a
# share of extra net issue, not the stack references a second time.
spill=.35*sum(int(r["b4-w1"]) for r in p.tsv("P17/bm8"))/2*u
assert round(spill)==739120
mid=.42*spill
advance=(B["independent"]-B["stock"])*miss
front_cost=(N*210+S*.15)
gross=pool+loose
base={"borrow":copy,"scatter and replay less I test":pool}
H={"compare and extend seams":seam,"backward patches":dist,
   "state init":Z*.65,"index and prologue":front_cost,"BM8 contingency":spill}


def locality():
    # Only the work beyond the old G and domain action, including
    # completely supplying the previously charged I and S-bottom.
    # Steps across the same data in a different order are not free.
    pay={
        "thin delta and byte tail":S*(9*u+.42),
        "pending S and backpatch":S*(7*u+.46),
        "positive I and second chain":C["I_le128"]*(17*u+.5)
                                         +(I-C["I_le128"])*(17*u+.6),
        "first heads":(A+C["I_head"])*(miss+7*u)+2*S*2*u,
        "local entropy":advance,
    }
    def candidate(k,title,terms,why,*,extra=0,cap=0,common=H):
        gain=dict(base)
        if extra:
            gain["gap choice"]=extra
        add(k,title,gross+cap,gain,dict(common,**terms),why)
    sep=pay.copy()
    sep.update({"two ends":S*(4*u+.25),"idle hole":W*16*.102+.2*W,
                "downward I jumps":I*.43})
    candidate("L1","Grow domain upward and the I chain downward",sep,
              "One cleared interval, preserve the original eligible table slice on tiny inputs")
    bucket=pay.copy()
    bucket.pop("first heads")
    bucket["positive I and second chain"]=I*(11*u+.39)
    bucket.update({"starts and heads":Z*7*u+A*(miss+4.5)+S*2*u,
                   "bucket cursor":S*(4*u+.27),"unused ids":(S+N-I)*16*.102,
                   "extra working set":S*.39})
    candidate("L2","Fixed I ranges per byte with implicit top neighbours",bucket,
              "Advance a dense cursor only for a positive I, initialise unfilled cells before elimination")
    post=dict(pay,**{"skip following I":S*4*u,"extra guards and spills":S*3*u})
    candidate("L3","Dense G S I cells with predicted domain successor",post,
              "S accounts for its own I before predicting the next G or S, no domain patch")
    deferred=dict(pay,**{"lagged domain":S*(8*u+.56),"extra guards":S*4*u})
    candidate("L4","Place I first and hold the previous S link open",deferred,
              "Previous S cannot predict the next I, write one more random patch")
    heads=dict(post)
    heads.pop("first heads")
    heads.update({"head slots":Z*7*u,"biased address and wrap":S*5*u+I*2*u,
                  "stitch carried links":A*(13*u+2.1)})
    candidate("L5","Record first links in two lanes of a per-byte sentinel",heads,
              "Borrow dead 4 KiB from the old header, remove the bias on every real id")
    packet=dict(post)
    packet.pop("first heads")
    packet["pending S and backpatch"]=S*(6*u+.29)
    packet["positive I and second chain"]=I*(16*u+.31)
    packet.update({"heads with monotone minimum":(S+I)*3*u,
                   "two predecessor halves":S*4*u,"address heaping":S*.22})
    candidate("L6","Pend both full predecessor packets and take minimum heads",packet,
              "Only one write on release, but extra shifts and head traffic")
    prior=dict(post)
    prior.pop("first heads")
    prior.update({"first by t and previous S":(S+I)*(3*u+.14),
                  "rewrites on zero t":S*.11})
    candidate("L7","Let t equal zero signal the first positive I",prior,
              "No previous positive I iff last thin rank is zero, pending first S still needed")
    rare=dict(post)
    rare.pop("local entropy")
    rare.update({"joint test":miss*(B["both_first"]-B["stock"]),
                 "cold exits":S*.32,"split hot lane":S*.27})
    candidate("L8","Emit the three-positive group in one special case",rare,
              "Shorter decision tree has worse estimated conditional entropy")
    pre=dict(post)
    pre.update({"record into prior store":S*3*u,"ordinal stack":I*(7*u+.75),
                "rerun on byte chains":A*6.8})
    candidate("L9","Store missing I neighbours on a reverse per-byte stack",pre,
              "Second pass on a subset still has to read positive records")
    fixed=dict(post)
    fixed.update({"G first prediction":S*(6*u+.32),"predicted write":(S-G)*7*u,
                  "extra spills":S*3*u})
    candidate("L10","Dense G S I with unconditional provisional G only",fixed,
              "Keep the real I decision, use the G overwrite that compiled in Z3",
              extra=gm,cap=gm)
    bridged=dict(post)
    bridged.update({"I first prediction":S*(8*u+.36),"speculative I":(S-I)*12*u,
                    "risk of I rebranch":im*.58})
    candidate("L11","Issue a disposable I promise after S",bridged,
              "Repair the previous I link on a zero delta at the next positive or at closure",
              extra=im,cap=im)
    # The all-slots versions cover both original decisions. Each empty
    # slot has to pass the same link-half and tape checks as a live id.
    slots={
        "delta and two tails":S*(8*u+.43),
        "adjacent I and S":S*(19*u+.42),
        "previous S and I":S*(10*u+.44),
        "first biased slots":S*(4*u+.25)+Z*5*u,
        "G selection":S*(6*u+.31)+(S-G)*6*u,
        "lagged domain":S*(5*u+.25),
        "two extra guards":S*4*u,
        "dead slots and pressure":W*1.3+S*.43,
        "spill or rebranch":(gm+im)*.12,
    }
    candidate("L12","Three fixed ids per strip and unconditional tail promises",slots,
              "I next to its own S serves as a head reserve, including an inserted seam, old tiny path",
              extra=gm+im,cap=gm+im)
    pred=dict(slots)
    pred.pop("lagged domain")
    pred.pop("dead slots and pressure")
    pred["first biased slots"]=S*4*u+Z*5*u
    pred.update({"predicted end":S*4*u,"overlap and shifts":S*(4*u+.48),
                 "risk of restored comparison":im*.28})
    candidate("L13","Dense three-node promises with one predicted end",pred,
              "Zero G overwritten by S, zero I by following G or S, separate sentinel for each c",
              extra=gm+im,cap=gm+im)
    side=dict(slots)
    side.pop("lagged domain")
    side["adjacent I and S"]=S*(11*u+.38)
    side["previous S and I"]=S*(7*u+.23)
    side.update({"two dense counters":S*(4*u+.35),"F prefix":Z*4*u,
                 "per-byte I runs":S*(3*u+.47),"stale unused ids":W*1.1})
    candidate("L14","Unconditional paired I cursors with dense domain",side,
              "No I-predecessor lookup inside a bucket, keep S tails by byte, unfilled ids must be safe",
              extra=gm+im,cap=gm+im)
    image=dict(slots)
    image.update({"scatter G with S":S*1.05,"prefix":Z*5*u,
                  "fixed F predecessor":S*2*u})
    image["previous S and I"]=S*(6*u+.38)
    image["lagged domain"]=S*(9*u+.89)
    candidate("L15","Three fixed ids in stable F order",image,
              "S knows the preceding S, but its domain tail is no longer at a simple address",
              extra=gm+im,cap=gm+im)
    reverse=dict(post)
    reverse.update({"reverse kept and prefix":S*3*u+Z*7*u,"reverse carry":A*8})
    candidate("L16","Issue the gap after each S by descending L",reverse,
              "Start at final t and m, reconstruct first-row cuts and carry across the other seam")
    packed=dict(prior)
    packed.pop("skip following I")
    packed["two tails from adjacent id"]=S*3*u
    packed["G prediction and state"]=S*(5*u+.21)+(S-G)*6*u
    packed["G update pressure"]=S*2*u
    packed["coalesced state charge"]=(S+I)*.12
    candidate("L17","Remember t and local tails for adjacent G S I cells",packed,
              "Pending S tail supplies image predecessor, previous t supplies I head, issue provisional G",
              extra=gm,cap=gm)
    delayed=dict(bucket)
    delayed.pop("unused ids")
    delayed.pop("extra working set")
    delayed.update({"compact I ids":I*(8*u+.42),"bucket remap":I*(8*u+.38),
                    "move I descriptors":I*32*.105})
    candidate("L18","Keep contiguous I runs then compact the interval holes",delayed,
              "Requires remapping endpoints and S links on an I-size traversal")
    provisional=dict(side)
    provisional.pop("stale unused ids")
    provisional.update({"clear all I first":S*16*.102,
                        "unfilled domain tail":(S-G)*16*.102,
                        "thin-first flags":S*3*u})
    candidate("L19","Touch every I slot and keep the first one aside even when empty",provisional,
              "A zero initial delta leaves room for a carry on the first slot, all other I in a dense range",
              extra=gm+im,cap=gm+im)
    guards=dict(side)
    guards.pop("G selection")
    guards["G decision unchanged"]=0
    guards["spill or rebranch"]=im*.30
    candidate("L20","Use per-byte positive I ordinals with the old conditional G",guards,
              "Write a zero promise at the cursor and consume it only on a positive arrival",
              extra=im,cap=im)


def gaps():
    # A verified equality allows the already-present G to stand for
    # its matching I on top. Never count an extra terminal, a change
    # in spelling, a drop in raw tape bytes or a second eliminated G.
    choices=[
        ("gap-unit","Advance one G ordinal with a signed correction"),
        ("strip-unit","Use one original L predecessor by strip ordinal"),
        ("gap-scaled","Scale the ordinal jump by the last gap position error"),
        ("strip-scaled","Use a scaled strip ordinal and read L directly"),
        ("gap-catch","Synchronise two increasing gap streams on every I"),
        ("end-lo","Direct check of the low eleven end bits"),
        ("end-512","One verified end per 512 raw positions"),
        ("end-two","Two prior ends per 512 raw positions"),
        ("end-full","Direct candidate by the high end bits, verify full extent"),
        ("online-shared","Shared two-way arrival table by end"),
        ("online-separate","Separate prior G and I tables by end"),
        ("online-oracle","Full-size online tables with no cell collisions"),
    ]
    for j,(mode,title) in enumerate(choices,1):
        r=visibility[mode]
        h=r["found"]
        probes=r["probes"]
        cur="-" in mode and mode.split("-")[0] in ("gap","strip")
        online=mode.startswith("online")
        # Contacts priced at their P19 isolated whole-only contribution.
        # New ids can perturb the remainder. Do not count average BM8.
        debit={
            "raw F":(5*S+Z*3)*u,
            "lookup and verify":probes*((6 if cur else 9)*u+(.38 if cur else .68)),
            "hit selection":r["decisions_missed"]*miss,
            "rewire or reserve":h*((23 if online else 14)*u+1.5),
            "BM8 contingency":spill,
            "function and guards":N*145+I*.26,
        }
        if cur:
            debit["advance with clamp"]=probes*(7 if "scaled" in mode else 4)*u
            debit["prior ordinal and id"]=(S if mode.startswith("strip") else G)*(5*u+.32)
            debit["carry"]=r["catch_miss"]*miss
            if mode.startswith("strip"):
                debit["recover G from predecessor"]=I*(4*u+.6)
        else:
            cells={"end-full":56250,"online-oracle":2*56250,
                   "online-separate":4096,"end-two":2*1758,"end-512":1758}.get(mode,2048)
            debit["slots hot clear"]=cells*N*8*.102
            debit["publish"]=r["writes"]*(6*u+.44)
            if cells>4096:
                debit["on smaller widths"]=S*1.4
                debit["working set"]=probes*2.6
        cap={"contact":h*contacts,"I insertion":h*ip,"borrow":loose}
        pay={"contact":h*contacts,"I insertion":h*ip*.80,"borrow":copy}
        why="Allocate no new I after verifying an old G, cut G from domain only"
        if online:
            cap["both per-byte lists"]=pool
            pay["both per-byte lists"]=pool
            # The I insertion already lives entirely in that pool.
            del cap["I insertion"],pay["I insertion"]
            inner=p.items["L3"]
            debit["local carry and chains"]=sum(inner["charged_ns"].values())/unit-spill
            debit["check first G"]=N*65
            why="Pay for both lists and remove the old image, matching only unsplit interior I"
        if "full" in mode or "oracle" in mode:
            why+=". Guard narrow original strips and pay a large separate directory"
        add("T"+str(j),title,cap,pay,debit,why)
    totals={r["rule"]:int(r["nodes"]) for r in p.tsv("P18/totals")}
    drop=totals["stock"]-totals["all"]
    residual=totals["all"]-totals["whole"]
    assert drop==75878 and residual>0
    add("T13","Resolve all partial empty intervals with a monotone merge",
        {"contacts":partial,"net nodes":drop*ip,"copy":loose},
        {"contacts":partial,"net nodes":drop*ip*.69,"copy":copy},
        {"raw F":(5*S+Z*3)*u,"merged cursor":(G+I)*(12*u+.43),
         "gap catch":visibility["gap-catch"]["catch_miss"]*miss,
         "interval splits":(R["GI"]-R["GI_exact"])*(27*u+7),
         "extra nodes":residual*(8*u+.77),"BM8 contingency":spill},
        "Carry partials to the next I, preserve all cuts and both widths")
    add("T14","Join on equal endpoints by rasterising start and end bits",
        {"contacts":contacts*R["GI_exact"],"I":ip*R["GI_exact"],"copy":loose},
        {"contacts":contacts*R["GI_exact"],"I":ip*R["GI_exact"]*.87,"copy":copy},
        {"two full bitmaps":N*2*112500*.105,"address":(G+I)*12*u,
         "ordinal select":I*(21*u+2.4),"resolve":R["GI_exact"]*14*u,
         "validate":visibility["end-full"]["decisions_missed"]*miss,"BM8 contingency":spill},
        "Separate start and end hits are insufficient without the same intervening ordinal")


def complements():
    add("A1","Write one packed F token per original strip",
        {"scatter":part("scatter"),"rank":part("rank"),"copy":loose},
        {"one word":.43*(part("scatter")+part("rank")),"copy":copy},
        {"shifts":S*4*u,"range cap":N*196,"fallback":S*.17,
         "BM8 contingency":mid},
        "Needs 18-bit rank and 14-bit id guard, leaves replay")
    add("A2","Place the rank pair into the dormant bottom lane and a short permutation",
        {"pair":part("scatter"),"id":part("get_id"),"copy":loose},
        {"lighter scatter":.53*part("scatter"),"id":.45*part("get_id"),"copy":copy},
        {"id scatter":S*4*u,"recover t":S*(6*u+.77),"provisional word":S*3*u,
         "BM8 contingency":mid},
        "Permutation and dependent domain lookup still present")
    add("A3","Replace image order by one threaded S list for every byte",
        {"scatter":part("scatter"),"rank":part("rank"),"id":part("get_id"),"copy":loose},
        {"scatter":part("scatter"),"id":part("get_id"),"copy":copy},
        {"temporary links":S*(9*u+.76),"replay dependence":S*2.6,
         "seams":seam*.78,"BM8 contingency":mid},
        "Removes one scratch array but leaves the dependent replay")
    add("A4","Store a bitmap of positive deltas beside fixed image pairs",
        {"I choice":im,"scatter":part("scatter"),"copy":loose},
        {"I choice":im,"scatter":.4*part("scatter"),"copy":copy},
        {"prefix":Z*6*u,"set bit":S*(7*u+.6),"scan":I*(8*u+.86),
         "seams":seam*.62,"nearby slots":W*1.2,"BM8 contingency":spill},
        "The S path remains, classify a second time on nonzero slots")
    # Only price reachability if the addresses supplied by this builder
    # can be used during the existing bottom or top walk directly.
    bottom=p.BOTTOM*R["tt"]/p.tick
    add("A5","Track bottom ordinal through every splice from both tails",
        {"bottom":bottom}, {"bottom":bottom*.84},
        {"two rank differences":R["steps"]*(8*u+.56),"two live tails":L*(4*u+.43),
         "BM8 contingency":spill},
        "The old 0.741 ms full-walk bound is before paying the new splice state")
    add("A6","Build byte-contiguous terminal blocks and stitch boundaries after each block",
        {"pool":pool,"copy":loose},{"pool":pool,"copy":copy},
        {"emit slab":S*(14*u+.6),"local links":I*(12*u+.8),"old S":S*(7*u+.64),
         "block boundaries":S/32*(71*u+15),"seam":seam,"carry chains":A*15,
         "unused slots":W*1.5,"BM8 contingency":spill},
        "Fewer long backward writes at the price of block tails and slack")


def main(out):
    locality()
    gaps()
    complements()
    assert len(p.items)==40
    p.render(out)
    ledger=out/"ledger.json"
    data=json.loads(ledger.read_text())
    data["round4"]=dict(w1=w1,q3=q3,reference=p.base,S=S,G=G,I=I,unused=W,unit=unit,
                        positive_I=ip,contact=contacts,partial=partial,copy=copy,
                        loosened_copy=loose,spill=spill,pool=pool,replay=part("replay"),
                        scatter=part("scatter"),gross=gross,G_choice=gm,I_choice=im,
                        seams=seam,advance=advance,dist=dist)
    ledger.write_text(json.dumps(data,indent=2)+"\n")
    page=out/"prices.md"
    page.write_text(page.read_text().replace("# Prices on the direct route",
       "# Round 4 · incremental on Q3").replace("125.757 ms",f"{p.base:.3f} ms (projected Q3)"))


if __name__=="__main__":
    main(Path(sys.argv[1]))
