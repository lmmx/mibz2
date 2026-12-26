"""P65. Verify two simultaneous ordered images within the existing five-word header."""
from collections import Counter
from pathlib import Path
import sys
import p5,p18,p27,p53,p59,p64
from inventory import blocks
from profile import save,sha

def tickets(r,thin,thick,rows,sw,check_links=False):
    s,n,m=len(sw),r['n'],r['m']
    c=Counter(cases=1,S=s)
    if not 1<=s<=21844:
        c['size_recovery']=1
        return c,b'-'
    a=p64.ordered(thick)
    y=p64.ordered(rows)
    rr=p64.ordered(thin)
    raw,_=p5.endpoints(r,thin,rows,sw)
    g,i=[p18.gaps(raw,t,n,m) for t in range(2)]
    image=[None]*s
    queue=[None]*s
    follow=[None]*s
    prev=[-1]*len(thin)
    pos=a.copy()
    end=a.copy()
    hi=max([x.end-x.start for x in g]+[w for x,t,w,b in sw])
    for j,(x,t,w,b) in enumerate(sw):
        k=pos[b]
        u=end[b]
        assert a[b]<=u<=k<a[b+1] and image[k] is None
        right=y[b]+t
        image[k]=(right,j)
        # Use a deliberately invalid first value. A first raw t+1
        # never participates in a width guard or a packed read.
        assert t>=prev[b]
        d=t-max(0,prev[b])
        queue[u]=(right,((k<<16)|d)&0xffffffff)
        follow[u]=u+1
        hi=max(hi,d)
        end[b]+=t!=prev[b]
        pos[b]+=1
        y[b]+=w
        prev[b]=t
    pending=0
    ranges=[]
    for b,num in enumerate(thick):
        first=a[b]
        if not num: continue
        assert pos[b]==a[b+1] and first<end[b]
        rt=queue[first][0]
        d=rt-pending
        assert d>=0
        hi=max(hi,d)
        queue[first]=(rt,((first<<16)|d)&0xffffffff)
        ranges.append((first,end[b],a[b+1],int(d==0)))
        pending=y[b]+prev[b]
    hi=max(hi,n-pending)
    assert hi==max([x.end-x.start for x in g+i]+[w for x,t,w,b in sw])
    if hi>32768:
        c['width_recovery']=1
        return c,b'w'
    assert len(follow)+2*len(queue)+2*len(image)==5*s
    # Audit the projection view independently of the stream of tickets.
    covered=0
    for k,(x,rt,width,b) in enumerate(sorted(raw,key=lambda z:z[1])):
        j=image[k][1]
        xx,t,w,letter=sw[j]
        assert (image[k][0],xx,w,letter,rr[letter]+t)==(rt,x,width,b,rt-covered)
        covered+=w
    assert covered==n-m
    jump=queue.copy()
    next_addr=s
    direct=[]
    for start,stop,bound,skip in ranges:
        direct.extend(range(start+skip,stop))
        c['full']+=stop==bound
        c['discard']+=skip
        c['full_discard']+=int(stop==bound and skip)
    for start,stop,bound,skip in reversed(ranges):
        if stop<bound:
            jump[stop]=(next_addr,0)
            c['markers']+=1
        if start+skip<stop:
            follow[stop-1]=next_addr
            next_addr=start+skip
            c['slices']+=1
        if skip:
            jump[start]=(next_addr,0)
            c['markers']+=1
    assert next_addr==next(iter(direct),s)
    linked=[]
    j=next_addr
    while j<s:
        linked.append(j)
        assert j<follow[j]<=s
        j=follow[j]
    branch=p27.Branch()
    j=0
    read=[]
    while j<s:
        desc,word=jump[j]
        branch(word==0)
        if not word:
            assert j<desc<=s
            c['jumps']+=1
            j=desc
        else:
            read.append(j)
            j+=1
    assert direct==read==linked
    c.update(pred=branch.scalar,history=branch.gshare,tested=branch.n,accepted=1)
    out=[]
    for q in read:
        rt,word=queue[q]
        width=word&65535
        k=word>>16
        assert 0<width<=32768 and 0<=k<s
        out.append((k,rt-width,rt))
    if pending<n:
        out.append((s,pending,n))
        c['tail']=1
    assert out==[(x.seq,x.start,x.end) for x in i]
    c['entries']=len(read)
    c['only_tail']=int(not read)
    if check_links:
        p64.run(r,thin,thick,rows,sw)
    return c,repr(out).encode()

