"""P72. Model full and independent B sublists with the same register tail rules."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import p5,p13,p18,p27,p53,p59,p71
from inventory import blocks
from profile import save,sha


def guide(s,g,i,live):
    # Names 1..T-1 are reserved. Positive S use names T..T+s-1.
    # L requires all guide words before it can read the first.
    space=(10*(s+1))//4-s
    nr=s
    last=None
    for name,l,h,u,v in p53.events(g,i,s,"aligned"):
        if name=="C" and last=="C":
            continue
        nr+=1
        q=min(u+1,len(g))
        stop=12*(s+1) if q==len(g) else 10*(s+1)+2*q
        space=min(space,stop//4-nr)
        last=name
    assert nr==live
    return min(space,65536-nr)


def start_pair(d,T):
    low,high=d%T,1+d//T
    assert 0<=low<T and 0<high<T
    return low,high


def machine(edges,m,left,T,info,br):
    # T=1 is the unchanged control. Otherwise [1,T) are delimiter cells.
    pv,nx,roots=p71.orders(edges,m,left)
    nodes=T+len(edges)
    def names(seq):
        return [s+T-1 if s else 0 for s in seq]
    def shift(data):
        return [names([a[0]])+[0]*(T-1)+names(a[1:]) for a in data]
    pv,nx=shift(pv),shift(nx)
    end=names(roots[1])
    detached=T!=1
    born={}
    if detached:
        first=nx[1][end[-1]]
        assert first
        nx[1][0]=first
        pv[1][first]=0
        d=0
        for q in end:
            x,y,w,_=edges[q-T]
            assert d==m+y-w
            born[q]=d
            pv[1][q],nx[1][q]=start_pair(d,T)
            d+=w
        assert d==m
    width=[0]*T+[e[2] for e in edges]
    word=[b""]*T+[e[3] for e in edges]
    def valid():
        for a in pv+nx:
            assert len(a)==nodes and min(a)>=0 and max(a)<nodes
    valid()
    x,y=pv[0][0],pv[1][0]
    aw,bw=width[x],width[y]
    wx,wy=word[x],word[y]
    steps=[]
    puts=[]
    zero=None
    while left:
        w=min(aw,bw)
        assert T<=x<nodes and T<=y<nodes and 0<w<=left
        left-=w
        id0,id1=x-T+1,y-T+1
        if x==y:
            steps.append((id0,id1,aw,bw,wx,wy,"cycle"))
            x,y=pv[0][x],pv[1][x]
            nx[0][x]=nx[1][y]=0
            aw,bw=width[x],width[y]
            wx,wy=word[x],word[y]
            if detached: info["cycles"]+=1
            continue
        merged=wx+wy
        if wx and wy:
            puts.append((left+w,w,wx,wy))
        assert x!=y
        if aw<bw:
            p=pv[0][x]
            nx[0][p]=0
            n=nx[0][y]
            steps.append((id0,id1,aw,bw,wx,wy,n==0))
            pv[0][x],nx[0][x]=y,n
            nx[0][y],pv[0][n]=x,x
            width[x],word[x]=aw,merged
            bw-=aw
            if not n:
                wx=merged
            else:
                x=p
                aw,wx=width[x],word[x]
        elif aw>bw:
            p=pv[1][y]
            assert not p or p>=T
            nx[1][p]=0
            n=nx[1][x]
            if 0<n<T:
                # Replacing this end by zero would retain y as a tail
                # instead of moving to p. Record the first live difference.
                info["delimiter_writes"]+=1
                if left and zero is None:
                    zero=(len(steps),id0,id1,aw,bw,left,p-T+1)
            steps.append((id0,id1,aw,bw,wx,wy,n==0))
            pv[1][y],nx[1][y]=x,n
            nx[1][x],pv[1][n]=y,y
            width[y],word[y]=bw,merged
            aw-=bw
            if not n:
                wy=merged
            else:
                y=p
                bw,wy=width[y],word[y]
        else:
            p=pv[0][x]
            nx[0][p]=0
            u,v=pv[0][y],nx[0][y]
            steps.append((id0,id1,aw,bw,wx,wy,v==0))
            pv[0][x],nx[0][x]=u,v
            nx[0][u],pv[0][v]=x,x
            q=pv[1][y]
            nx[1][q]=0
            width[x],word[x]=aw,merged
            if not v:
                wx=merged
            else:
                x=p
                aw,wx=width[x],word[x]
            y=q
            bw,wy=width[y],word[y]
    pv[0][0],pv[1][0]=x,y
    if x: width[x]=aw
    if y: width[y]=bw
    valid()
    def chain(t):
        z=0
        ans=[]
        while nx[t][z]:
            v=nx[t][z]
            assert pv[t][v]==z and v>=T and len(ans)<len(edges)
            ans.append(v)
            z=v
        assert pv[t][0]==z
        return ans
    top=chain(0)
    assert top and sum(width[q] for q in top)==m
    dest={}
    if not detached:
        d=0
        for q in chain(1):
            dest[q]=d
            d+=width[q]
        assert set(dest)==set(top) and d==m
    else:
        assert not chain(1)
        for q in top:
            a,b=pv[1][q],nx[1][q]
            repair=a>=T or b>=T
            br["test"](repair)
            if repair:
                info["repairs"]+=1
                z=q
                total=width[q]
                while True:
                    br["prev"](pv[1][z]>=T)
                    if pv[1][z]<T: break
                    z=pv[1][z]
                    total+=width[z]
                low=pv[1][z]
                root=z
                z=q
                while True:
                    br["next"](nx[1][z]>=T)
                    if nx[1][z]<T: break
                    z=nx[1][z]
                    total+=width[z]
                high=nx[1][z]
                d=(high-1)*T+low
                assert 0<high<T and d==born[root]
                cursor=d+total
                while True:
                    cursor-=width[z]
                    p=pv[1][z]
                    pv[1][z],nx[1][z]=start_pair(cursor,T)
                    info["writes"]+=1
                    br["store"](p>=T)
                    if p<T: break
                    z=p
                assert cursor==d and z==root
            a,b=pv[1][q],nx[1][q]
            assert a<T and 0<b<T
            dest[q]=(b-1)*T+a
        assert all(dest[q]==d for q,d in born.items())
        valid()
    d=0
    pieces=[]
    for j in top:
        pieces.append((d,dest[j],width[j],word[j]))
        d+=width[j]
    return steps,puts,pieces,zero


def small():
    case=0
    for s in range(1,4):
        for m in range(1,6):
            for g in p59.compositions(s+1,m):
                for i in p59.compositions(s+1,m):
                    for widths in ((16,)*s,tuple(range(16,16+s)),tuple(reversed(range(16,16+s)))):
                        for labels in ((0,)*s,tuple(range(s-1,-1,-1)),tuple([255,0]*s)[:s]):
                            case+=1
                            yield 'small',case,p59.source(g,i,widths,labels)
    a=0
    for q in (0,1,5,11):
        short=[1,1,1,128]
        long=[128,1,1,1]
        for g,i in ((short,long),(long,short)):
            a+=1
            yield "multiple",a,p59.source(g,i,[16,17+q,16],[0,1,0])
    s=21504
    yield 'limit',1,p59.source([1]*s+[0],[0]+[1]*s,[16]*s,[0]*s)
    yield 'limit',2,p59.source([32768,0],[0,32768],[32768],[0])
    yield 'limit',3,p59.source([0,1],[0,1],[32768],[255])
    yield 'limit',4,p59.source([1,0],[1,0],[32768],[255])
    yield 'limit',5,p59.source([0,32768],[32768,0],[16],[0])


def main(work,out):
    data=[]
    totals=defaultdict(Counter)
    costs=defaultdict(lambda:defaultdict(p27.Branch))
    refs={int(b['block']):b for b in p13.table("P71/blocks")}
    witnesses={}
    def check(name,block,source):
        raw,n,m=source
        g,i=[p18.gaps(raw,t,n,m) for t in (0,1)]
        edges,birth,_=p53.four(raw,n,m,g,i,'aligned')
        left=n-birth["removed_mass"]
        c=Counter(cases=1,s=len(raw),nodes=len(edges),rows=m)
        room=guide(len(raw),g,i,len(edges))
        for t in (512,1024):
            c["range_"+str(t)]=int(m<=t*(t-1))
            c["room_"+str(t)]=int(room>=t)
            c["fit_"+str(t)]=int(room>=t and m<=t*(t-1))
        v,log,pcs,_=machine(edges,m,left,1,c,costs[name])
        T=1024 if m>512*511 or name=="limit" else 512
        assert T+len(edges)<=65536
        if name=="limit" and block==1:
            assert T+len(edges)==65536
        new,other,actual,zero=machine(edges,m,left,T,c,costs[name])
        assert (v,log,pcs)==(new,other,actual),(name,block)
        if zero:
            c["zero_cases"]=1
            if name not in witnesses:
                witnesses[name]=[name,block,n,m,*zero,repr(raw) if name=="small" else '-']
        c.update(steps=len(v),terminals=len(pcs),puts=len(log))
        totals[name].update(c)
        if name=='training':
            ref=refs[block]
            assert sha(repr(pcs).encode())==ref["pieces_sha256"]
            for k,v in (('multi','repairs'),('multi_pieces','writes'),('terminals','terminals'),
                        ('steps','steps'),('puts','puts')):
                assert c[v]==int(ref[k])
            data.append((block,room,c))
    for r,thin,_,v,sw in blocks(work/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,v,sw)
        check('training',r['block'],(raw,r['n'],r['m']))
    for item in small():
        check(*item)
    assert totals['training']['cases']==117 and totals['small']['cases']==52002
    out.mkdir(parents=True)
    fields=sorted(set.union(*(set(c) for c in totals.values())))
    save(out/"blocks.tsv",["block","max_T",*fields],[[k,r,*[c[z] for z in fields]] for k,r,c in data])
    save(out/"summary.tsv",["set",*fields],[[k,*[c[z] for z in fields]] for k,c in totals.items()])
    save(out/"zero.tsv","set block n m step x y aw bw left next_y raw".split(),witnesses.values())
    save(out/"paths.tsv","set branch decisions misses history".split(),
         [[k,t,v.n,v.scalar,v.gshare] for k,b in costs.items() for t,v in b.items()])
    print(dict(totals['training']))
    print({k:v['cases'] for k,v in totals.items()})
    for t,v in costs['training'].items():
        print(t,v.n,v.scalar,v.gshare)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
