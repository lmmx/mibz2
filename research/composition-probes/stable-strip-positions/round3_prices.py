"""Round 3. Paper-only prices relative to the provisional W1 path."""
from pathlib import Path
import json
import sys

import prices as p

ROOT=Path(__file__).resolve().parent


def avg(name,**subset):
    rs=[float(r["U"]) for r in p.tsv(name) if all(r[k]==v for k,v in subset.items())]
    assert len(rs)==2
    return sum(rs)/2


def modes(key):
    return {r["method"]:{k:int(v) for k,v in r.items() if k!="method"}
            for r in p.tsv(key+"/summary")}


def budget(s,*parts):
    return sum(avg("P14/budget",stage=s,part=k) for k in parts)


def costs(*parts):
    return sum(avg("P16/events",part=k) for k in parts)


w1=next(float(r["gain_ms"]) for r in p.tsv("prices/rank") if r["key"]=="W1")
p.base-=w1
p.old_anchor={k:v-w1 for k,v in p.old_anchor.items()}
A=modes("P12")
L=modes("P15")
H=p.total("P13/counts")
F=p.total("P16/sizes")
B=H["bands"]
expand=p.B/B
unit=expand*p.tick  # training U -> ns per full file in this paper model
miss=14
u=.25
q=budget("edit","setup","queue","j2","j3","bands","bands-emit","suffix","suffix-emit")
search=budget("edit","j2","j3")
band=budget("seal","append")+budget("wire","read")
extra=budget("wire","loop")
scan=costs("entry","body","last","return")
copy=costs("copy")
eq=costs("equality")
flat=avg("P6/parts",region="before")
guard=H["blocks"]*256
charges={}


def add(key,title,ceiling,credit,debit,note):
    def convert(v):
        if isinstance(v,dict):
            return {k:x*unit for k,x in v.items()}
        return v*unit
    charges[key]=(ceiling,credit,debit)
    p.put(key,title,convert(ceiling),convert(credit),convert(debit),note)


def query(mode,lift=False):
    # The direct suffix consumer is common to these options. Use the
    # original suffix cost + safety for its first-letter guard, locating
    # counts, and a modest saving from the P15 endpoint reuse.
    r=(L if lift else A)[mode]
    raw=bool(r["source_u16"])
    rawflat="flat" in mode
    source=(r["aa_source"] if lift else r["source_reads"]-r["suffix_source"])
    heads=(r["aa_links"] if lift else r["link_reads"]-r["suffix_link"])-(0 if raw else source)
    tests=(r["decision"] if lift else r["compound"]-r["suffix_compound"])
    mid=(r["aa_mid"] if lift else r["left"]+r["right"])
    label=r["dictionary" if lift else "dict"]
    jump=r["jump" if lift else "epoch_start"]
    # Queue midpoints use address arithmetic and one little-endian load.
    # Cost midpoint direction and bounds separately from the J1 guard.
    extra=r["global_mid"] if lift else 0
    result={
        "entry, starts, active":guard*6*u+r["active"]*(13*u+5.5),
        "suffix inclusive":budget("edit","suffix","suffix-emit")*(1.12 if lift else 1.23),
        "locator, push and cap":1973*(36*u+3*12+8),
        "source u16" if raw else "source edge":source*((8*u+.95) if raw else (7*u+1.95)),
        "edge hop":heads*(10*u+2.35+.75),
        "first range":0 if rawflat else tests*(5*u+.205*miss),
        "second range":r["second"]*(5*u+.20*miss),
        "dictionary":label*(25*u+1.05*miss+2.5),
        "midpoint and direction":mid*(10*u+.41*miss)+extra*2*u,
        "sign saved":mid*(4*u if lift else 0),
        "cold and prologue":H["blocks"]*460,
    }
    if rawflat:
        # Comparing an extracted first letter is cheaper than two J1
        # thresholds, but the continuation branch still exists.
        result["literal comparison"]=tests*(2*u+.15*miss)
        result["third shape"]=r["third"]*(2*u+.12*miss)
    if raw:
        seg=r["queue_seg"]
        result.update({
            "physical segments":seg*(35*u+1.05*miss+4.1),
            "cut, skip, jump":r["cut"]*(7*u+1.6)+jump*(8*u+2.8),
            "bounds":r.get("guard",0)*(5*u+.15*miss),
            "endpoint":(r["first"]+r["last"] if lift else seg*1.5)*(5*u+.14*miss),
            "segment exit":seg*.53*miss,
            "fixed levels":r.get("slot",0)*2*u,
            "view and remaining lifetime":H["blocks"]*115,
        })
    else:
        look=r["band_mid"]+r["band_open"]+r["band_more"] if lift else r["band_test"]+r["band_take"]
        result.update({
            "decode band end and span":look*(14*u+2.75),
            "loop exits":r["active"]*1.06*miss,
            "ordinal cut":r.get("ordinal",0)*(6*u+.34*miss),
            "backwards":r.get("backwards",0)*(6*u+miss),
        })
    return result


