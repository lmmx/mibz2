import csv
from statistics import median
z={}
for d in csv.DictReader(open('observe.tsv'),delimiter='\t'):
    i=int(d['round'])
    assert int(d['fold4'])==(12245547841548739912 if d['shape']=='other' else 2207528678264994632)
    assert int(d['total_ns'])>0
    if i:z.setdefault(d['shape'],{}).setdefault(d['mode'],{})[i]=d
def span(v):
    v=sorted(v);assert len(v)==9
    return '%.4f [%.4f,%.4f]'%(v[4],v[1],v[7])
print('ms ×1 VM, CRC, fold, total, fold/carry, total/carry [2,8]')
for shape in ['whole','blind','other','priority','trim']:
    g=z[shape]
    for kind in ['carry','eight','sixteen','thirtytwo','joint']:
        def values(k,m=kind):return [int(g[m][i][k+'_ns']) for i in range(1,10)]
        def price(k):return span([x/y for x,y in zip(values(k),values(k,'carry'))])
        print(shape,kind,*[round(median(values(k))*1e-6,4) for k in ('crc','fold','total')],price('fold') if kind!='joint' else 'n/a',price('total'))
