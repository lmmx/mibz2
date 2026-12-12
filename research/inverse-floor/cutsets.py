from collections import Counter,defaultdict
from pathlib import Path
import csv,sys
def rows(path):
    for q in csv.DictReader(open(path),delimiter='\t'):yield {k:int(v) for k,v in q.items()}
base={(x['block'],x['k'],x['step']):x for x in rows(Path(__file__).with_name('conditional.tsv'))}
totals=defaultdict(Counter)
for r in rows(sys.argv[1]):
    if r['steps']>0:
        a=base[r['block'],r['k'],r['steps']]
        for j in ('arcs','m'):assert r[j]==a[j]
        assert r['flat']==a['spell']
    assert r['B']==r['hot']+r['literal']+r['frozen']+4*r['stored']+4*r['alarms']+12*r['arcs']+8*r['m']+64
    if not r['q']:assert r['literal']==r['flat'] and not r['hot']
    totals[r['k'],r['q'],r['c'],r['ell']].update(r)
def scale(x):
    n=x['n'];assert x['block']==431*216 and n==209706557
    return max(x['B']/(.4*n),20*x['commands']/n,200*x['m']/n)
def rank(a):
    x=totals[a];return (max(1,scale(x)),x['B'],x['commands'],a)
def line(a):
    x=totals[a]
    print(' '.join(map(str,a)),*(x[j] for j in ['labels','hot','literal','paidlit','stored','commands','B']),*(round(100*x[j]/x['n'],4) for j in ('B','commands')),round(scale(x),4))
print('k q c ell labels hot literal occurrence_lit stored executed charge %n %cmd max_relative')
allkeys=[]
for k in (0,8,16,32):
    keys=[a for a in totals if a[0]==k and a[1]]
    allkeys.extend(keys)
    d=totals[k,0,0,1]
    print('order',k,'m packets candidates tests raw single-use and ring',*[d[j] for j in ('m','arcs','alarms','tests','flat','frozen')])
    for a in sorted(keys,key=rank)[:3]:line(a)
    print('diagnostic');line((k,0,0,1))
a=min(allkeys,key=rank)
print('number passing',sum(scale(totals[k])<=1 for k in allkeys))
print('selected',a,dict(totals[a]))
