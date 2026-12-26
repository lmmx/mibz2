"""Paper prices. Terminal order and queue cuts over the provisional Q3 control."""
import json
from pathlib import Path
import sys

import prices as p

# All terms before add() use P24's 117 training blocks. U is the same
# proxy used in the previous rounds. Missing terms are unchanged.
C=p.total("P24/counts")
H=p.total("P13/counts")
A=p.total("P26/padding")
R=p.Q
b=p.tsv("P27/base")[0]
bottom=float(b["bottom"])
wire=float(b["wire"])
append=float(b["append"])
base={"wire":wire,"append":append,"bottom":bottom}
gross=sum(base.values())
B,P,N,X,M,K,L=[C[k] for k in ("bands","records","terminal","extensions","rows","chunks","blocks")]
queues=R["queues"]
rare=R["suffix"]+R["interior"]
refills=H["refills"]
Z=256*L
u=.25
miss=14
unit=p.B/B*p.tick
sensitivity=p.M/M*p.tick
libcost={int(r["t"]):r for r in p.tsv("P28/wide")}
taps={r["storage"]:r for r in p.tsv("P28/summary")}
peaks={(int(r["workers"]),r["scheme"]):r for r in p.tsv("P28/peaks") if r["step"]=="32"}
w1=next(float(r["gain_ms"]) for r in p.tsv("prices/rank") if r["key"]=="W1")
q3=next(float(r["gain_ms"]) for r in p.tsv("prices3/rank") if r["key"]=="Q3")
p.base-=w1+q3
p.old_anchor={k:v-w1-q3 for k,v in p.old_anchor.items()}


def add(key,title,cap,credit,debit,note):
    def scale(x):
        if isinstance(x,dict):
            return {k:v*unit for k,v in x.items()}
        return x*unit
    p.put(key,title,scale(cap),scale(credit),scale(debit),note)


def ref(region,k="U"):
    v=[float(r[k]) for r in p.tsv("P25/budget") if r["region"]==region]
    assert len(v)==2
    return sum(v)/len(v)


def top_charge(mode):
    # Current Band append is fully credited, so retain only the
    # original top node reads as a credit. Old bottom has its own line.
    r=[x for x in p.tsv("P28/cache") if x["mode"]=="old" and x["phase"]=="warm"]
    node=sum(int(x["cold1"])+4*int(x["last1"]) for x in r)/len(r)
    new=taps[mode]
    return .6*float(new["warm"])+.4*float(new["cold"])-node


def read_delta(mode):
    return float(taps[mode]["read16"])-float(taps["eight"]["read16"])


def reserve(scheme):
    old=peaks[10,"base"]
    now=peaks[10,scheme]
    words=int(now["init"])-int(old["init"])
    # Charge the observed round-robin demand even though one worker
    # suffices for the isolated training model. Include geometric growth.
    cap=max(0,int(now["cap"])-int(old["cap"]))
    return words*.47+cap*.09


# Signature and lifetime changes near BM8 affected multiple prior
# builds equally. Charge 35% of the observed extra issue as in R4.
spill=.35*.25*(8786849+8107312)/2
writer_setup=Z*3*u+queues*(31*u+4)+L*85
boundary=ref("refill")+refills*(19*u+.95*miss)
ext=X*(25*u+4)
patch=P*1*u+rare*(10*u+4)
check=L*122
paid={"setup":writer_setup,"guards":check,"cut updates":boundary,
      "extensions":ext,"patch":patch,"BM8 risk":spill}


def body(mode,t=32,zip_prob=.55):
    # P27 models two instructions to broadcast a high half. Extra
    # two for the pattern interleaving little-endian elements.
    r=libcost[t]
    return {"copy":float(r["issue"])-zip_prob*int(r["vectors"])*u,
            "copy decisions":float(r["branch"]),
            "read data":float(r["memory"])+read_delta(mode),
            "top writes and node read difference":top_charge(mode),
            "broadcast risk":P*zip_prob*2*u}