def queues():
    # P11/12 and P15 proposals charge the whole new consumer. No
    # credit for interior, sort, scheduling, rewriting or the chase.
    for key,mode,lift,title,note in [
        ("Q1","chunks",False,"Search physical queue slices in order","No epoch skip, walk to the first possible segment"),
        ("Q2","chunks-epoch",False,"Seek the existing epoch cuts then binary search","Keep the final midpoint reread"),
        ("Q3","queue-both",True,"Save the last left rank and sign after both endpoint tests","Re-read neither the endpoint nor the winning probe"),
        ("Q4","queue-last",True,"Only test the last rank before carrying the lower bound","One fewer branch, more midpoint work"),
        ("Q5","queue",True,"Carry the lower bound with no endpoint check","More midpoints even on absent targets"),
        ("Q6","fixed-both",True,"Descend by index bits in selected queue segments","An out-of-span bit must not load"),
        ("Q7","chunks-j1",False,"Guard each physical segment by J1 before any hop","Pay duplicate reads at the boundary"),
        ("Q8","chunks-flat",False,"Read the words directly and delete the J1 map","Up to three dependent hops, no rank test"),
        ("B1","bands",False,"Compare packed band endpoints directly against aaa","No exposure of outq, keep signed search inside the selected band"),
        ("B2","bands",True,"Save the ending band comparison and recover its equal suffix","Bound backscan by hit cap and reread in rank order"),
        ("B3","bands-epoch",False,"Clip packed band search by two epoch ordinals","Three lower bounds to reach the same interval"),
        ("B4","bands-flat",False,"Get all three letters via bands and delete J1","Extra dictionary and link loads"),
        ("O5","bands2",True,"Search ordered bands using J2 and one-hop third tests","Retain J2 table and old suffix access"),
        ("G1","global",True,"Reject with a single signed global lower bound","Pass only positive bytes to existing bands"),
        ("G2","global2lo",True,"Seek J2 once then one-sided J3","First search skips some third-letter probes"),
        ("G3","global23",True,"Keep both J2 bounds and save the J3 upper search","Less work per third test, compare the queue directly afterwards"),
    ]:
        credit={"queries":q}
        if mode.endswith("-flat"):
            credit["remove starts"]=flat
        cost=query(mode,lift)
        if key=="Q6":
            cost["irregular bit exit"]=L[mode]["guard"]*.4*miss
        if key=="O5":
            cost["suffix inclusive"]=budget("edit","suffix","suffix-emit")
        add(key,title,sum(credit.values()),credit,cost,note)
    r=L["queue-both"]
    # Alternate predicate: after the range test, update only a scalar
    # order bit. Confirm the winning sign with one additional probe.
    cost=query("queue-both",True)
    cost["sign saved"]=0
    cost["midpoint and direction"]=r["aa_mid"]*(14*u+.14*miss)
    cost["replay candidate"]=r["saved"]*(26*u+5+.55*miss)
    cost["serial select"]=r["aa_mid"]*2.8
    add("Q9","Keep only a less-than bit and confirm the winner",q,q,cost,
        "Conditional moves can serialize the next edge and may not form")
    cost=query("chunks-epoch",False)
    cost["physical segments"]*=.68
    cost["write directory"]=p.Q["chunks"]*(15*u+1.5)
    cost["retain links"]=guard*2.3
    add("Q10","Directory of segment ids written during ordinary wire",q,q,cost,
        "Skip only linked jumps, charge directory fills and touches")
    cost=query("vector",False)
    cost["materialize"]=H["edges"]*(3*u+.54)
    cost["rank view"]=4*H["edges"]*.022/p.tick
    add("Q11","Linearize the byte queues before the edit",q,q,cost,
        "Extra row traversal disqualifies even an optimistic search")
    # Existing one-hop comparisons retain their table, band and suffix costs.
    branches=(114555+118944)/2.
    probes=175770
    add("G4","Conditional moves on both boundaries of each global search",
        search,branches*.69*miss,
        {"select":probes*3*u,"critical dependency":probes*2.8,"direction fallback":branches*.09*miss},
        "Keep the J2 table, four independent full searches and every band test")


