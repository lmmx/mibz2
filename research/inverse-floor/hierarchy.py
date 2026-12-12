import csv,sys,collections
s=collections.defaultdict(collections.Counter)
for line in csv.DictReader(open(sys.argv[1] if len(sys.argv)>1 else 'hierarchy.tsv'),delimiter='\t'):
    key=tuple(int(line[k]) for k in ('min','mode','gate'))
    s[key].update({k:int(v) for k,v in line.items()})
print('min kind gate bytes pool cmds extra hits compile(ms) recogn(ms) clipped')
r=[]
for (t,m,g),q in s.items():
    assert q['raw']==209706557
    total=q['pool']+4*(q['ops']+q['pages'])+431*32
    eff=max(total/75291579,q['ops']/9013276,q['inspect']/250000)
    r.append((eff,(t,m,g),total,q['ops'],q['inspect'],q['pool'],q['f_ns']+q['a_ns']+q['b_ns'],q['find_ns'],q['clipped']))
def show(x):
    eff,(t,m,g),total,ops,ins,pool,pre,find,clip=x
    print(t,['width','mass','depth'][m],g,total,pool,ops,ins,round(eff,3),round(pre/1e6,1),round(find/1e6,1),clip)
for x in sorted(r):show(x)
print('nondominated')
for x in sorted(r,key=lambda a:a[2]):
    if not any(all(y[i]<=x[i] for i in (2,3,4))and any(y[i]<x[i] for i in (2,3,4))for y in r):show(x)
