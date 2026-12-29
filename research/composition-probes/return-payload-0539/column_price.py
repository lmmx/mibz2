"""Logical extents and Callgrind capacity sensitivity for J. Never add deltas."""
from pathlib import Path
import csv,statistics,sys
from traffic_price import cg
d=Path(sys.argv[1])
extra=sys.argv[2] if len(sys.argv)>2 else ''
def obs(tag):
    return [tuple(map(int,r[1:])) for r in csv.reader(open(d/f'{tag}-column.csv')) if r[0]=='column']
rows=obs('fj1')
assert rows==obs('fj0') and len(rows)==117
print('transfers',len(rows))
syms=sum(r[1] for r in rows)
print('symbols',syms,'largest',max(r[1] for r in rows),'m',sum(r[2] for r in rows))
for field,f in [('bounded header',lambda m,s:20*s),('node bound',lambda m,s:4*(17*s+12)),('graph',lambda m,s:4*m)]:
    overlap=sum(min(z,f(m,s)) for n,z,m,s in rows)
    print(field,'common prefix',overlap,overlap/syms)
    if field=='graph':
        base=sum(z+4*m for n,z,m,s in rows)
        print('nominal columns vs joint extent',base,base-overlap,'cut',overlap/base)
def trace(arm):
    p=d/f'cg-{arm}{extra}.cg.gz'
    r=cg(p)
    assert r['::attempt_with']['calls']==1 and r['ranks::front']['calls']==117
    return r['::attempt_with']
T={k:trace(k) for k in ('fr','f1','fj0','fj1')}
print('inclusive direct')
keys='Ir Dr Dw d1 DLmr DLmw data Bcm'.split()
print('arm',*keys)
for k,c in T.items():print(k,*[c[x] for x in keys])
for k,c in T.items():
    if k=='fj1':continue
    print('fj1 vs',k,*(f'{x}={T["fj1"][x]/c[x]-1:+.6%}' for x in keys))
if not extra:
    print('work/LL',T['fj1']['data']<=0.82*T['fr']['data'] and T['fj1']['data']<=0.92*T['f1']['data'] and T['fj1']['Ir']<=1.02*T['fr']['Ir'])
