"""P51. Locate certified joint terminals using one comparison, on training only."""
from collections import Counter,defaultdict
from pathlib import Path
import sys
import p5,p13,p18,p27,p48,p49
from inventory import blocks
from profile import save

KEYS=("end","end_width","end_start","start","start_width","start_end")
MAX=(1<<48)-1


def key(r,k):
    w=r.end-r.start
    assert 0<w<=r.end<(1<<20)
    if k=="end": return r.end
    if k=="start": return r.start
    if k=="end_width": return (r.end<<20)+w
    if k=="end_start": return (r.end<<20)+r.start
    if k=="start_width": return (r.start<<20)+w
    assert k=="start_end"
    return (r.start<<20)+r.end


def locate(g,i,ns,k,step,init):
    # init 0 uses explicit exclusions on the two ends. init 1 uses
    # q=1 or the poisoned final entry. All positive I in the F scan.
    src=[key(a,k) for a in g]
    ids=[a.seq+q+1 for q,a in enumerate(g)]
    assert len(ids)<=ns+1 and max(ids)<65536
    last=len(g)-1
    if init:
        src[-1]=MAX
    q=min(init,last)
    hits=[]
    stats=Counter(blocks=1)
    prior=-1
    prior_hit=-1
    streak=chain=0
    for j,b in enumerate(i):
        if b.seq==ns:
            stats["trailing"]+=1
            break
        a=g[q]
        data=(src[q]<<16)+ids[q]
        got=data>>16
        target=key(b,k)
        eq=target==got
        if k=="end" or k=="start":
            eq=eq and a.end-a.start==b.end-b.start
        found=eq and (init or (q!=0 and q!=last))
        if found:
            assert 0<q<last and a.start==b.start and a.end==b.end
            assert not hits or q>hits[-1][0]
            assert ids[q]==data&65535 and 1<ids[q]<ns+len(g)
            if prior>=0:
                assert q==prior+1
                stats["joins"]+=1
            else:
                stats["groups"]+=1
                stats["replaced"]+=prior_hit>=0 and q==prior_hit+1
            prior=prior_hit=q
            hits.append((q,j))
            chain+=b.end-b.start
            stats["over"]+=chain>32768
            streak+=1
            stats["width"]=max(stats["width"],chain)
            stats["chain"]=max(stats["chain"],streak)
            stats["mass"]+=b.end-b.start
        else:
            chain=streak=0
            prior=-1
        dq=step if target>got else int(target==got)
        stats["clamps"]+=q+dq>last
        stats["last"]+=q==last
        q=min(last,q+dq)
    stats["hits"]=len(hits)
    stats["end_live"]=prior>=0
    assert stats["groups"]+stats["joins"]==len(hits)
    return hits,stats


def tests(ns,i,hits):
    labels=[0]*ns
    for r in i:
        if r.seq<ns:
            labels[r.seq]=1
    for q,j in hits:
        assert labels[i[j].seq]==1
        labels[i[j].seq]=2
    # 0 no positive gap, 1 ordinary, 2 match.
    branches={k:p27.Branch() for k in ("old","match","regular","rare","first","other","flush","open")}
    prior=False
    for x in labels:
        branches["old"](x!=0)
        if x:
            branches["match"](x==2)
            branches["open" if x==2 else "flush"](prior)
            prior=x==2
        branches["regular"](x==1)
        if x!=1: branches["rare"](x==2)
        branches["first"](x==2)
        if x!=2: branches["other"](x==1)
    c=Counter()
    for k,b in branches.items():
        c[k]=b.scalar
        c[k+"_h"]=b.gshare
        c[k+"_n"]=b.n
    for h in ("","_h"):
        c["ordinary"+h]=c["regular"+h]+c["rare"+h]-c["old"+h]
        c["direct"+h]=c["first"+h]+c["other"+h]-c["old"+h]
    return c


def main(w,out):
    totals=defaultdict(Counter)
    actual=[]
    for l in "DJ":
        for name,(pc,*_) in zip(("G","I"),p48.GAP[l]):
            r,=[r for r in p13.table("F03/branches") if r["layout"]==l and r["pc"]==hex(pc)]
            assert r["Bc"]=="375526"
            actual.append([l,name,r["pc"],r["Bc"],r["Bcm"]])
    priors={int(r["block"]):r for r in p13.table("P49/observations") if r["rule"]=="unit" and r["inner"]=="1"}
    room=[]
    records=[]
    for r,thin,_,v,sw in blocks(w/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,v,sw)
        n,m,ns,b=r["n"],r["m"],len(raw),r["block"]
        g,i=[p18.gaps(raw,t,n,m) for t in range(2)]
        fresh=max(17*ns+12,m)
        spare=fresh-5*ns-4*(ns+len(g)+ns+2)
        room.append([b,ns,len(g),len(i),fresh,spare,spare-2*(ns+1),spare-2*ns,
                     spare-2*len(g),int(spare>=2*(ns+1))])
        ref,_,c=p49.find(g,i,"unit",True)
        assert all(c[k]==int(priors[b][k]) for k in ("hits","joins","miss","flush","groups","raw_rows"))
        by_hits={}
        starts={}
        for k in KEYS:
            for step in (1,2):
                for init in (0,1):
                    arm=(k,step,init)
                    hits,now=locate(g,i,ns,k,step,init)
                    if arm==("end",2,0):
                        assert [(q,j) for q,j in hits if j+1<len(i)]==ref
                    if k.startswith("start_"):
                        assert starts.setdefault((step,init),hits)==hits
                    if not init:
                        prior=set(hits)
                    else:
                        now["lost"]=len(prior-set(hits))
                        now["extra"]=len(set(hits)-prior)
                    tag=tuple(hits)
                    if tag not in by_hits:
                        by_hits[tag]=tests(ns,i,hits)
                    now.update(by_hits[tag])
                    records.append([b,*arm,now])
                    c=totals[arm]
                    mx={f:max(c[f],now[f]) for f in ("chain","width")}
                    c.update(now)
                    for f in mx: c[f]=mx[f]
    assert len(room)==117
    print("room",min(v[-4] for v in room),sum(v[-1] for v in room))
    print("original",actual)
    out.mkdir(parents=True)
    title=["key","step","init"]
    names=sorted({t for v in totals.values() for t in v})
    for arm,c in totals.items():
        assert c["old_n"]==375526 and c["match_n"]==245713
        if arm[1]==2:
            print(*arm,*(c[k] for k in ("hits","joins","lost","extra","replaced","old","match","ordinary","direct","flush")))
    save(out/"blocks.tsv",["block",*title,*names],[[b,k,s,t,*[c[f] for f in names]] for b,k,s,t,c in records])
    save(out/"summary.tsv",[*title,*names],[[*arm,*[v[t] for t in names]] for arm,v in totals.items()])
    save(out/"original.tsv","layout gap pc calls missed".split(),actual)
    save(out/"room.tsv","block ns G I fresh spare slack_plus_one slack_all slack_live fits_plus_one".split(),room)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
