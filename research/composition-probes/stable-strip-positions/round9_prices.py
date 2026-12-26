"""Price early positive B and a genuine deletion of the all-S image replay."""
import json,sys
from pathlib import Path
import prices as p
import round7_prices as r
import round8_prices as prev

prior={**prev.prior,"H81":r.mean("prices8/rank","gain_ms",key="H81")}
p.base-=prior["H81"]
p.old_anchor={k:v-prior["H81"] for k,v in p.old_anchor.items()}
S,G,I,L,Z=r.S,r.G,r.I,r.L,r.Z
u,miss=r.u,r.miss
a=r.values("P64/totals")
b=r.values("P65/totals",panel="training")
g,i,C=a["G_plain"],a["I_plain"],a["active"]
assert (S,I,g,i,C)==(375526,245713,101221,116078,8427)
R=b['slices']
def minsite(site,k):
    arms=r.rows("H81/loops",case="h81",scope=site)+r.rows("P67/self",arm="h81",scope=site)
    return min(float(z[k]) for z in arms)
F=minsite("F_rank","Ir")*u
B=minsite("S_install","Ir")*u
test=minsite("F_rank","branches")
assert (F,B,test)==(S*12*u,S*26*u,1727054)
def address(mode):
    return sum(frac*r.mean("P66/summary","U",mode=mode,warm=warm) for warm,frac in [(0,.4),(1,.6)])
def predicted(site):
    m=r.values("P58/branches",site=site)
    return .7*m["scalar"]+.3*m["history"]

# Setup on every successful block; no credit for error-only or dropped work.
fixed={"guard and closure":L*158,"unchanged stage risk":S*.18}
seams={"byte loop and two prefix reads":Z*6*u,"nonempty byte":C*18*u,
       "sparse byte decisions":miss*(.45*C+b["discard"])}
def add(key,title,mode,note,*,base=0,scatter=0,removed=0,ticket=0,read=0,insert=12,
        relabel=4.25,gextra=0,pressure=1.5,delta=0,benefit=None,extra=None,
        masks=0,keep=False,advance="slice",uncertain=0):
    name=mode[0]
    assert name in "LF"
    credit={"S install":B}
    debit={**fixed,"I splice over one append":i*u*insert,
           "new scatter":S*u*scatter,"temporary and spill allowance":S*u*pressure,
           "dependent stores and loads":S*delta}
    if name=="F":
        credit["G successor"]=g*3*u
        debit.update({"A link and B numbering":relabel*S*u,
            "wider G descriptor":(gextra*S+1.3*G)*u})
    else:
        debit.update({"per-byte B predecessor":relabel*S*u,
             "B lists and stitch":Z*2*u+C*(22*u+miss*.4)})
    if removed:credit["old scatter fields"]=removed*S*u
    if keep:
        assert not ticket and mode.endswith("replay")
        debit["advance image, mass, guards and loop"]=base*S*u
    else:
        assert ticket and not base
        credit.update({"rank sweep":F,"I decision":test})
        debit.update(seams)
        debit["offer including zeros"]=ticket*S*u
        debit["I advance, width and end test"]=read*I*u
        if advance=="jump":
            debit["holes"]=(b['markers']*6+b['jumps']*4)*u+miss*(b['pred']*.7+b['history']*.3)
        elif advance=="slice":
            debit["slices"]=(R*9+C*2)*u+miss*(R*.94)
        elif advance=="next":
            debit["patch next"]=R*5*u+I*.32
        elif advance=="mask":
            n=predicted(f"I{masks}refill")+predicted(f"I{masks}skip")
            words=int(r.mean("P58/summary","I_words"+str(masks)))
            debit["refill and skip"]=n*miss+words*10*u
        else:raise ValueError(advance)
    change=address(mode)
    (credit if change<0 else debit)["nominal lines"]=abs(change)
    if extra: debit.update(extra)
    if benefit: credit.update(benefit)
    r.price(key,title,credit,debit,note,extra=uncertain)