def standard(mode,t=32,z=.55,scheme=None):
    # Instructions in addition to the P27 loop. All are hypotheses,
    # including whether widening uses 3 or 4 instructions per quartet.
    # Producer includes cut test, selecting the physical address,
    # coding, links, checked slot, stamp, and packing. Reader includes
    # descriptor, next, destination increment, bounds, first test,
    # LE unpacking and loop exit. Patch and split control are separate.
    build,consume={"eight":(17,21),"twelve":(15,20),
                   "moved":(12,19),"dense":(17,19)}[mode]
    r={**paid,**body(mode,t,z),
       "producer":P*build*u,"consumer":P*consume*u,"id dependence":P*.51,
       "contiguous span checks":P*.2,"residual registers":B*1.5*u,
       "reservation":reserve(scheme or ("forced" if mode=="moved" else "spare"))}
    return r


def direct():
    active="Every direct span issued in F. Next terminal pointer drives sequential destinations"
    add("D01","Stamp 8 B after tape and widen 16 with OR",base,base,standard("eight",16,0),
        active+", full padding")
    add("D02","Stamp 8 B after tape and interleave 32 low and high halves",
        base,base,standard("eight"),active+", 31 initialized guard words")
    add("D03","Stamp 12 B with separate address, header and link",base,base,standard("twelve"),
        "No unpacking a joint width-address field, 12 B unaligned strides")
    add("D04","Reuse moved terminal cells for all physical parts",base,base,standard("moved"),
        "Keep original width and next for simple nodes, four words per id, grow reservation")
    r=standard("moved",scheme="guard")
    share=int(peaks[10,"guard"]["records"])/P
    add("D05","Move nodes only when initialized growth fits the old capacity",base,
        gross*share,{k:v*share if k not in ("reservation","BM8 risk","guards") else v
                     for k,v in r.items()},
        "Round-robin exposure, includes the ordinary path on capacity failure")
    r=standard("eight",32,0)
    r["consumer"]-=P*u # direct OR preparation
    add("D06","Encode ready high bits for 32-wide zero extension and OR",base,base,r,
        "Full-width packed code field, keep the OR beyond widening")
    r=standard("eight")
    r["patch"]=P*(3*u+.06)+rare*(9*u+3+miss)
    r["producer"]+=B*2*u
    add("D07","Mark only suffix and quartet destinations on insertion",base,base,r,
        "Avoid writing the consumed slot on common steps at the cost of a per-step flag test")
    r=standard("eight")
    r["patch"]=rare*(25*u+6)+P*5*u
    r["top writes and node read difference"]+=P*.11
    add("D08","Chain pending RLE edits through the descriptor high half",base,base,r,
        "Dispatch on a reserved id and update each target during wire")
    r=standard("dense")
    r["id dependence"]=P*.175
    r["ordinal walk"]=bottom*.96
    r["extra count prefix"]=X*(16*u+2)+N*3*u
    add("D09","Give every terminal a contiguous ordinal and put cuts on a side chain",base,base,r,
        "Needs a B-order walk, extension splice and non-sequential append to the ordinals")
    r=standard("eight")
    r["reservation"]=C["slots"]*2*.47+L*110
    r["consumer"]-=P*u
    r["excess live lines"]=C["slots"]*.15
    add("D10","Borrow the raw strip vector after its last read",base,base,r,
        "At least two initialized words per address, no use of capacity as live data")
    r=standard("moved")
    r["id dependence"]=P*.22
    r["reverse masks"]=P*(4*u+.22)+X*(15*u+2)+L*20
    r["centre guard"]=P*3*u+L*71
    add("D11","Preserve both terminal links and fill from both ends",base,base,r,
        "Inward stores need source slack on both sides plus protection where the fronts meet")
    r=standard("moved")
    r["id dependence"]=P*.34
    r["two cursors"]=P*4*u+K*(4*u+2)
    r["early cut totals"]=refills*(12*u+6)+Z*2*u
    r["BM8 risk"]+=.25*spill
    add("D12","Start the second bottom cursor at the original midpoint cut",base,base,r,
        "Requires a second root with a known output count and a hard stop at their seam")


