import csv
from collections import Counter
from price import screen

def summary(g):
    t={(rev,method):Counter() for rev in (0,1) for method in range(4)}
    for x in csv.DictReader(open(f'feedback-{g}.csv')):
        a={k:int(v) for k,v in x.items()}
        assert a['u']+a['feedback']==a['short']+a['long']
        assert a['entries']+a['leaf']==a['pieces']
        assert a['opened']<=a['joins']
        t[a['rev'],a['method']].update(a)
    return t

def report(g,t):
    print(g,'direction policy cyclic pct lane pct cuts feedback touches joins opens pushed H fragments')
    for (a,b),c in t.items():
        n=c['k']
        print(a,b,round(c['cyclic']/n*100,1),*[c[k] for k in ('sccarea','cuts','feedback','arrivals','joins','opened','pushes','H','pieces')])
def costs(c):
    e=((c['short']+c['long'])*1.33+c['short']*.52+c['long']*9.43+c['area']*.017)/1e6
    base=(c['u']*.86+c['H']*.095+(c['pairs']+c['k'])*1.33)/1e6
    # Each split into m output segments has m-1 cuts. An interior boundary
    # found at a concat uses no rejoins. Otherwise all popped nodes are rejoined.
    joins=c['joins']-c['opened']+c['splits']-c['leaf']
    ideal=base+(joins*4.5+c['splits']*.52)/1e6
    partial=base+(c['joins']*4.5+c['pushes']*2*.52)/1e6
    real=partial+4.5*c['opened']/1e6
    flat=base+c['arrivals']*1.33/1e6
    for label,total in [('free split',ideal),('tree',partial),('tree with descent',real),('costly order + node',real+(4.45-1.33)*(c['pairs']+c['k'])/1e6),('flat',flat)]:
        screen(c,label,total,e)
    print('excl ordering/firing ms',base-(c['pairs']+c['k'])*1.33/1e6, 'flat credits',156.375-e-flat,'tree credits',156.375-e-real,'heap pushes',c['heap'])
if __name__=='__main__':
    a=summary('train')
    b=summary('test')
    t={k:v+b[k] for k,v in a.items()}
    for g,y in [('train',a),('test',b),('c00',summary('c00')),('c07',summary('c07')),('primary',t)]:
        report(g,y)
    for p,c in t.items():
        print(p,dict(c))
        costs(c)
