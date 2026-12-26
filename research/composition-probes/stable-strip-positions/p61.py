"""P61. Distinguish the predecessor needed now from its successor available by ordinal."""
from collections import Counter
from pathlib import Path
import sys
import p5,p13,p18,p53,p55,p59
from inventory import blocks
from profile import save,sha

def one(raw,n,m):
    ns=len(raw)
    assert ns>0
    g,i=[p18.gaps(raw,t,n,m) for t in range(2)]
    ops,total=p55.order(raw,g,i,"X72")
    ref,counts,_=p53.four(raw,n,m,g,i,"aligned")
    assert total==len(ref)<65536
    # Separate heads. Initial positive A is S in original ordinal order.
    p=[0]*(total+1)
    p[0]=ns|(1<<16)
    for j in range(1,ns+1):
        p[j]=(j-1)|((j+1 if j<ns else 0)<<16)
    lo=65535
    lists=[[None]*(total+1) for _ in range(2)]
    last=[0,0]
    positive=[]
    pressure=Counter(cases=1,slots=total)
    extra=Counter()
    live=ns
    def push(side,key):
        seq=lists[side]
        a="AB"[side]
        t=last[side]
        if t:
            assert 0<=seq[t]<=lo and t<key
            gap=key-t
            pressure[a+"_arcs"]+=1
            pressure[a+"_adjacent"]+=int(gap==1)
            pressure[a+"_far"]+=int(gap>8)
            pressure[a+"_span"]=max(gap,pressure[a+"_span"])
            seq[t]|=key<<16
            extra[side,gap]+=1
        else:
            seq[0]=key<<16
        assert seq[key] is None
        seq[key]=t
        last[side]=key
        pressure[a+"_low"]+=1
    for op,id,q,pred,succ in ops:
        if op==0: continue
        if op==4:
            assert last[0]==last[1]==id==live
            pressure["extensions"]+=1
            continue
        if op==6: continue
        if op==5:
            positive.append(id)
            continue
        if op==3:
            assert last[0]!=last[1] or last[0]==0
        live+=1
        assert live==id
        if op==1:
            assert pred==g[q-1].seq
            nxt=pred+1 if pred<ns else 0
            assert nxt==succ==p[pred]>>16
            old=p[pred]&lo
            assert (p[nxt]&lo)==pred
            expected=ns if not pred else pred-1
            pressure["G"]+=1
            pressure["changed_left"]+=int(old!=expected)
            pressure["head"]+=int(pred==0)
            pressure["tail"]+=int(pred==ns)
            p[id]=pred|(nxt<<16)
            p[pred]=old|(id<<16)
            p[nxt]=(p[nxt]&~lo)|id
        else:
            push(0,id)
        if op==2:
            positive.append(id)
        else:
            push(1,id)
        if op==3:
            assert last[0]==last[1]==live
            pressure["C"]+=1
        else:
            assert last[0]!=last[1] and max(last)==live
    def traverse(seq,tail):
        prev=0
        path=[]
        name=seq[0]>>16
        while name:
            assert (seq[name]&lo)==prev and len(path)<total
            path.append(name)
            prev,name=name,seq[name]>>16
        assert tail==prev
        return path
    assert live==total and pressure["G"]==counts["G"] and pressure["extensions"]==counts["joined"]
    order=[(traverse(lists[0],last[0]),traverse(p,p[0]&lo)),(traverse(lists[1],last[1]),positive)]
    for axis,(neg,pos) in enumerate(order):
        assert len(neg)==pressure["AB"[axis]+"_low"]
        assert len(pos)+len(neg)==len(set(pos+neg))==total
        cursor=-m
        for items in (neg,pos):
            assert cursor==(-m if items is neg else 0)
            for id in items:
                end=ref[id-1]
                cursor+=end[2]
                assert end[axis]==cursor
        assert cursor==n-counts["removed_mass"]
    return pressure,extra,sha(repr(order).encode())

def small():
    for s in range(1,4):
        for m in range(1,6):
            for g in p59.compositions(s+1,m):
                for i in p59.compositions(s+1,m):
                    for w in ((16,)*s,tuple(range(16,16+s)),tuple(reversed(range(16,16+s)))):
                        for labels in ((0,)*s,tuple(range(s-1,-1,-1)),tuple([255,0]*s)[:s]):
                            yield p59.source(g,i,w,labels)
    for q in (0,1,5,11):
        short=[1,1,1,128]
        long=[128,1,1,1]
        for g,i in ((short,long),(long,short)):
            yield p59.source(g,i,[16,17+q,16],[0,1,0])

def main(w,out):
    stats=[]
    records=[]
    spans=Counter()
    def original():
        for r,thin,_,v,sw in blocks(w/"stock.trace",217):
            raw,_=p5.endpoints(r,thin,v,sw)
            yield r["block"],(raw,r["n"],r["m"])
    for name,series in (("training",original()),("generated",enumerate(small()))):
        total=Counter()
        mx=[0,0]
        for key,data in series:
            c,counts,digest=one(*data)
            total.update(c)
            for t in range(2): mx[t]=max(mx[t],c["AB"[t]+"_span"])
            if name=="training":
                records.append((key,c,digest))
                spans.update(counts)
        total["A_span"],total["B_span"]=mx
        stats.append((name,total))
        print(name,dict(total))
    assert stats[0][1]["slots"]==672328 and stats[1][1]["cases"]==52010
    assert sum(spans.values())==stats[0][1]["A_arcs"]+stats[0][1]["B_arcs"]
    fields=sorted(set().union(*(set(v) for _,v in stats)))
    out.mkdir(parents=True)
    save(out/"summary.tsv",["panel",*fields],[[t,*[s[k] for k in fields]] for t,s in stats])
    save(out/"spans.tsv",["side","span","arcs"],[[a,d,v] for (a,d),v in sorted(spans.items())])
    save(out/"orders.tsv",["block",*fields,"links_sha256"],[[i,*[s[k] for k in fields],d] for i,s,d in records])
if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
