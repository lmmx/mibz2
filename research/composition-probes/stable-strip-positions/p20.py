"""P20. Analytic gap queries on recorded strips, not a decoder or performance run."""
from collections import Counter, defaultdict
from pathlib import Path
import sys

from inventory import blocks
from p5 import endpoints
from p18 import gaps, intersect
from profile import save


class Counts(Counter):
    def __init__(self,match):
        super().__init__()
        self.exact=match
        self.seen=set()
        self.last={}
        self.state=defaultdict(lambda:1)

    def predicate(self,label,yes):
        self[label+"_count"]+=1
        self[label+"_yes"]+=int(yes)
        self[label+"_miss"]+=int((self.state[label]>=2)!=yes)
        if label in self.last:
            self[label+"_change"]+=int(self.last[label]!=yes)
        self.last[label]=yes
        self.state[label]=min(3,max(0,self.state[label]+(1 if yes else -1)))

    def finish(self,key,found,label="decision"):
        self["queries"]+=1
        self.predicate(label,found)
        if found:
            assert key in self.exact and key not in self.seen
            self.seen.add(key)
            self["found"]+=1
            self["saved_rows"]+=key[1]-key[0]
            self["wide_hit"]+=key[1]-key[0]>126

    def probe(self,tag,query):
        self["probes"]+=1
        if tag is None:
            self["blank"]+=1
            return False
        if tag[1]!=query[1]:
            self["different_end"]+=1
            return False
        if tag[0]!=query[0]:
            self["different_width"]+=1
            return False
        return True


def chain(raw,n,side):
    order=sorted(raw,key=lambda r:r[side])
    return [(0 if not i else order[i-1][side]+order[i-1][2],
             n if i==len(raw) else order[i][side])
            for i in range(len(order)+1)]


def cursors(left,right,step,c):
    j=0
    for start,end in right:
        key=(start,end)
        if step=="catch":
            while j+1<len(left) and left[j][1]<end:
                c.predicate("catch",True)
                j+=1
                c["advances"]+=1
                c["probes"]+=1
            c.predicate("catch",False)
        candidate=left[j]
        hit=c.probe(candidate,key)
        if start<end:
            c.finish(key,hit)
        else:
            c["empty"]+=1
        if step!="catch":
            diff=end-candidate[1]
            if diff<0:
                advance=0
            elif diff==0:
                advance=1
            else:
                advance=2 if step=="unit" else min(8,2+(diff>>8))
            c["advances"]+=advance
            c["held_cursor"]+=advance==0
            j=min(len(left)-1,j+advance)
    if step=="catch":
        assert c.exact==c.seen


def table(left,right,address,depth,c):
    cells=defaultdict(list)
    for pos in left:
        slot=cells[address(pos[1])]
        c["writes"]+=1
        if len(slot)==depth:
            c["overwrites"]+=1
            slot.pop(0)
        slot.append(pos)
    for key in right:
        slot=cells[address(key[1])]
        found=False
        if depth==1:
            found=c.probe(slot[-1] if slot else None,key)
        else:
            # Pay two reads, even for an early hit or an empty bucket.
            for ix in range(depth):
                found |= c.probe(slot[ix] if ix<len(slot) else None,key)
        c.finish(key,found)


def paired(raw,G,I,which,c):
    tables={}
    ga={g.emit:(g.start,g.end) for g in G}
    ia={i.emit:(i.start,i.end) for i in I if i.interior}
    assert len(ia)==sum(i.interior for i in I)
    def addr(side,key):
        cell=key[1] if which=="oracle" else (key[1]>>4)&2047
        return (side if which!="shared" else 0,cell)
    def arrive(s,key,can_store):
        record=tables.get(addr(1-s,key))
        test=record[1] if record and record[0]!=s else None
        if record and record[0]==s:
            c["same_side"]+=1
        hit=c.probe(test,key)
        c.finish(key,hit,["on_g","on_i"][s])
        if not hit and can_store:
            name=addr(s,key)
            c["writes"]+=1
            c["overwrites"]+=name in tables
            tables[name]=(s,key)
    for z in range(len(raw)+1):
        if z in ga:
            arrive(0,ga[z],True)
        if z in ia:
            x,_,w,_=raw[z]
            arrive(1,ia[z],ia[z][1]>x+w)
    if which=="oracle":
        assert c.exact==c.seen


def main(trace,out):
    out.mkdir(parents=True,exist_ok=False)
    data=[]
    totals=defaultdict(Counter)
    for r,thin,thick,rows,strips in blocks(trace,217):
        raw,_=endpoints(r,thin,rows,strips)
        n,m=r["n"],r["m"]
        G,I=[gaps(raw,k,n,m) for k in range(2)]
        hits=intersect(G,I)
        exact={(l,h) for l,h,a,b,whole in hits if whole}
        interior={(l,h) for l,h,a,b,whole in hits if whole and I[b].interior}
        gp=[(g.start,g.end) for g in G]
        ip=[(i.start,i.end) for i in I]
        sp,sq=[chain(raw,n,s) for s in range(2)]
        assert gp==[(x,y) for x,y in sp if y>x] and ip==[(x,y) for x,y in sq if y>x]
        def emit(rule,c):
            c["possible"]=len(c.exact)
            c["positive_g"]=len(gp)
            c["positive_i"]=len(ip)
            c["original_s"]=len(raw)
            c["blocks"]=1
            c["width_below_16"]=sum(w<16 for x,y,w,a in raw)
            assert c["probes"]>=c["queries"]
            assert c["queries"]>=len(c.seen)
            c["decisions_missed"]=sum(c[k+"_miss"] for k in ("decision","on_g","on_i"))
            data.append((r["block"],rule,c))
            totals[rule].update(c)
        for how in ("unit","scaled","catch"):
            c=Counts(exact)
            cursors(gp,ip,how,c)
            emit("gap-"+how,c)
            if how!="catch":
                c=Counts(exact)
                cursors(sp,sq,how,c)
                emit("strip-"+how,c)
        for name,fn,depth in [("end-lo",lambda p:(p>>4)&2047,1),
                              ("end-512",lambda p:p>>9,1),
                              ("end-two",lambda p:p>>9,2),
                              ("end-full",lambda p:p>>4,1)]:
            c=Counts(exact)
            table(gp,ip,fn,depth,c)
            emit(name,c)
        for version in ("oracle","shared","separate"):
            c=Counts(interior)
            paired(raw,G,I,version,c)
            emit("online-"+version,c)
    assert totals["end-lo"]["found"]==67414
    assert totals["online-oracle"]["found"]==103342
    assert totals["online-oracle"]["on_i_yes"]==50315
    assert totals["online-oracle"]["on_g_yes"]==53027
    fields=sorted(set().union(*(set(z) for z in totals.values())))
    save(out/"blocks.tsv",["block","rule",*fields],
         [[b,k,*[c[t] for t in fields]] for b,k,c in data])
    save(out/"summary.tsv",["rule",*fields],[[k,*[c[t] for t in fields]] for k,c in totals.items()])
    for k,c in totals.items():
        n=c["found"]
        print(f"{k:16s} {n:6d} {n/c['possible']:.4f} {c['probes']:7d} "
              f"{c['writes']:6d} {c['decisions_missed']/n:.4f} {c['wide_hit']:5d}")


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
