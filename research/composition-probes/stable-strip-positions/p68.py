"""P68. Count positive endpoint replacements and unsafe sentinel coincidences on paper."""
from collections import Counter
from pathlib import Path
import sys
from inventory import blocks
import p5,p18,p53,p59
from profile import save

def examine(raw,n,m):
    s=len(raw)
    g,i=[p18.gaps(raw,z,n,m) for z in (0,1)]
    t=Counter(blocks=1,S=s)
    seen=set()
    total=0
    old='.'
    neg=[3,2]
    slot=s
    for v,a,b,p,q in p53.events(g,i,s,'aligned'):
        assert neg[0]+1==neg[1] if old=='C' else neg[0]+1!=neg[1]
        if old=='.': t['false_start']+=v=='C'
        if v=='C':
            total+=b-a
            t['peak']=max(total,t['peak'])
            t['join']+=old=='C'
        else:
            total=0
            z,u=(0,p) if v=='G' else (1,q)
            assert (z,u) not in seen
            seen.add((z,u))
            gap=(g,i)[z][u]
            assert gap.start<=a<b<=gap.end
            t[v+'_head']+=gap.seq==0
            t[v+'_tail']+=gap.seq==s
            t[v+'_short']+=a!=gap.start or b!=gap.end
            t[v]+=1
        if not (v==old=='C'):
            slot+=1
            if v!='G': neg[0]=4*slot
            if v!='I': neg[1]=4*slot+1
        old=v
    assert min(neg)>=4 and slot<3*s+3
    assert all(x.end>x.start for x in g+i)
    for v,items in (('G',g),('I',i)):
        t[v+'_leading']+=items[0].seq==0
        t[v+'_trailing']+=items[-1].seq==s
        t[v+'_covered_head']+=items[0].seq==0 and not t[v+'_head']
        t[v+'_covered_tail']+=items[-1].seq==s and not t[v+'_tail']
    t['slots']=slot
    return t

def main(work,out):
    rows=[]
    total=Counter()
    for r,thin,_,vol,sw in blocks(work/'stock.trace',217):
        raw,_=p5.endpoints(r,thin,vol,sw)
        c=examine(raw,r['n'],r['m'])
        rows.append((r['block'],c))
        total.update(c)
    total['peak']=max(c['peak'] for _,c in rows)
    assert [total[k] for k in ('slots','join','I','G')]==[672328,108306,116078,101221]
    checks=[]
    for z in [(1,32767),(16384,16384),(16384,16385),(32768,32768)]:
        c=examine(*p59.source(z,z,[16],[42]))
        assert c['peak']==sum(z) and c['join']==c['false_start']==1
        checks.append([*z,c['peak'],int(c['peak']>32768)])
    keys=sorted(total)
    out.mkdir(parents=True)
    save(out/'cases.tsv',['block',*keys],[[j,*[c[k] for k in keys]] for j,c in rows+[('total',total)]])
    save(out/'widths.tsv','left right combined recovery'.split(),checks)
    print(dict(total))
if __name__=='__main__':
    main(*map(Path,sys.argv[1:]))
