from predictprice import aggregate,model
from fringeprice import rows
from collections import Counter,defaultdict
from price import screen
from statistics import median
import csv
from pathlib import Path


def summarize(g):
    a=aggregate(g)[32,32]
    C,E,T,*_=model(a)
    c=Counter()
    mem=Counter()
    times=defaultdict(Counter)
    for group in g:
        for z in rows('branch-'+group+'.csv'):
            for k in ('peak','readbytes','allbytes'):mem[k]=max(mem[k],z.pop(k))
            assert z['states']==1+z['children']-z['nodes']
            c.update(z)
        arm=Path('O2/'+group+'.csv')
        if arm.exists():
            for x in csv.DictReader(open(arm)):times[x['arm']][int(x['rep'])]+=int(x['ns'])
    assert all(c[q]==a[q] for q in ('n','states','r'))
    d={k:median(v.values())/1e6 for k,v in times.items()}
    # Discovery additional to O1. Source reading already in C.
    A=1.33*(c['nodes']-c['endnodes'])+.294*(c['states']+c['mixedkids'])
    approaches={
        'full low':A+.294*c['contacts'],
        'full + reports':A+.294*c['contacts']+1.33*c['reports'],
        'distinct':A+1.33*c['reports'],
        'light':A+.294*c['light']+2*5.20*c['lightkeys'],
        'real intersections':A+7.4*c['contacts'],
        'free failed links':A+1.33*c['nodes'],
    }
    print(g,dict(c),dict(mem))
    print('base C E',round(C,2),round(E,2),'CE after discovery',*[f'{k} {T+v/1e6:.2f}' for k,v in approaches.items()])
    remaining=C-.86*a['r']/1e6
    if len(g)==2:
        for k,v in approaches.items():screen(a,k,C+v/1e6,E)
        print('room for discovery VM ms with C-rest, incl free C-rest, node price',round(4*(156.375-E-remaining),2),round(4*(156.375-E),2),round((156.375-T)*1e6/c['nodes'],2))
    if d:
        print('VM',*[f'{k} {v:.3f}' for k,v in d.items()])
        if len(g)==2:
            screen(a,'paid classifier only /4',d['cuts']/4,E)
            screen(a,'paid classifier + rest /4',d['cuts']/4+remaining,E)
            screen(a,'paid classifier + rest freq',d['cuts']*2.30/4.881+remaining,E)
if __name__=='__main__':
    for g in ('train','test','c00','c07'):summarize([g])
    summarize(['train','test'])
