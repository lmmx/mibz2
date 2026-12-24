import csv
from collections import Counter
from price import screen

def aggregate(groups):
    t={i:Counter() for i in (8,16,32,64)}
    for g in groups:
        for row in csv.DictReader(open(f'mask-{g}.csv')):
            a={k:int(v) for k,v in row.items()}
            assert a['vconst']+a['vlinear']+a['vtwo']+a['vmany']==a['visits']
            assert a['const']+a['linear']+a['two']+a['many']==a['records']
            t[a['m']].update(a)
    return t
def report(t):
    for m,c in t.items():
        b={8:8,16:8,32:12,64:16}[m]
        print(m,*(c[k] for k in ('sources','records','used','pages','one','visits','vconst','vlinear','vtwo','vmany')),'mean code bytes',round(c['records']*b/(c['n']/900000)))
def costs(c):
    r=c['records']/1e6
    a=c['pages']/1e6
    v=c['visits']/1e6
    z=153.77/4
    margin=156.375-v*1.85-z
    charge=(r+a)*.294
    print('extra allowance ms',round(margin,3),'ns/record incl header',round(margin/r,3),'VM scaled',round(4*margin/r,3))
    for fee in (.294,.86,1.33):
        x=z+fee*r+.294*a
        screen(c,f'publish {fee} header .294',x,v*1.85)
    print('fraction L3 affordable',round((margin-charge)/(v*(4.45-1.33)),4))
    for f in (.1,.25,.50,1.):
        screen(c,f'{f} at L3',z+charge,v*(1.85+f*(4.45-1.33)))
if __name__=='__main__':
    for g in ('train','test','c00','c07'):
        print(g);report(aggregate([g]))
    t=aggregate(['train','test'])
    print('primary');report(t)
    for k,v in t.items():
        print('M',k,dict(v));costs(v)