def replay():
    add("U91","Name S by F, delay only A, keep rank plus three fields",
        "Freplay","F still reconstructs Y and mass for every raw S",
        keep=True,base=8.5,gextra=.9,insert=11.5,delta=.12)
    add("U92","Write the previous A cell as a complete quad when the next L ordinal arrives",
        "Freplay","Width and byte must survive the next offer and crossing",
        keep=True,base=8.5,gextra=.7,relabel=4,pressure=3.1,delta=.15)
    add("U93","Name S by F and pack original width with its L position in the two-word image",
        "Freplay","Extra masks at every image advance and indirect sparse lookups",
        keep=True,base=9.5,removed=2,scatter=2.5,gextra=1,delta=.17,
        extra={"sparse lookup":13272*(6*u+.45)})
    add("U94","Write absolute Y on L and use the difference of adjacent rank fields for I",
        "Freplay","Retain the original Y test at the first byte and a raw mass check",
        keep=True,base=5.5,scatter=3,gextra=.9,insert=11.5,delta=.28)
    add("U95","Close every B chain from byte-local predecessors and replay the unchanged image",
        "Lreplay","No reordering of S, both ends of every byte still need repair",
        keep=True,base=8.5,relabel=8.5,insert=15,delta=.27)
    add("U96","Use F ordinals and store the two A neighbours separately in the old G slice",
        "Freplay","Pack only at insertion, the three-word ticket still has an endpoint",
        keep=True,base=8.5,relabel=4.75,gextra=1.9,pressure=1.9,delta=.11)
    add("U97","Carry absolute Y and packed L index in three words and splice I with the ordinal",
        "Freplay","Borrow X from raw on sparse lookups and update the byte sum for each S",
        keep=True,base=5.25,scatter=3.75,removed=1,insert=12,pressure=1.85,delta=.3,
        extra={"source lookups":13272*1.3})
    add("U98","Build both original B neighbours immediately using the last id in each byte",
        "Lreplay","Two stores to most B link words and a first-slot check",
        keep=True,base=8.5,relabel=9.5,insert=16,delta=.27)
    add("U99","F ordinals plus the previous A name in the high half of the delayed link",
        "Freplay","Keep two A names in a single temporary, shift again on use",
        keep=True,base=8.5,relabel=5,gextra=.25,insert=12,pressure=1.85,delta=.12)

def skip():
    # Relative to H81, provisional A and F scatter fields not listed are unchanged.
    # The offer adds a per-byte counter and the previous thin prefix. The first
    # entry spans a seam. The width guard includes empty-first and unchanged bytes.
    add("V91","F names, positive I pairs in per-byte slices and the F01 projection view",
        "Fpair","First offered strip mandatory, discard zero first at the seam",
        scatter=2,removed=2,ticket=14,read=8.5,gextra=.9,pressure=2.75,delta=.39)
    add("V92","F names, mark the first empty I slot as a forward jump",
        "Fjump","Merge chains of empty slices once at descending byte closure",
        scatter=2,removed=2,ticket=14,read=9.5,gextra=.9,pressure=2.25,delta=.39,
        advance="jump",extra={"jump table patch":C*4*u})
    add("V93","F names with an explicit next address per I ticket",
        "Fdirect","Each real next load waits for its predecessor",
        scatter=2,removed=2,ticket=15.5,read=7.5,gextra=.9,pressure=2.0,delta=.4,advance="next")
    add("V94","F names with I ordinals beside a full F03 image",
        "Fordinal","Rebuild the left end from two image ranks and the absolute Y",
        scatter=2.5,ticket=11.5,read=14,gextra=.9,pressure=2.7,delta=.53)
    add("V95","F names and split the first I out of each byte range",
        "Fpair","Store positive increments only, separately debit first nonempty rank at seams",
        scatter=2,removed=2,ticket=12.5,read=9,gextra=.9,pressure=3,delta=.43,
        extra={"special first state":C*(16*u+miss*.45)})
    add("V96","F names and use the image cursor as the byte head when opening a gap slice",
        "Fpair","Defer overwriting any one of the 256 cursors until the end of that slice",
        scatter=2,removed=2,ticket=14,read=8.5,gextra=1.25,pressure=3.5,delta=.34)
    add("V97","F names and pack the positive cursor with the strip count",
        "Fpair","Save an indexed register at the cost of extraction and checked increment",
        scatter=2,removed=2,ticket=16,read=8.5,gextra=.9,pressure=2,delta=.35)
    add("V98","F names, transfer a packed width and delay the previous complete S",
        "Fpair","The new L loop needs both raw triples live through re-entry",
        scatter=2,removed=2,ticket=14,read=8.5,relabel=3.6,gextra=1.25,pressure=4.2,delta=.37)
    add("V99","F names and run an I cursor to a sentinel after each byte",
        "Fjump","A full byte has no sentinel, guard with a separate normal end check",
        scatter=2,removed=2,ticket=14,read=11,gextra=.9,pressure=2.4,delta=.39,advance="jump")

