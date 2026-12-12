from statistics import median
import csv
stamp={}
f=open("ragged.log")
assert next(f).startswith('verified 431')
names=next(f).split()
for row in f:
    v=row.split()
    kind=v[0]
    assert len(v)==len(names)
    d={k:int(x) for k,x in zip(names[1:],v[1:])}
    stamp[kind]=d
    print(kind,"chunks / whole",round(d['chunks']/d['whole'],5),
      "tails and additional bytes loaded",d['partial'],16*d['chunks']-d['bytes'],
      "deferred store + read",d['pieces']*32)
assert stamp['trim']['pieces']==3992660 and stamp['trim']['lookups']==191735268
assert stamp['whole']['lookups']==28004
a={}
for t in csv.DictReader(open('ragged.tsv'),delimiter='\t'):
    i=int(t['round'])
    if i:a.setdefault(t['shape'],{}).setdefault(t['mode'],{})[i]=t
def span(v):
    v=sorted(v);assert len(v)==9
    return '%.4f [%.4f,%.4f]'%(v[4],v[1],v[7])
def ms(v):
    return round(median(v)*1e-6,4)
print('ms ×1 VM, CRC, provisional, bind, fold, joint, CRC/control, joint/control [2,8]')
for shape in stamp:
    g=a[shape]
    for kind in ['finish','serial','ragged','local','deferred']:
        def values(k,m=kind):return [int(g[m][i][k+'_ns']) for i in range(1,10)]
        def price(k):return span([x/y for x,y in zip(values(k),values(k,'finish'))])
        print(shape,kind,*[ms(values(k)) for k in ('crc','provisional','bind','fold','total')],price('crc'),price('total'))