def split():
    # Modify *how* the piece order is obtained. Baseline 32-wide
    # store, 8 B sparse records, after tape. Retain the same link.
    s=standard("eight")
    r=s.copy()
    r["cut updates"]*=.62
    r["header list"]=K*(14*u+.7)+Z*6*u+refills*(16*u+.8)
    r["producer"]+=P*2*u
    add("Y01","Assign a physical prefix to every nonempty queue chunk before sealing",
        base,base,r,"Build a small list of piece starts, skipping empty epochs")
    r=s.copy()
    r["extensions"]*=.30
    r["cut updates"]*=.65
    r["index by saved active class"]=P*(7*u+.2)+refills*(23*u+8)
    r["slow steps"]=H["slow"]*(20*u+6)
    add("Y02","Seal the first address only, refill from the byte id on bottom",base,base,r,
        "The bottom arrival order needs a random-access chunk index and the original epoch")
    r=s.copy()
    r["cut updates"]*=.58
    r["logical prefix replay"]=K*(22*u+3)+queues*(25*u+4)
    r["epoch decisions"]=P*4*u+refills*(6*u+4)
    add("Y03","Use per-byte queue division for physical position at bottom",base,base,r,
        "Divide by constant 1008, recover epoch separately when the chunk straddles a cut")
    r=s.copy()
    r["extensions"]*=.12
    r["patch"]-=rare*u
    r["second piece array"]=X*(19*u+4)+N*(4*u+.9)
    add("Y04","Store only homogeneous heads by terminal and suffixes in a flat array",base,base,r,
        "Special tag and cold entry for every multi-piece node, one header lookup remains")
    r=s.copy()
    r["extensions"]*=.76
    r["cut updates"]*=.61
    r["new loop"]=B*(5*u+.32)+refills*(17*u+5)
    r["resume"]=X*(26*u+4)
    add("Y05","Split the outer seal loop at physical boundaries",base,base,r,
        "Resumable word and metadata state across physical cuts, dictionary once per logical band")
    r=s.copy()
    r["patch"]=P*2*u
    r["rank tree"]=N*(12*u+1.4)+rare*40+Z*7
    add("Y06","Resolve rare destination tags by sparse prefix lengths",base,base,r,
        "Top and bottom ids are not consecutive, so store a predecessor chain and samples")
    r=s.copy()
    r["producer"]-=P*2*u
    r["copy decisions"]*=.56
    r["additional tags"]=P*(6*u+.3)+int(libcost[32]["iterations"])*(5*u+1.2)
    r["emitting microsteps"]=r["copy decisions"]*.75
    r["microstep edges"]=P*(4*u+1)
    add("Y07","Pre-expand sealed physical spans to a linked list of 32-rank steps",base,base,r,
        "For each full step issue another short record, increasing dependencies and producer loops")
    r=s.copy()
    r["id dependence"]*=.49
    r["short prefix gather"]=P*(4*u+1.5)+N/8*(15*u+5)
    r["scratch splice"]=N*2*u
    add("Y08","Gather eight successive records and wire in a second local loop",base,base,r,
        "Reduces per-burst register overlap with seal, still a serial pointer for every successor")
    r=s.copy()
    r["producer"]-=P*3*u
    r["consumer"]+=P*u
    r["dictionary ranges"]=Z*12+P*5*u+H["long"]*(14*u+miss/2)
    add("Y09","Store code differences relative to the first nonliteral in each byte",base,base,r,
        "Literal runs and LONG reuse disrupt the dense code ordinal")
    r=s.copy()
    r["cut updates"]*=.35
    r["separate streams"]=P*(6*u+.4)+K*(18*u+1)+B*u
    r["queue endpoints"]=P*.45+refills*(26*u+10)
    add("Y10","Record queue offsets in F with a second epoch-only cursor on bottom",base,base,r,
        "Save transitions when adjacent bottom records use the same byte")
    r=s.copy()
    r["copy decisions"]*=.85
    r["length index"]=B*(17*u+.82)+M*.019
    r["conflicts"]=A["short_conflict8"]*(32*u+12)+P*1.25
    add("Y11","Bucket complete groups by length and keep short tails ordered",base,base,r,
        "Untouched complete groups must survive any padded predecessor stores")
    r=s.copy()
    r["copy decisions"]*=.8
    r["copy"]*=1.16
    r["long guard"]=P*(4*u+.1)+K*6
    add("Y12","Use 64 ranks above a guaranteed in-chunk minimum length",base,base,r,
        "Another size decision per record, guarded last-group substitution")