def original():
    # L names preserve the two-word paired G and allow id-only I splicing.
    # Avoid a pre-loop lookup of all ordered ids by using the previous B
    # occurrence in the byte and stitching its tail at the end.
    add("M91","L names, B tails per byte and pairs with the next strip id",
        "Lpair","Read the predecessor from the next S even though the previous low half may have changed",
        scatter=2,removed=2,ticket=14,read=8.5,relabel=8,insert=15,pressure=3,delta=.65)
    add("M92","L names and full B neighbour tickets from a pending id per byte",
        "Lboth","End and first byte tickets need their final neighbours at seam closure",
        scatter=2,removed=2,ticket=15.5,read=8,relabel=8,insert=10,pressure=3.2,delta=.57,
        extra={"first link per byte":C*5*u})
    add("M93","L names and B predecessor patches as two masked stores per S",
        "Lpair","Store the unresolved successor temporarily and finish it in byte order",
        scatter=2,removed=2,ticket=14.5,read=8.5,relabel=9.5,insert=15,pressure=3,delta=.65)
    add("M94","L names, append the last id to the positive I record at the seam",
        "Ljump","First unused ticket points over the byte suffix",
        scatter=2,removed=2,ticket=14,read=9.5,relabel=8,insert=15,pressure=2.6,delta=.63,advance="jump")
    add("M95","L names, keep the complete image and use gap ordinal alone",
        "Lordinal","Read both neighbouring ids and rank difference on each take",
        scatter=2.5,ticket=11.5,read=16,relabel=8,insert=12.5,pressure=3.2,delta=.86)
    add("M96","L names with the I width stored beside its F ordinal",
        "Lordinal","Read Y and both ids from F03 on a remaining I",
        scatter=2.5,ticket=14,read=12,relabel=8,insert=13.5,pressure=3.4,delta=.66)
    add("M97","Keep the L name and a single packed pending B link per byte",
        "Lpair","One indexed cursor fewer, unpack both names once per S",
        scatter=2,removed=2,ticket=14,read=8.5,relabel=7.75,insert=15,pressure=2.8,delta=.61)
    add("M98","Keep L names, emit B through per-byte triples of full words",
        "Lboth","Full B link available from the previous and current id",
        scatter=2,removed=2,ticket=15,read=8.5,relabel=8.75,insert=10.5,pressure=3,delta=.61)
    add("M99","Keep L names and defer the first I until merging the byte queue",
        "Lpair","No marker slot but a conditional and recovery at every active byte",
        scatter=2,removed=2,ticket=12.5,read=9,relabel=8,insert=15,pressure=3.4,delta=.65,
        extra={"late first":C*(16*u+miss*.45)})

def flags():
    for width,j in ((16,1),(32,2),(64,3)):
        add("W9"+str(j),f"F names and stable rank-change bits in {width}-entry groups",
            "Fordinal","Compute the rank delta in each byte and patch the very first bit",
            scatter=2.5,ticket=10,read=17,gextra=.9,pressure=3,delta=.52,
            advance="mask",masks=width,extra={"mask build and shifts":S*2*u})
    add("W94","F names, per-byte mask words into the free F01 image suffix",
        "Fpair","A separate rank difference and load per nonempty occurrence, small-tail masks",
        scatter=2,removed=2,ticket=12,read=15,gextra=.9,pressure=3.1,delta=.5,
        advance="mask",masks=64,extra={"byte masks":C*9*u})
    add("W95","F names, set one byte flag per positive I and select by groups of eight",
        "Fpair","Scalar broadcast and bit extraction, budget a test per nonempty word",
        scatter=2,removed=2,ticket=11,read=17,gextra=1.0,pressure=3.2,delta=.48,
        advance="mask",masks=16,extra={"second half groups":S/16*(8*u+miss)})
    add("W96","Compact nonzero I in reverse byte slices above a two-word image",
        "Fpair","The unused prefix moves, F still needs forward order for C",
        scatter=2,removed=2,ticket=14.5,read=10,gextra=1,pressure=3,delta=.41,
        extra={"repair reverse slices":I*5*u})
    add("W97","Use the high half of an I ticket as a delta into the image",
        "Fpair","Gap widths remain separate and deltas need a full prefix accumulation",
        scatter=2,removed=2,ticket=15,read=9.25,gextra=1,pressure=2.95,delta=.47)
    add("W98","Store provisional Y at every F slot and find the next nonempty gap by linear test",
        "Freplay","Retains every rank test and original branch, avoids mass at replay",
        keep=True,base=6,scatter=3.5,relabel=4.5,insert=11.5,gextra=.9,pressure=2.1,delta=.39)
    add("W99","Use a single packed width for every S and load repeated ranks at F",
        "Freplay","Narrow degree only, still pay for zero markers and F decisions",
        keep=True,base=6.75,scatter=3,removed=1,insert=12,gextra=1.25,pressure=2.4,delta=.42)

def main(out):
    replay()
    skip()
    original()
    flags()
    assert len(p.items)==36
    p.render(out)
    f=out/"ledger.json"
    d=json.loads(f.read_text())
    d["round9"]=dict(prior=prior,reference=p.base,unit=r.unit,
        F_issue=F,B_issue=B,misses=test,sentinel=fixed,closures=seams,active=C,I=i,G=g)
    f.write_text(json.dumps(d,indent=2)+"\n")
    f=out/"prices.md"
    f.write_text(f.read_text().replace("# Prices on the direct route",
                 "# Round 9 · B from stable positions").replace("125.757 ms",f"{p.base:.3f} ms (projected H81)"))
if __name__=="__main__":
    main(Path(sys.argv[1]))
