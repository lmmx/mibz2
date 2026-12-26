"""P40. Check pending bottom-word lifetime by labelled list and poison."""
from collections import Counter
from itertools import accumulate,product
from pathlib import Path
import sys

import inventory,p30
from profile import save


def reference(g):
    views=[]
    for start,kind in ((g.x,"G"),(g.y,"I")):
        seq=[]
        p=0
        for i in sorted(range(len(g.c)),key=start.__getitem__):
            if start[i]>p:
                seq.append((kind,p,start[i]-p))
            seq.append(("S",i,g.w[i],g.c[i]))
            p=start[i]+g.w[i]
        if g.n>p:
            seq.append((kind,p,g.n-p))
        views.append(seq)
    domain,image=views
    return ([v for v in image if v[0]=="I"]+domain,
            [v for v in domain if v[0]=="G"]+image)


def lifetime(rows,thin,thick,strips):
    g=p30.Map(rows,strips)
    top,bottom=reference(g)
    s=Counter(blocks=1,strips=len(strips),nodes=len(top))
    image=[None]*len(strips)
    write=list(accumulate(thick,initial=0))
    base=list(accumulate(thin,initial=0))
    prev=tail=0
    labs=[None]
    value=[0]
    pending=set()
    ready=set()
    def add(label,stamp=0):
        u=len(labs)
        labs.append(label)
        value.append(stamp)
        return u
    def patch(to):
        nonlocal prev,tail
        assert tail not in pending and tail!=to
        if tail in ready:
            assert value[tail]==-labs[tail][1]-1
            ready.remove(tail)
            s["retired"]+=1
        else:
            assert value[tail]==0
        value[tail]=prev|(to<<16)
        prev,tail=tail,to
    p=0
    for i,(x,t,w,c) in enumerate(strips):
        if p<x:
            patch(add(("G",p,x-p)))
        v=add(("S",i,w,c),-i-1)
        pending.add(v)
        k=write[c]
        write[c]+=1
        assert image[k] is None
        image[k]=(base[c]+t,v)
        p=x+w
    if p<g.n:
        patch(add(("G",p,g.n-p)))
    domain=len(labs)-1
    before=mass=0
    for k,(rank,v) in enumerate(image):
        assert 0<v<=domain and rank>=before
        if rank!=before:
            patch(add(("I",before+mass,rank-before)))
        # Count how often the preceding S has retired before consumption
        # if reading v before linking it to the bottom range.
        if k and not ready:
            s["early"]+=1
        assert v in pending and value[v]<0
        saved=value[v]
        patch(v)
        assert value[v]==saved and not ready
        pending.remove(v)
        ready.add(v)
        ordinal=-value[v]-1
        assert ordinal==labs[v][1]
        y=rank+mass
        assert y==g.y[ordinal] and labs[v][2]==g.w[ordinal]
        mass+=labs[v][2]
        before=rank
        s["late"]+=1
    if before<g.m:
        if image:
            s["early"]+=1
        patch(add(("I",before+mass,g.m-before)))
    elif image:
        s["last_S"]+=1
    assert g.n==g.m+mass
    patch(0)
    assert not pending and not ready and s["retired"]==len(strips)
    value[0]|=prev
    last=len(labs)-1
    assert 0<domain<last<=65535 and last==len(top)==len(bottom)
    order=list(range(domain+1,last+1))+list(range(1,domain+1))
    assert [labs[i] for i in order]==top
    dual=[0]*(last+1)
    for i in range(1,last+1):
        dual[i]=(i-1)|((i+1)<<16)
    dual[0]=domain|((domain+1)<<16)
    dual[domain+1]&=~65535
    dual[last]=(dual[last]&65535)|(1<<16)
    dual[1]|=last
    dual[domain]&=65535
    for links,labels in ((dual,top),(value,bottom)):
        for direction in (0,16):
            idx=0
            for label in (labels if direction else reversed(labels)):
                idx=(links[idx]>>direction)&65535
                assert idx and labs[idx]==label
            assert ((links[idx]>>direction)&65535)==0
    return s


def sample(pattern):
    freq=[0]*256
    thin=[0]*256
    thick=[0]*256
    strips=[]
    x=0
    for c,mode,w in pattern:
        freq[c]+=w
        if mode:
            strips.append((x,thin[c],w,c))
            thick[c]+=1
        else:
            thin[c]+=w
        x+=w
    return lifetime(freq,thin,thick,strips)


def main(work,out):
    total=Counter()
    largest=0
    for r,thin,thick,freq,strips in inventory.blocks(work/"stock.trace",217):
        s=lifetime(freq,thin,thick,strips)
        assert s["nodes"]==r["nodes"]
        largest=max(largest,s["nodes"])
        total.update(s)
    cases=[("training",total,largest)]
    alphabet=list(product((0,255),range(2),(1,)))
    for n in range(1,8):
        tests=Counter()
        largest=0
        for v in product(alphabet,repeat=n):
            if all(k for _,k,_ in v):
                continue
            s=sample(v)
            largest=max(largest,s["nodes"])
            tests.update(s)
        cases.append((f"small{n}",tests,largest))
    for name,pattern in [
        ("all_thin",[(i,0,3000) for i in range(256)]),
        ("wide",[(0,1,800000),(255,0,1),(0,1,99999)]),
        ("split",[(255,1,32768),(255,0,1),(255,1,32769)]),
        ("limits",[(255,0,1),(255,1,40)]*21844+[(255,0,1)]),
    ]:
        s=sample(pattern)
        cases.append((name,s,s["nodes"]))
    out.mkdir(exist_ok=False,parents=True)
    fields=sorted(set().union(*(set(s) for _,s,h in cases)))
    lines=[[k,h,*[s[f] for f in fields]] for k,s,h in cases]
    save(out/"slots.tsv",["source","largest",*fields],lines)
    print(["source","largest",*fields])
    for line in lines:
        print(*line)
    print("early fraction",total["early"]/total["strips"])


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