def sealing():
    rprice=costs("raw","unpack")*H["literal"]/B
    duplicate=copy*(.55*H["hit"]/H["long"]+.45*H["hit_bytes"]/H["long_bytes"])
    prep={"split hash":H["long"]*(5*u+.63),"last check":H["hit"]*(6*u+.12*miss),
          "changed locality":F["long"]*2.1}
    add("S1","Hash tape and terminal before append",copy,duplicate,prep,
        "Keep the old hash exactly, pay equality, never append duplicate payloads")
    add("S2","Bypass empty tape and move literal mass into m",costs("raw","unpack"),rprice,
        {"literal branch and merge":B*(2*u+.03*miss),"nonliteral mass":(B-H["literal"])*u},
        "Empty word test precedes unpack, conditional sum on all other words")
    tail={"entry and suffix":costs("entry","return"),"small word":F["small"]*(40*u+miss),
          "exit and overlap":F["long"]*(10*u+1.04*miss)}
    def check(groups,ops,lines):
        return dict(tail,windows=F[groups]*(ops*u+lines))
    add("S3","Test eight quartet starts with shifted u64 loads",scan,scan,check("w8",17,.52),
        "Four overlapping scalar loads and byte-zero test, no new storage")
    add("S4","Check sixteen quartet starts from four overlapping windows",scan,scan,check("w16",23,.65),
        "Safe fixed-width byte comparisons and a separate 17 to 19 tail")
    add("S5","Reduce four sixteen-start masks per back edge",scan,scan,
        dict(tail,windows=F["w16"]*(18*u+.71),batches=F["w64"]*(11*u+2.2),
             remainder=F["long"]*(12*u+.4*miss)),
        "One reduction per 64 starts, variable remainder and repeated loads")
    # Single traversal of source on a miss after exact hash. Bounded
    # groups extend a Vec in order, with no long rescan after append.
    add("S6","Pre-hash and copy with a quartet test in the same loop",scan+copy,
        {"scan":scan,"copy":copy},dict(tail,**prep,
         windows=F["w16"]*(23*u+.95),stores=F["bytes"]*(.0625+.12),
         grows=F["w16"]*(7*u+.52),reserve=F["long"]*5),
        "Assume safe small extend is inlined, pay capacity checks and seam tails")
    add("S7","Pre-hash then scan directly into a resized destination",scan+copy,
        {"scan":scan,"copy":copy},dict(tail,**prep,
         windows=F["w16"]*(24*u+.95),stores=F["bytes"]*(.0625+.08),
         zeros=F["bytes"]*.022/p.tick,resize=F["long"]*18),
        "Safe resize also initializes output and may invoke memset")
    add("S8","Carry a quartet summary at every flat join",scan,scan,
        {"joins":p.R["put"]*(24*u+4.7),"sidecar":p.R["put_bytes"]*.4,
         "suffix":costs("entry","return"),"atom tests":p.R["steps"]*.65},
        "Exact cross-word certificates execute before knowing which joins survive")
    add("S9","Populate interior hits at seal instead of emitting bands",
        budget("edit","rest"),.093*budget("edit","rest"),
        {"copy hits":3875*(12*u+3.0),"relocate to preserve order":3875*8,
         "scan sites":189*38,"postpone sorting":H["blocks"]*70},
        "The 4,096 refusal and AA then suffix order still apply")
    add("S10","Pre-hash and test sixteen starts on misses",scan+copy,
        {"scan":scan,"duplicate":duplicate},dict(check("w16",23,.65),**prep,
         branch=F["long"]*1.75),
        "Combine before-append lookup and separate word check, same hash and flags")