def example(g,i,width,labels,mode=0):
    s=len(width)
    raw,n,m=p59.source(g,i,width,labels)
    thin=[0]*256
    thick=[0]*256
    rows=[0]*256
    items=[None]*s
    b0=0
    for f,j in enumerate(sorted(range(s),key=labels.__getitem__)):
        x,rt,w,b=raw[j]
        # Place the entire leading/seam thin interval in the later byte,
        # the earlier byte, or an intervening byte containing no strip.
        bc=(b,b0,(b+b0)//2)[mode]
        assert b0<=bc<=b
        if b0<bc<b: assert bc not in labels
        thin[bc]+=i[f]
        rows[bc]+=i[f]
        rows[b]+=w
        thick[b]+=1
        items[j]=(x,thin[b],w,b)
        b0=b
    bc=(255,b0,(255+b0)//2)[mode]
    thin[bc]+=i[-1]
    rows[bc]+=i[-1]
    r=dict(n=n,m=m)
    assert p5.endpoints(r,thin,rows,items)[0]==raw
    return r,thin,thick,rows,items

def panels():
    for s in range(1,4):
        for m in range(1,6):
            for g in p59.compositions(s+1,m):
                for i in p59.compositions(s+1,m):
                    for w in ((16,)*s,tuple(range(16,16+s)),tuple(reversed(range(16,16+s)))):
                        for labels in ((0,)*s,tuple(range(s-1,-1,-1)),tuple([255,0]*s)[:s]):
                            yield "tiny",example(g,i,w,labels),True
                    codes=[205,7,205][:s]
                    for j in range(3):
                        yield ("later","earlier","empty")[j],example(g,i,[17]*s,codes,j),True
    for q in (0,1,5,11):
        a=[1,1,1,128]
        b=[128,1,1,1]
        for g,i in ((a,b),(b,a)):
            for j in range(3):
                yield "repeated",example(g,i,[16,17+q,16],[209,17,209],j),True
    yield "zero",example([1],[1],[],[]),False
    for s in (1,3,8,64,256,4095,4096,21844):
        none=[0]*s
        last=none+[7]
        first=[7]+none
        all_gaps=[1]*(s+1)
        for g,i in ((last,first),(first,last),(last,last),(all_gaps,all_gaps)):
            for pattern in ([0]*s,[255-(j%256) for j in range(s)]):
                yield "limit",example(g,i,[16]*s,pattern),True
    for z in (32768,32769,65535,65536):
        yield "width",example([z,0],[0,z],[16],[1]),z==32768
        yield "width",example([1,0],[0,1],[z],[1]),z==32768
    g=[1]+[0]*21845
    yield "large",example(g,g,[16]*21845,[1]*21845),False

def main(work,out):
    rows=[]
    totals={}
    for t in blocks(work/"stock.trace",217):
        c,d=tickets(*t,check_links=True)
        assert c['accepted']
        rows.append((t[0]['block'],c,sha(d)))
        totals.setdefault("training",Counter()).update(c)
    for label,t,eligible in panels():
        c,d=tickets(*t,check_links=eligible)
        assert bool(c['accepted'])==eligible
        totals.setdefault(label,Counter()).update(c)
    assert totals["tiny"]['accepted']==52002
    assert totals["training"]['entries']==245713
    keys=sorted(set.union(*(set(t) for t in totals.values())))
    out.mkdir(parents=True)
    save(out/"blocks.tsv",['block',*keys,'gaps_sha256'],[[b,*[c[k] for k in keys],d] for b,c,d in rows])
    save(out/"totals.tsv",['panel',*keys],[[l,*[c[k] for k in keys]] for l,c in totals.items()])
    for name,c in totals.items(): print(name,c["accepted"],c["jumps"],c["pred"],c["history"])

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
