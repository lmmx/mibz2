"""Same control clock as the predeclared bound. Keep the raw displacement too."""
from pathlib import Path
from traffic_price import cg
import gzip,sys,csv,statistics as st
p=Path(sys.argv[1])
seq=[{k:int(v) for k,v in row.items()} for row in csv.DictReader(gzip.open(str(p)+'.csv.gz','rt'))]
arms=sorted(set(w['arm'] for w in seq))
rows={(v['arm'],v['round'],v['id']):v for v in seq}
rep=range(1,11)
ids=range(117)
assert len(seq)==len(rows)==117*11*len(arms)
def price(a,r,k):
    return sum(rows[a,r,i][k] for i in ids)
def front(a,r): return price(a,r,'front')
def wire(a,r): return price(a,r,'wire')
print(p.name,'median of sums, ms, then sum of paired block medians, ms')
for a in arms:
    print(a,' '.join(f'{k}={price(a,0,k)}' for k in 'm runs bands chunks slices slots aux pages epochs'.split()))
    fs=st.median(front(a,r) for r in rep)
    ws=st.median(wire(a,r) for r in rep)
    summ=st.median(front(0,r)-front(a,r)+min(wire(0,r),11580000)-wire(a,r) for r in rep)
    def diff(k,i):
        return st.median(rows[0,r,i][k]-rows[a,r,i][k] for r in rep)
    f=sum(diff('front',i) for i in ids)
    w=sum(diff('wire',i) for i in ids)
    control=sum(st.median(rows[0,r,i]['wire'] for r in rep) for i in ids)
    both=sum(st.median(sum(rows[0,r,i][k]-rows[a,r,i][k] for k in ('front','wire')) for r in rep) for i in ids)
    print(a, ' '.join(f'{k}={v/1e6:.4f}' for k,v in dict(front=fs,wire=ws,sum_cap_net=summ,front_net=f,wire_net=w,total_net=both,wire_cap=max(control-11580000,0),paired_cap_net=both-max(control-11580000,0)).items()))
file=Path(str(p)+'.cg.gz')
if not file.exists(): sys.exit()
s=cg(file,['::'+k+str(a) for a in arms for k in ('front','link')])
if 3 in arms:
    # Both invocations of link0 share one instruction address. Use exactly
    # the same binary with only the failed blocks to measure these Ir.
    no={i for i in ids if rows[3,0,i]['epochs']==0}
    assert len(no)==11
    aux=cg(p.parent/'retry.cg.gz',['::front0','::link0'])
    print('refused ids',sorted(no))
    for key in ('::front0','::link0','::front3','::link3'):
        print(key,*(s[key][e] for e in 'calls Ir Dr Dw d1 DLmr DLmw data Bcm'.split()))
    for k in ['front','link']:
        assert aux['::'+k+'0']['calls']==2*len(no)
        assert s['::'+k+'0']['calls']==117+len(no)
    assert s['::front3']['calls']==117 and s['::link3']['calls']==106
    def rerun(key):
        v=aux['::'+key+'0']['Ir']
        assert v%2==0
        return v//2
    f,w=rerun('front'),rerun('link')
    raw_f=s['::front0']['Ir']-f
    raw_w=s['::link0']['Ir']-w
    print('retry Ir',f,w,'control Ir',raw_f,raw_w)
    print('capped net Ir',raw_f+min(raw_w,30290000)-s['::front3']['Ir']-s['::link3']['Ir']-f-w)
    sys.exit()
def call(a,k):
    x=s['::'+k+str(a)]
    assert x['calls']==117,x
    return x
print('arm part calls Ir Dr Dw d1 DLmr DLmw data Bcm')
for a in arms:
    for k in ('front','link'):
        print(a,k,*(call(a,k)[e] for e in 'calls Ir Dr Dw d1 DLmr DLmw data Bcm'.split()))
    f=call(0,'front')['Ir']-call(a,'front')['Ir']
    w=min(30290000,call(0,'link')['Ir'])-call(a,'link')['Ir']
    print(a,'capped net Ir', f,w,f+w)