def fusion():
    # Raw Q3 enables the fused cases but could have been used alone.
    base=query("queue-both",True)
    loss=p.plain["plain_vector"]/unit
    sims={r["scheme"]:r for r in p.tsv("P13/workers") if r["workers"]=="10"}
    share=int(sims["fit"]["bands"])/B
    def zero(scheme):
        return (int(sims[scheme]["init_words"])-int(sims["base"]["init_words"]))*4*.022/p.tick
    def combine(key,title,f,allocation,note,chunked=False):
        credit={"prefix":q,"band append and read":band*f,"second loop":extra*f*.80}
        costs=dict(base,**allocation)
        costs.update({
            "safe fill":loss*f,
            "live traversal state":f*B*(9*u+.45),
            "bit eligibility":H["blocks"]*68+f*B*2*u,
            "cold refill":H["slow"]*f*(34*u+.48*miss),
            "cursor":guard*(6*u+1.2),"dispatch":H["blocks"]*170,
        })
        if chunked:
            costs["safe fill"]*=.75
            costs["group boundary"]=p.Q["chunks"]*(28*u+1.3*miss)
            costs["split spans"]=H["refills"]*(14*u+.60*miss)
        add(key,title,q+band+extra,credit,costs,note)
    combine("F1","Wire during seal only when the edge allocation fits",share,
            {"warm grow":zero("fit"),"fallback locality":H["blocks"]*330},
            "Ten workers, same cap, old path for the rest, full queue query on both")
    combine("F2","Join wire and seal with disjoint high-water links",1,
            {"new region":zero("grow"),"resident charge":4*321416*.04},
            "Grow simultaneous links and arena, pay safe portable refill")
    combine("F3","Keep the live arena past raw triples",1,
            {"reinitialize":4*H["loan_extra"]*.022/p.tick,"loan":H["blocks"]*170},
            "Front exposure and new initialized storage every block")
    combine("F4","Loan strip backing after copying its triples",1,
            {"reinitialize":4*H["loan_after"]*.022/p.tick,"copy":4*H["copy_first"]*.022/p.tick,
             "loan":H["blocks"]*180},
            "First move active triples then restore front length")
    combine("F5","Drain direct from seal by whole chunk pieces",1,{"grow":zero("grow")},
            "Grant partial recovery of portable width loss, debit extra cuts",True)
    add("F6","Unpack Band to three aligned u32 fields",band,band*.37,
        {"larger footprint":B*8*.122,"extra store and read":B*3*u,
         "extra capacity":H["blocks"]*510},
        "Increased bandwidth and type footprint, still rewrites the full list")
    add("F7","Derive the compact band code from its nonliteral ordinal",band,band*.31,
        {"count":B*4*u,"ordinal flags":B*.96,"long side table":H["long"]*(9*u+miss)},
        "Literal and LONG reuse need a separate rule")
    add("F8","Build a fixed stride slab of bands beside the node buffer",band+extra,band*.71,
        {"slab state":B*(7*u+.14*miss),"checkpoints":B/96*51,"loss":loss,
         "slab footprint":H["blocks"]*140},
        "Does not remove the last consumer, carry state at every drain")
    # A joint survivor must benefit against each of the independent
    # arms. No extra control screening of a failed factor.
    qs=charges["Q3"]
    ss=charges["S4"]
    assert isinstance(ss[1],float)
    add("C1","Signed epoch query plus sixteen-start LONG check",q+scan,
        {"queries":q,"long":scan},dict(qs[2],**ss[2],coupling=H["blocks"]*600),
        "Conditional third slot only if both distinct factors survive separately")


def main(out):
    queues()
    sealing()
    fusion()
    p.render(out)
    ledger=out/"ledger.json"
    payload=json.loads(ledger.read_text())
    payload["round3"]=dict(W1_gain=w1,baseline=p.base,train_to_full=expand,
                           unit=unit,Q=q,search=search,band=band,extra=extra,
                           scan=scan,copy=copy,equal=eq,starts=flat)
    ledger.write_text(json.dumps(payload,indent=2)+"\n")
    page=out/"prices.md"
    page.write_text(page.read_text().replace("# Prices on the direct route",
       "# Round 3 · incremental on W1").replace("125.757 ms","125.193 ms (projected W1)"))


if __name__=="__main__":
    main(Path(sys.argv[1]))
