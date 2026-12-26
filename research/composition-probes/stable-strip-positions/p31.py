"""P31. Enumerate necessary three-strip witnesses on the sparse diagonals alone."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import inventory,p13,p30
from profile import save

CAPS=(16,32,64,128,256,512)
MODES=("whole","pair","middle","triple","full")
EXPOSURE=("blocks","scan_inline","scan_long","scan_long_bytes","scan_total_bytes")


def clipped(geom,s):
    result=[]
    for i,c in enumerate(geom.c):
        a=max(geom.x[i],geom.f[c])
        b=min(geom.stop[i],geom.f[c+1])
        if a>=b:
            continue
        s["left_clip"]+=a>geom.x[i]
        s["right_clip"]+=b<geom.stop[i]
        s["both_clips"]+=a>geom.x[i] and b<geom.stop[i]
        y=a+geom.xy(i)
        assert geom.f[c]<=y<y+b-a<=geom.f[c+1]
        if result:
            l,r,t,_,_=result[-1]
            assert r<=a and t+r-l<=y
        result.append((a,b,y,c,i))
    return result


def joins(records,s):
    # All three cursors are monotone. Only the D list itself is needed.
    i=j=k=0
    n=len(records)
    prior=-1
    while i<n and j<n:
        s["pairs_tested"]+=1
        x0,x1,yi,ci,ii=records[i]
        xj,ej,yj,cj,jj=records[j]
        stop=yj+ej-xj
        l=max(x0,yj)
        h=min(x1,stop)
        if l<h:
            assert ci==cj
            # [l,h) is z. Map forward into the third coordinate.
            a,b=l+yi-x0,h+yi-x0
            assert a>=prior
            prior=b
            yield "pair", (l,h,ci,ii,jj)
            while k<n:
                s["third_tested"]+=1
                xk,ek,yk,ck,kk=records[k]
                if xk>=b:
                    break
                left=max(a,xk)
                right=min(b,ek)
                if left<right:
                    assert ci==ck
                    d=left-(yi-x0)-(yj-xj)
                    yield "triple",(d,right-left,ci,kk,ii,jj)
                if ek>b:
                    break
                s["third_advance"]+=1
                k+=1
        i+=x1<=stop
        j+=stop<=x1
        s["same_stop"]+=x1==stop


def complete(geom,triples,s):
    out=[]
    for d,w,c,k,i,j in triples:
        for t,a,b in geom.intersect(d,d+w,c):
            s["diagonal_last"]+=geom.x[t]<geom.f[c+1] and geom.stop[t]>geom.f[c]
            s["diagonal_last_positions"]+=max(
                0,min(b-geom.xy(t),geom.f[c+1])-max(a-geom.xy(t),geom.f[c]))
            v=a+geom.xy(k)+geom.xy(i)+geom.xy(j)
            out.append((v,a-geom.xy(t),b-a,c,(k,i,j,t)))
    return out


def analyze(geom,b):
    s=Counter(blocks=1,strips=len(geom.x))
    d=clipped(geom,s)
    n=len(d)
    assert n==b["diagonal"]
    s["records"]=n
    buckets=defaultdict(list)
    for r in d:
        buckets[r[3]].append(r)
    s["bytes"]=len(buckets)
    s["singleton"]=sum(len(g)==1 for g in buckets.values())
    impossible=set()
    for c,v in buckets.items():
        a=v[0][0]
        lo=v[0][2]
        x,e,y,_,_=v[-1]
        if lo>=e or y+e-x<=a:
            impossible.add(c)
            s["envelope_out"]+=len(v)
    s["bytes_out"]=len(impossible)
    s["whole"]=int(len(impossible)<len(buckets))
    pairs,triples=[],[]
    for key,item in joins(d,s):
        if key=="pair":
            assert item[2] not in impossible
            pairs.append(item)
        else:
            triples.append(item)
    left={i for a,h,c,i,j in pairs}
    right={j for a,h,c,i,j in pairs}
    s["middle"]=len(left&right)
    s["pair"]=len(pairs)
    s["pair_rows"]=sum(h-a for a,h,*_ in pairs)
    s["triple"]=len(triples)
    s["triple_rows"]=sum(t[1] for t in triples)
    assert (not triples or s["middle"]) and (not pairs or s["whole"])
    witness=complete(geom,triples,s)
    assert sorted(witness)==sorted(geom.chains(Counter()))
    s["full"]=len(witness)
    s["full_rows"]=sum(t[2] for t in witness)
    assert (s["full"],s["full_rows"])==(b["chains4"],b["hits"])
    return s,max([0]+[len(v) for v in buckets.values()])


def main(work,out):
    raw=p13.by_block("P30/counts")
    rows=[]
    counts=Counter()
    cert=defaultdict(Counter)
    for r,thin,thick,freq,strips in inventory.blocks(work/"stock.trace",217):
        ix=r["block"]
        b=raw[ix]
        s,high=analyze(p30.Map(freq,strips),b)
        for mode in MODES:
            if not s[mode]:
                assert s["full"]==0
                counts["no_"+mode]+=1
                for cap in (*CAPS,0):
                    for bound,use in (("block",s["records"]),("byte",high)):
                        if not cap or use<=cap:
                            cert[mode,cap,bound].update({k:b[k] for k in EXPOSURE})
        rows.append((ix,s,high))
        counts.update(s)
    print(dict(counts))
    print("max records",max(t[1]["records"] for t in rows),"per letter",max(t[2] for t in rows))
    out.mkdir(parents=True,exist_ok=False)
    keys=sorted(set().union(*(s for _,s,_ in rows)))
    save(out/"joins.tsv",["block","per_byte_max"]+keys,
         [[i,h]+[s[k] for k in keys] for i,s,h in rows]+[["total",max(t[2] for t in rows)]+[counts[k] for k in keys]])
    lines=[]
    for mode in MODES:
        for scope in ("byte","block"):
            for cap in (*CAPS,0):
                s=cert[mode,cap,scope]
                lines.append([mode,scope,cap]+[s[k] for k in EXPOSURE])
                if scope=="block" and not cap:
                    print(*lines[-1])
    save(out/"negative.tsv",["mode","scope","max_records",*EXPOSURE],lines)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
