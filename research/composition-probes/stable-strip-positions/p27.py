"""Paper branch and cost models of the P26 wire orders. No executable changes."""
from collections import Counter
from pathlib import Path
import sys,struct
import p13,p14
from profile import sha,save
from score import EVENTS

class Branch:
    def __init__(self):
        self.n=0
        self.scalar=self.gshare=0
        self.st=1
        self.hist=0
        self.table=[1]*128
    def __call__(self,val):
        self.n+=1
        h=self.hist
        t=self.table[h]
        self.scalar+=(self.st>=2)!=val
        self.gshare+=(t>=2)!=val
        self.st=min(3,self.st+1) if val else max(0,self.st-1)
        self.table[h]=min(3,t+1) if val else max(0,t-1)
        self.hist=(h*2+val)&127


def rows(p):
    data=p.read_bytes()
    assert sha(data)=="3c34b2d858e1b45e9e0ad057fa0ec3d73bc006558d09592a27712239c55e3855"
    i=0
    while i<len(data):
        n,=struct.unpack_from("<I",data,i)
        i+=4
        block=list(struct.iter_unpack("<5I",data[i:i+20*n]))
        i+=20*n
        yield block
    assert i==len(data)


def fast_widths(work,blocks):
    # P26 has no byte/epoch labels. P11 supplies the intersections.
    import p11
    out=[]
    with (work/"p11.trace").open("rb") as f:
        src=p11.Reader(f)
        for r,records in zip(p13.by_block("P3").values(),blocks,strict=True):
            b=p11.Block(src,r)
            k=0
            for spans,ph in zip(b.ranges,b.chunks):
                cuts=[x for x,y in ph[1:]]
                j=0
                for lo,hi in spans:
                    used=j
                    while j<len(cuts) and cuts[j]<hi:
                        j+=1
                    if used==j: out.append(hi-lo)
                    pieces=sorted(set([lo,hi]+cuts[used:j]))
                    for x,y in zip(pieces,pieces[1:]):
                        assert records[k][2]==y-x
                        k+=1
            assert k==len(records)
        assert not f.read(1)
    assert Counter(out)=={int(r["width"]):int(r["fast"]) for r in p13.table("P25/counts") if int(r["fast"])}
    return out


def check_control(widths):
    sites={k:Branch() for k in (170,198,219,221)}
    for n in widths:
        sites[170](n>16)
        if n>16:
            reps=(n-1)//32
            sites[198](not reps)
            if reps:
                for i in range(reps): sites[219](i+1<reps)
                sites[221](bool((n-1)&16))
    result=[]
    for k,v in sites.items():
        obs=[r for r in p13.table("P25/sites") if r["body"]=="wire" and int(r["indexD"])==k]
        assert [r["layout"] for r in obs]==list("DJ")
        assert all(int(r["Ir"])==v.n for r in obs)
        result.append([k,v.n,v.scalar,v.gshare,*[int(r["Bcm"]) for r in obs]])
    print("site calibration",result)
    return result


def model(widths,t,mode):
    # repeat = simple do-while, tail = ceil(n/t)-1 + overlap,
    # clamp = do-while with min(offset,last) on a padded short,
    # pair = first one step, then two at once, special last single.
    entry,loop,residual=Branch(),Branch(),Branch()
    visits=ops=excess=0
    for n in widths:
        reps=(n-1)//t+1
        visits+=reps
        excess+=t*reps-n
        if mode in ("repeat","clamp"):
            for _ in range(reps-1): loop(True)
            loop(False)
        elif mode=="tail":
            entry(reps<=1)
            if reps>1:
                for _ in range(reps-2):loop(True)
                loop(False)
        elif mode=="pair":
            # One final overlapping step is unconditional. Before it,
            # execute floor((reps-1)/2) pairs and one more if odd.
            whole=(reps-1)//2
            entry(whole==0)
            if whole:
                for _ in range(whole-1): loop(True)
                loop(False)
            residual(bool((reps-1)%2))
        else: raise ValueError(mode)
    ops={"repeat":3*loop.n, "tail":3*loop.n+5*entry.n,
         "clamp":5*loop.n+2*len(widths),
         "pair":4*loop.n+5*entry.n+2*residual.n}[mode]
    return [visits,visits*(t//4),excess,ops,entry.n,loop.n,residual.n,
            entry.scalar+loop.scalar+residual.scalar,entry.gshare+loop.gshare+residual.gshare]


def base():
    table=p13.table("P25/budget")
    def fill(part):
        return part.startswith("avx") or part in ["slow-tail","slow-wide-loop"]
    def mean(name,condition=lambda x: True):
        return sum(float(r[name]) for r in table if condition(r["region"]))/2
    q3=p13.table("Q3/parts")
    bottom=sum(p14.units(Counter({k:int(r[k]) for k in EVENTS})) for r in q3 if r["stage"]=="bottom")/2
    append=sum(float(r["U"]) for r in p13.table("P14/budget") if r["part"]=="append")/2
    return [mean("U"),bottom,append,mean("Ir",fill)/4,mean("Bcm",fill),
            mean("U",fill)-mean("Ir",fill)/4-mean("Bcm",fill)*14]


def cold(order,t,mode):
    runs=[r for r in p13.table("P26/cold") if r["order"]==order and
          r["index"]==("sparse" if order=="bottom" else "dense") and
          int(r["pad"])==(t if mode=="repeat" and order=="bottom" else 1)]
    assert len(runs)==3
    def avg(t):
        return sum(int(r["D1"+c])+4*int(r["DL"+c]) for r in runs for c in t)/3
    return [avg("qd"),avg("r")]


def main(work,positions,out):
    blocks=list(rows(positions))
    check=check_control(fast_widths(work,blocks))
    wire,bottom,append,issue,bcm,memory=base()
    result=[]
    for o in ("top","bottom"):
        if o=="bottom":
            for b in blocks:b.sort(key=lambda r:r[3])
        widths=[w for b in blocks for _,_,w,_,_ in b]
        assert len(widths)==415473 and sum(widths)==13042101
        for t in (4,8,16):
            for mode in ("repeat","tail","clamp","pair"):
                row=model(widths,t,mode)
                steps,vectors,extra,ctrl,head,loop,res,local,history=row
                # Two instructions to broadcast a high half (optimistic).
                normal=(4*vectors+ctrl+2*len(widths))/4
                zip16=normal-vectors/4
                data,index=cold(o,t,mode)
                branch=max(local,history)*14
                replace=wire+bottom+append
                room=replace-normal-data-index-branch
                legal=int(o=="bottom")
                result.append([o,mode,t,legal,*row,*[f"{v:.2f}" for v in
                    (normal,zip16,normal-issue,branch,data,index,room,room+vectors/4)]])
    out.mkdir(parents=True,exist_ok=False)
    save(out/"sites.tsv","indexD visits private history measuredD measuredJ".split(),check)
    save(out/"base.tsv","wire bottom append fill_issue fill_Bcm fill_other".split(),
         [[f"{v:.2f}" for v in (wire,bottom,append,issue,bcm,memory)]])
    save(out/"widths.tsv",("order recipe t guard steps vectors excess ctrl entry loop residual "
         "private history issue zip16 extra_issue branch payload descriptor room zip_room").split(),result)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
