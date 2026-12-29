"""Same feeds. Exclude post-snapshot translation, chase and all downstream."""
from pathlib import Path
import csv,sys,statistics as st,gzip
from traffic_price import cg
d=Path(sys.argv[1])
def rows(p):
    return [{k:int(v) for k,v in a.items()} for a in csv.DictReader(gzip.open(d/p,'rt'))]
def blocks(a):
    return [x for x in a if x['round']==0]
def column(ls,key):
    return [int(s[key]) for s in ls]
geometry=blocks(rows('h3.csv.gz'))
spelling=rows('e2.csv.gz')
admitted=[[int(v) for v in row[1:]] for row in csv.reader(open(d/'fh3-extents.csv')) if row[0]=='admitted']
assert len(geometry)==len(admitted)==117 and len(spelling)==117*11
total=sum(column(geometry,'m'))
short=big=full=slots=book=providers=0
for i,(b,(m,yes,num,end,mapsize)) in enumerate(zip(geometry,admitted)):
    slab=spelling[11*i:11*i+11]
    assert [r['round'] for r in slab]==list(range(11)) and all(r['m']==m==b['m'] and r['bytes']==b['size'] for r in slab)
    if not yes:
        print('refused',i,m)
        continue
    assert num==b['far'] and b['admit'] and mapsize==2*b['nwords']
    slots+=1
    book+=b['small']+8*num+mapsize+end+17*b['nwords']
    providers+=b['base']
    short+=b['short']
    big+=b['big']
    full+=st.median(column(slab[1:],'full'))
coverage=(short+big)/total
print('admissions',slots,'short',short,'extended',big,'coverage',coverage,'retained plus remap nominal bytes (accepted)',book,'vs',providers)
charges=[]
for arm in ['fhm','fh3']:
    c=cg(d/f'cg-{arm}.cg.gz')['::construction_through_edit']
    assert c['calls']==117
    print(arm,*(f'{k}={c[k]}' for k in 'calls Ir Dr Dw d1 DLmr DLmw data Bcm'.split()))
    charges.append(c)
print('builder surcharge',*(f'{k}={charges[1][k]-charges[0][k]}' for k in 'Ir Dr Dw d1 DLmr DLmw data Bcm'.split()))
net=[]
for s,l in [(6,16),(9,36)]:
    saving=193530725*coverage-s*short-l*big-(charges[1]['Ir']-charges[0]['Ir'])
    print('Ir budget',s,l,'ceiling',saving)
    net.append(saving)
def build(a):
    admissions=blocks(a)
    assert column([r for r in admissions if r['m']],'m')==column(geometry,'m')
    return sum(st.median(r['edited']-r['rank'] for r in a if r['round'] and r['id']==b['id']) for b in admissions if b['m'])
dif=[]
for j in range(6):
    a,b=[build(rows(f'fh3/{j}-{arm}.csv.gz')) for arm in ['fhm','fh3']]
    print(j,'control,price,delta ms',a/1e6,b/1e6,(b-a)/1e6)
    dif.append(b-a)
room=full-st.median(dif)
print('hot full deletion ms',full/1e6,'construct delta ms',st.median(dif)/1e6,'headroom ms',room/1e6)
print('writer gate',net[0]>=33550000 and room>=7791000 and coverage>=.9)
