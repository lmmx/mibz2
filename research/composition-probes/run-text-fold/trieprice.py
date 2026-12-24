from peelprice import sums,cost
from price import screen
from collections import Counter,defaultdict
from statistics import median
import csv


def report(g):
    c=sums(g)['frac']
    t=defaultdict(Counter)
    peak=Counter()
    for group in g:
        for r in csv.DictReader(open('N2/'+group+'.csv')):
            t[r['arm']][int(r['rep'])]+=int(r['ns'])
        for r in csv.DictReader(open('N2/counts-'+group+'.csv')):
            for k in ('gather','geometry','ranges','publish'):peak[k]=max(peak[k],int(r[k]))
    med={k:median(a.values())/1e6 for k,a in t.items()}
    init,visit,e=cost(c)
    print(g,'peak',dict(peak),'CE',round(init+visit,2),round(e,2))
    print('VM',*[f'{a} {x:.2f}' for a,x in med.items()])
    if len(g)>1:
        for a in ['gather','geometry','ranges','publish']:
            screen(c,a+' /4',med[a]*.25,e)
            screen(c,a+' freq',med[a]*2.30/4.881,e)
        print('room for C at quarter',4*(156.375-e),'ns/I after free routing',round((4*(156.375-e)-med['gather'])*1e6/c['I'],3),
              'observed',round((med['geometry']-med['gather'])*1e6/c['I'],3))
        print('paired ratio C to Open',median(t['publish'][j]/t['open'][j] for j in t['open']))
for group in ('train','test','c00','c07'):report([group])
report(['train','test'])
