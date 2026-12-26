"""P64. Stable first-per-byte seam and positive I list in the L visit."""
from collections import Counter
from itertools import accumulate
from pathlib import Path
import sys
from inventory import blocks
from profile import save,sha
import p5,p18,p53

def ordered(sizes):
    return list(accumulate(sizes,initial=0))

def supply(thin,thick,rows,sw):
    """L issue. No F sweep here. The full array still serves sparse lookup."""
    s=len(sw)
    lo=ordered(thick)
    rank=ordered(thin)
    y=ordered(rows)
    w=lo.copy()
    q=lo.copy()
    cell=[None]*s
    guide=[None]*s
    last_t=[-1]*256
    # Produce the double-linked S sequence in L names, even for a singleton.
    # Sentinels 0 share no neighbours until byte closure.
    head=[0]*256
    prior=[0]*256
    tail=[0]*256
    back=[None]*(s+1)
    f_of=[0]*(s+1)
    c=Counter(blocks=1,S=s)
    for j,(x,t,width,b) in enumerate(sw,1):
        k=w[b]
        assert k<lo[b+1] and cell[k] is None
        f_of[j]=k+1
        cell[k]=(rank[b]+t,y[b]+t,x,width,j)
        y[b]+=width
        w[b]+=1
        assert last_t[b]<=t<=thin[b]
        assert lo[b]<=q[b]<=k
        guide[q[b]]=k
        q[b]+=last_t[b]!=t
        last_t[b]=t
        if tail[b]:
            back[tail[b]]=[prior[b],j]
        else: head[b]=j
        prior[b],tail[b]=tail[b],j
    assert w[:256]==lo[1:]
    h=0
    seams=[]
    r=0
    for b in range(256):
        if not thick[b]: continue
        c['active']+=1
        c['single']+=thick[b]==1
        back[tail[b]]=[prior[b],0]
        assert back[head[b]][0]==0
        if h: back[h][1]=head[b]
        else: back[0]=[0,head[b]]
        back[head[b]][0]=h
        h=tail[b]
        first=lo[b]
        assert guide[first]==first
        a=cell[first]
        assert a[0]>=r
        discard=int(a[0]==r)
        c['discarded']+=discard
        c['offered']+=q[b]-first
        c['runs']+=q[b]>first+discard
        c['only_seam']+=q[b]==first+1 and not discard
        seams.append((first+discard,q[b],r))
        r=cell[lo[b+1]-1][0]
    if h: back[0][0]=h
    order=[]
    below=-1
    for start,stop,prev in seams:
        for pos in range(start,stop):
            k=guide[pos]
            assert k>below
            if below>=0: c['adjacent']+=below+1==k
            below=k
            rt,end,_,_,j=cell[k]
            left=cell[k-1][0] if k else 0
            assert left<rt
            gap=rt-left
            order.append(p18.Gap(end-gap,end,left-rank[-1],k,j-1,k!=0 and sw[cell[k-1][-1]-1][3]==sw[j-1][3]))
    if r<rank[-1]:
        end=sum(rows)
        order.append(p18.Gap(end-rank[-1]+r,end,r-rank[-1],s,s,False))
        c['trailing']=1
    c['internal']=sum(int(x.interior) for x in order)
    c['I']=len(order)
    c['real_queue']=sum(b-a for a,b,_ in seams)
    c['guide16']=2*s
    c['guide32']=4*s
    c['active_lines16']=len({j//32 for a,b,_ in seams for j in range(a,b)})
    c['active_lines32']=len({j//16 for a,b,_ in seams for j in range(a,b)})
    return c,order,cell,back,f_of

def insert(s,n,m,raw,ordered_i,back,f_of):
    g=p18.gaps(raw,0,n,m)
    reference,summary,old=p53.four(raw,n,m,g,ordered_i,'aligned')
    assert not summary['repeat_G'] and not summary['repeat_I']
    # Each state's sentinel is circular before the negatives are prepended.
    # Build A in consecutive L names and in scattered F names.
    def linked(seq):
        a=[None]*(s+1)
        for j,u in enumerate(seq):
            a[u]=[seq[j-1],seq[(j+1)%(s+1)]]
        return a
    names=list(range(s+1))
    inv=[0]*(s+1)
    for j,k in enumerate(f_of): inv[k]=j
    assert linked(inv)==back
    sides=[[linked(names),back],[linked(f_of),linked(names)]]
    edges=[names,inv]
    c=Counter()
    neg=[[],[]]
    widths=[0]+[v[2] for v in raw]
    used=[set(),set()]
    for part,l,r,u,v in p53.events(g,ordered_i,s,'aligned'):
        assert l<r
        if part=='C' and neg[0] and neg[1] and neg[0][-1]==neg[1][-1]:
            widths[neg[0][-1]]+=r-l
            c['joined']+=1
            continue
        new=len(widths)
        widths.append(r-l)
        for z in sides:
            for ls in z: ls.append(None)
        if part!='G': neg[0].append(new)
        if part!='I': neg[1].append(new)
        if part=='C': continue
        axis=int(part=='I')
        t=ordered_i[v].seq if axis else g[u].seq
        assert t not in used[axis]
        used[axis].add(t)
        c[part+'_plain']+=1
        c[part+'_seam']+=int(part=='I' and not ordered_i[v].interior)
        pred=edges[axis][t]
        succ=edges[axis][t+1] if t<s else 0
        orig=edges[axis][t-1] if t else edges[axis][-1]
        # The low half on the predecessor is not its ordinal any more.
        changed=sides[0][axis][pred][0]!=orig
        c[part+'_changed']+=changed
        for cast,z in zip((names,f_of),sides):
            a=z[axis]
            p,q=cast[pred],cast[succ]
            assert a[p][1]==q and a[q][0]==p
            assert (a[p][0]!=cast[orig])==changed
            a[p][1]=a[q][0]=new
            a[new]=[p,q]
    assert len(widths)==len(reference)+1
    assert c['joined']==summary['joined']
    for j in range(1,len(widths)):
        assert widths[j]==reference[j-1][2]
        assert (bytes([raw[j-1][3]]) if j<=s else b'')==reference[j-1][3]
    for axis in range(2):
        left=sides[0][axis]
        right=sides[1][axis]
        # The negative pieces have the same names and append order in both.
        for j in range(len(widths)):
            at=f_of[j] if j<=s else j
            if left[j] is None:
                assert right[at] is None
            else:
                assert right[at]==[f_of[t] if t<=s else t for t in left[j]]
        coord=-m
        for j in neg[axis]:
            coord+=widths[j]
            assert coord==reference[j-1][axis]
        assert coord==0
        prev=0
        k=left[0][1]
        count=len(neg[axis])
        while k:
            a,d=left[k]
            count+=1
            assert count<len(widths) and a==prev
            coord+=widths[k]
            assert coord==reference[k-1][axis]
            prev,k=k,d
        assert left[0][0]==prev and count==len(reference)
        assert coord==n-summary['removed_mass']
    return c,sha(repr((widths,neg,sides[0])).encode())

def run(r,thin,thick,rows,sw):
    raw,_=p5.endpoints(r,thin,rows,sw)
    c,i,image,back,f_of=supply(thin,thick,rows,sw)
    s,n,m=len(sw),r['n'],r['m']
    assert i==p18.gaps(raw,1,n,m)
    covered=0
    for k,(x,y,width,b) in enumerate(sorted(raw,key=lambda z:z[1])):
        rank,end,x1,w,j=image[k]
        assert (y,x,width)==(end,x1,w) and rank==y-covered
        assert raw[j-1]==(x,y,width,b) and f_of[j]==k+1
        covered+=width
    assert covered==n-m
    extra,digest=insert(s,n,m,raw,i,back,f_of)
    c.update(extra)
    assert c['real_queue']==c['offered']-c['discarded']==c['I']-c['trailing']
    return c,digest

def main(work,out):
    result=[]
    t=Counter()
    for a in blocks(work/'stock.trace',217):
        c,digest=run(*a)
        result.append((a[0]['block'],c,digest))
        t.update(c)
    assert (t['blocks'],t['S'],t['I'],t['joined'])==(117,375526,245781,108306)
    keys=sorted(t)
    out.mkdir(parents=True)
    save(out/"totals.tsv",keys,[[t[k] for k in keys]])
    save(out/"blocks.tsv",["block",*keys,"links_sha256"],[[b,*[c[k] for k in keys],d] for b,c,d in result])
    print(dict(t))

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
