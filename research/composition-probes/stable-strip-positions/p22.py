"""P22. Read the existing Q3 node arcs and check the old edge space reservation."""
from collections import Counter,defaultdict
import csv
from pathlib import Path
import sys

import p4,p6,p14,p17
from profile import save,sha
from score import EVENTS
from p13 import table

SECTIONS={
    # Ranges half-open in the P0 builder, slid to the identical Q3 listing.
    "D":(0x881d3,0x881e9,0x88205,0x8822c,0x88331,0x883b0,0x883b3,0x883c6,0x883e8),
    "J":(0x8b3fa,0x8b410,0x8b42c,0x8b453,0x8b569,0x8b5f0,0x8b5f3,0x8b60a,0x8b62c)
}


def attribute(work,out):
    rows=[]
    for l in "DJ":
        name="q3-sim-"+l
        stock=p4.asm(work/("stock-sim-"+l+".asm"),p6.FN)
        trial=p4.asm(work/(name+".asm"),p6.FN)
        control=list(p17.relative_text(stock))
        now=list(p17.relative_text(trial))
        assert control==now,[(a,b) for a,b in zip(control,now) if a!=b][:5]
        shift=min(trial)-min(stock)
        a,b,c,d,ip,no,lookup,link,loop=SECTIONS[l]
        _,_,read,end,_,_,_,decision,_,_=p6.LIMITS[l]
        samples=defaultdict(Counter)
        for address,arc,v in p6.observe(work/(name+"-wiki-217.cg")):
            pc=address-shift
            if arc:
                label="children"
            elif a<=pc<b or c<=pc<d:
                label="scatter"
            elif read<=pc<decision:
                label="rank"
            elif pc==decision:
                label="decision"
            elif ip<=pc<no:
                label="insert_I"
            elif no<=pc<lookup:
                label="empty_I"
            elif lookup<=pc<link:
                label="get_id"
            elif link<=pc<loop:
                label="bottom"
            elif loop<=pc<end:
                label="replay_loop"
            else:
                label="rest"
            samples[label].update(v)
        target,=[Counter({k:int(row[k]) for k in EVENTS}) for row in table("Q3/arcs")
                 if row["arc"]=="nodes" and row["layout"]==l]
        assert sum(samples.values(),Counter())==target
        assert samples["decision"]["Ir"]==p6.S
        assert samples["scatter"]["Ir"]==12*p6.S
        samples["replay"]=sum((v for k,v in samples.items() if k not in ("scatter","rest","children")),Counter())
        samples["pool"]=samples["replay"]+samples["scatter"]-samples["decision"]
        samples["nodes"]=target
        for name,v in sorted(samples.items()):
            u=p14.units(v)
            rows.append([l,name,sha("".join(now).encode()),
                         *[v[k] for k in EVENTS],f"{u:.3f}",f"{u/p6.S:.6f}",
                         f"{u/p14.units(target):.8f}"])
            print(l,name,v["Ir"],rows[-1][-3:])
    save(out/"machine.tsv",["layout","part","listing_sha256",*EVENTS,"U","U_strip","fraction"],rows)


def provision(out):
    details=[]
    totals=[]
    for nw in (1,10):
        peaks=[0]*nw
        trim=[0]*nw
        nchanged=0
        captures=[{k:int(v) for k,v in r.items()} for r in table("stock")
                  if int(r["block"])<217 and int(r["captured"])]
        assert len(captures)==117
        for index,r in enumerate(captures):
            i=index%nw
            ns,m,nodes=r["strips"],r["m"],r["nodes"]
            header=5*ns
            most=4*(3*ns+3)
            live=4*(nodes+1)
            assert most>=live
            h=1024 if header>=1024 else 0
            need=max(header+most,m)
            reduced=max(h+most,m)
            peaks[i]=max(peaks[i],need)
            trim[i]=max(trim[i],reduced)
            assert peaks[i]>=trim[i]
            old=(header>=1024 or peaks[i]-header-live>=1024)
            new=(h>=1024 or trim[i]-h-live>=1024)
            nchanged+=old!=new
            details.append([nw,index,r["block"],i,ns,m,live,header,h,need,reduced,
                            peaks[i],trim[i],int(old),int(new),int(header>=1024)])
        totals.append([nw,sum(peaks),sum(trim),sum(peaks)-sum(trim),nchanged])
        print("reservation",totals[-1])
    save(out/"reservation.tsv",["workers","initialized","trim","less","changed_table"],totals)
    save(out/"live.tsv","workers capture block worker strips m live header new_header old_need new_need peak new_peak old_long new_long header_long".split(),details)


if __name__=="__main__":
    work,dest=map(Path,sys.argv[1:])
    dest.mkdir(parents=True,exist_ok=False)
    attribute(work,dest)
    provision(dest)
