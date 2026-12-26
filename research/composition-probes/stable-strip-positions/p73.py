"""P73. Keep upper slots in position. Check the tape before pricing an implementation."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import p5,p13,p18,p27,p53,p72
from inventory import blocks
from profile import save,sha

MODES=("double","signed")


def simulate(edges,m,left,reference,mode,inspect,branch):
    # A occurs once per edge, one B slot only per positive occurrence.
    # The sign of loc distinguishes a B slot from -1-destination.
    single=mode=="signed"
    count=len(edges)
    idx=range(1,count+1)
    neg=[False]+[x<=0 for x,y,w,s in edges]
    width=[0]+[w for x,y,w,s in edges]
    word=[b""]+[s for x,y,w,s in edges]
    loc=[0]+[-1-(m+y-w) if y<=0 else 0 for x,y,w,s in edges]
    order=sorted(idx,key=lambda j:edges[j-1][0])
    top=order[0]
    assert neg[top]
    prev=[0]*(count+1)
    nxt=[0]*(count+1)
    # In signed mode prev and nxt occupy the very same field. Poison
    # the unread half to catch any use after a sign change.
    for j,k in zip([0]+order,order+[0]):
        if j and (not single or neg[j]):
            nxt[j]=0 if single and not neg[k] else k
        if k and (not single or not neg[k]):
            prev[k]=0 if single and neg[j] else j
    tail=order[-1]
    assert not neg[tail]
    owner=[0]+sorted((j for j in idx if not loc[j]),key=lambda j:edges[j-1][1])
    back=[0]+list(range(len(owner)-1))
    for q,j in enumerate(owner[1:],1):
        loc[j]=q
    v=len(owner)-1
    c=Counter(blocks=1,nodes=count,positive_B=v,negative_B=count-v,spare=1)
    # The known destination of a negative B occurrence is monotone at
    # creation only. At a later split it is an ordinary absolute number.
    paths=Counter()
    born=[q<0 for q in loc]
    born_a=set(j for j in idx if neg[j])
    def validate():
        neg_top=set()
        pos_top=set()
        pos_b=set()
        j=top
        pp=0
        while j and neg[j]:
            assert j not in neg_top
            neg_top.add(j)
            if not single: assert prev[j]==pp
            pp,j=j,nxt[j]
        if single: assert not j
        a=tail
        higher=0
        while a and not neg[a]:
            assert a not in pos_top
            pos_top.add(a)
            if not single: assert nxt[a]==higher
            higher,a=a,prev[a]
        if single: assert a==0
        else: assert a==pp and j==higher
        live=neg_top|pos_top
        u=v
        while u:
            t=owner[u]
            assert t in live and t not in pos_b and loc[t]==u
            pos_b.add(t)
            u=back[u]
        assert sum(width[j] for j in pos_top)==sum(width[j] for j in pos_b)==left
        assert sum(width[j] for j in neg_top)==m and born_a<=neg_top
        d=0
        for j in sorted(live-pos_b,key=lambda j:-loc[j]):
            assert -1-loc[j]==d
            d+=width[j]
        assert d==m
    if inspect: validate()
    live_steps,puts,expect,_=reference
    step=writes=0
    while left:
        x=tail
        y=owner[v]
        a,b=width[x],width[y]
        wx,wy=word[x],word[y]
        q=loc[x]
        assert x and y and a>0 and b>0 and not neg[x] and loc[y]==v and v
        _,_,ra,rb,rwx,rwy,special=live_steps[step]
        assert (ra,rb,rwx,rwy)==(a,b,wx,wy)
        assert (special=="cycle")==(x==y)==(q==v)
        w=min(a,b)
        assert w<=left
        step+=1
        left-=w
        p,h=prev[x],back[v]
        if x==y:
            assert a==b
            c["cycle"]+=1
            tail,v=p,h
            if not single: nxt[p]=0
            if inspect: validate()
            continue
        wordxy=wx+wy
        if wx and wy:
            assert puts[writes]==(left+w,w,wx,wy)
            writes+=1
        name="lt" if a<b else "gt" if a>b else "eq"
        first=neg[y]
        second=q<0
        adjacent=p==y if a<=b else h==q
        if left:
            assert special==adjacent
        tag=("both" if wx and wy else "X" if wx else "Y" if wy else "none")
        paths[name,first,second,adjacent,tag,len(wx)>32,len(wy)>32]+=1
        c[name]+=1
        c[name+"_A"]+=int(first)
        c[name+"_B"]+=int(second)
        c[name+"_adj"]+=int(adjacent)
        c[name+"_both"]+=int(first and second)
        c[name+"_initial_A"]+=int(first and y in born_a)
        c[name+"_initial_B"]+=int(second and born[x])
        branch[name+"_A"](first)
        branch[name+"_B"](second)
        branch[name+"_adj"](adjacent)
        if a>b:
            v=h
            width[x]=a-b
            word[y]=wordxy
            if q<0:
                loc[y]=q-(a-b)
                born[y]=False
                assert 0<=-1-loc[y]<m
            else:
                # q keeps its place, and the popped slot for y is
                # now the predecessor of q. Neither successor is read.
                u=loc[y]
                back[u]=back[q]
                back[q]=u
                owner[q],owner[u]=y,x
                loc[x],loc[y]=u,q
        elif a==b:
            tail,v=p,h
            if not single: nxt[p]=0
            word[y]=wordxy
            loc[y]=q
            born[y]=born[x]
            # A reserved zero entry makes a conditional destination
            # transfer possible without a condition on the store.
            owner[max(q,0)]=y
        elif single and not first:
            tail=p
            prev[x],prev[y]=prev[y],x
            width[x],width[y]=b-a,a
            word[x],word[y]=wy,wordxy
            loc[x],loc[y]=v,q
            born[x],born[y]=False,born[x]
            owner[v]=x
            owner[max(q,0)]=y
        else:
            width[y]=b-a
            word[x]=wordxy
            neg[x]=first
            if single:
                tail=p
                assert first
                nxt[x],nxt[y]=nxt[y],x
                prev[x]=0
            else:
                nxt[p]=0
                n=nxt[y]
                prev[x],nxt[x]=y,n
                nxt[y],prev[n]=x,x
                tail=p if n else x
        if inspect: validate()
    validate()
    assert step==len(live_steps) and writes==len(puts) and not v
    pieces=[]
    d=0
    j=top
    while j:
        assert neg[j] and loc[j]<0
        pieces.append((d,-1-loc[j],width[j],word[j]))
        d+=width[j]
        j=nxt[j]
    assert d==m and pieces==expect
    c.update(steps=step,puts=writes,terminals=len(pieces))
    return c,paths


def main(work,out):
    refs={int(r["block"]):r for r in p13.table("P71/blocks")}
    sums=defaultdict(Counter)
    br=defaultdict(lambda:defaultdict(p27.Branch))
    paths=defaultdict(Counter)
    rows=[]
    def check(name,block,item):
        raw,n,m=item
        g,i=[p18.gaps(raw,t,n,m) for t in (0,1)]
        edges,birth,_=p53.four(raw,n,m,g,i,"aligned")
        left=n-birth["removed_mass"]
        reference=p72.machine(edges,m,left,1,None,None)
        inspect=name in ("small","multiple")
        if name=="training":
            assert sha(repr(reference[2]).encode())==refs[block]["pieces_sha256"]
        for mode in MODES:
            c,h=simulate(edges,m,left,reference,mode,inspect,br[name,mode])
            assert c["positive_B"]==birth["posB"]
            assert c["negative_B"]==birth["negB"]
            if name=="training": rows.append((mode,block,c))
            sums[name,mode].update(c)
            paths[name,mode].update(h)
    for r,thin,_,v,sw in blocks(work/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,v,sw)
        check("training",r["block"],(raw,r["n"],r["m"]))
    for item in p72.small():
        check(*item)
    for name in ("small","training","multiple","limit"):
        a,b=[sums[name,mode] for mode in MODES]
        assert all(a[k]==b[k] for k in a if not k.endswith("_adj"))
    fields=sorted(set.union(*(set(c) for c in sums.values())))
    out.mkdir(parents=True)
    save(out/"blocks.tsv",["mode","block",*fields],[[a,b,*[c[k] for k in fields]] for a,b,c in rows])
    save(out/"summary.tsv",["sample","mode",*fields],[[*key,*[c[k] for k in fields]] for key,c in sums.items()])
    save(out/"paths.tsv","sample mode compare terminal_A terminal_B adjacent operands big_X big_Y count".split(),
         [[*n,*k,v] for n,c in paths.items() for k,v in sorted(c.items())])
    save(out/"branches.tsv","sample mode site decisions scalar history".split(),
         [[*n,k,v.n,v.scalar,v.gshare] for n,c in br.items() for k,v in sorted(c.items())])
    print(dict(sums["training","signed"]))
    print({k:v["blocks"] for k,v in sums.items()})


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