def current():
    slow=ref("slow-wide-loop")+ref("slow-tail")
    overhead=ref("slow-frame")+ref("reload")+ref("split")+ref("spill")
    slow_all=slow+overhead+ref("refill")
    near=H["aligned"]/refills
    # New hot AVX fill work at long-band average, P25. Keep the
    # geometry-sensitive dispatch and short path. Never remove the
    # refill credit if the old cursor itself must do the work.
    avx=H["slow_rows"]*(ref("avx-wide-loop")/158197/32)
    extra=P-B
    add("V51","Emit an AVX-callable Band for each physical subspan",slow_all,slow_all,
        {"new AVX":avx,"tails":34961*19,"refill":ref("refill"),
         "hot guard":B*3*u,"seam test":B*3*u+refills*miss,"extra records":extra*18,
         "producer boundaries":refills*19,"BM8 risk":spill},
        "Double exposure to seam discovery and a new fast-path guard")
    add("V52","Refill before using the existing callback at aligned cuts only",slow_all,
        (slow+overhead)*near,{"AVX":avx*near,"tails":H["aligned"]*19,
        "outer test":H["slow"]*(6*u+3),"rejoin":H["aligned"]*(20*u+6),
        "control pressure":B*.21},
        "At best the cases beginning at an empty cursor, some cross again")
    add("V53","Generate an extended chunk slice for short aligned overreads",ref("avx-rest"),
        3275*22+1991*6,{"extending the slice":B*4*u+refills*9,
        "tail path":3275*6,"retained pressure":B*.2},
        "Masked stores protect destinations, only a few short sources are at the end")
    add("V54","Clone one physical chunk boundary to absorb tiny crossings",slow_all,
        (slow+overhead)*.14,{"copy":refills*(11*u+6),"header patch":K*(18*u+1),
        "epoch guard":B*3*u,"AVX tails":avx*.13,"source fill":refills*12},
        "Cannot merge epochs with differing upper halves")
    add("V55","Turn cursor transfer into a single bias plus stop",ref("cursor")+overhead,
        ref("cursor")*.57+overhead*.35,{"cursor arithmetic":B*4*u,"new stop":refills*(21*u+2),
        "fallthrough":H["slow"]*8,"range guards":B*.28},
        "The fast callback still requires the full initialized span")
    add("V56","Issue short-safe writes only in F before a wide untouched neighbour",
        ref("avx-mask-pair"),ref("avx-mask-pair")*A["neighbour16"]/A["short16"],
        {"read neighbour":P*(5*u+.6),"width and order":P*(4*u+.2*miss),
         "widen":A["neighbour16"]*6,"extra hazard guard":X*8},
        "Cannot infer this certificate from a later immediate successor alone")
    add("V57","Spillless refill from a compact cut table before each byte",
        ref("refill")+ref("reload"),ref("refill")*.58+ref("reload")*.7,
        {"cut compact":refills*(31*u+3),"queue start":queues*(11*u+3),
         "read":refills*(12*u+4),"handover":P*u},
        "One extra table to build and read, original consumer keeps its guards")
    add("V58","Defer crossed bands to a dense tail of source-addressed work",
        slow_all,slow_all,{"copy":avx,"tails":34961*20,"refill":ref("refill"),
        "address and stamp":34961*23,"consumer loop":34961*12,"extra guard":B*2*u,
        "back to the queue":H["slow"]*(17*u+3)},
        "Out-of-order tail stores must be exact and revisit scattered destinations")


def main(out):
    direct()
    split()
    current()
    assert len(p.items)==32
    p.render(out)
    f=out/"ledger.json"
    d=json.loads(f.read_text())
    d["round5"]=dict(reference=p.base,w1=w1,q3=q3,B=B,P=P,M=M,X=X,K=K,N=N,queues=queues,rare=rare,
                     base=base,unit=unit,unit_rows=sensitivity,spill=spill,common=paid,
                     sparse=top_charge("eight"),moved=top_charge("moved"))
    f.write_text(json.dumps(d,indent=2)+"\n")
    f=out/"prices.md"
    f.write_text(f.read_text().replace("# Prices on the direct route",
                 "# Round 5 · terminal order over Q3").replace("125.757 ms",f"{p.base:.3f} ms (projected Q3)"))


if __name__=="__main__":
    main(Path(sys.argv[1]))
