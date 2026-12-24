from collections import Counter,defaultdict
import csv
from price import screen

def aggregate(groups):
    t=defaultdict(Counter)
    for group in groups:
        for row in csv.DictReader(open(f'grid-{group}.csv')):
            a={k:int(v) for k,v in row.items()}
            assert a['dirty_visits']==a['dirty']
            assert a['puts16']+a['longputs']==a['success']
            t[a['psi'],a['b'],a['depth']].update(a)
    return t

def price(c):
    prep=c['r']*.86+c['dirty']*.294
    geom=c['tests']+c['extra']
    assembly=.095*c['letters']
    emit=(c['visits']-c['long'])*.52+c['long']*9.43+c['area']*.017
    ideal=c['ideal']*(1.33+.52)
    lo=prep+(geom+c['visits'])*1.33+assembly+emit
    two=lo+1.33*c['visits']
    l3=lo+(4.45-1.33)*c['visits']
    put=lo+5.55*c['puts16']+13.8*c['longputs']
    ul=lo+.52*c['success']
    return [v/1e6 for v in [ideal,prep,geom*1.33,assembly,emit,lo,two,l3,put,ul]]

def report(t):
    print('psi,b,k dirty M ideal hops M actual M ideal-E prep geometry put-byte emit-w/o-hop Low two L3 normal-put cheap-put')
    for key in sorted(t):
        c=t[key]
        print(*key,*[round(c[k]/1e6,3) for k in ['dirty','ideal','visits']],*[round(x,2) for x in price(c)])
if __name__=='__main__':
    for g in ('train','test','c00','c07'):
        print(g)
        report(aggregate([g]))
    t=aggregate(['train','test'])
    print('primary')
    report(t)
    for key in ((1,64,64),min(t,key=lambda x:price(t[x])[5])):
        c=t[key]
        print(key,dict(c))
        v=price(c)
        e=v[4]+c['visits']*1.33/1e6
        screen(c,'grid low',v[5]-e,e)
        screen(c,'only one load per test',v[5]-e-1.33*c['extra']/1e6,e)
        screen(c,'free word and prep',v[2],e)
        screen(c,'two loads',v[5]-e,v[6]-v[5]+e)
