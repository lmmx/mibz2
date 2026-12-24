import csv
from collections import Counter,defaultdict
from price import screen

def aggregate(groups):
    rows=defaultdict(Counter)
    for g in groups:
        old={int(r['id']):r for r in csv.DictReader(open('multi-'+g+'.csv')) if r['b']=='128' and r['t']=='8'}
        for row in csv.DictReader(open('subset-'+g+'.csv')):
            a={k:int(v) for k,v in row.items()}
            assert a['m']+a['mass']==a['n']
            assert a['probes']==a['exits']+a['steps']
            if a['merge']==0 and a['t']==8:
                for k,l in [('arcs','kt'),('m','m'),('deep','long'),('area','area'),('seed','seed')]:
                    assert a[k]==int(old[a['id']][l]),(g,k,a[k],old[a['id']][l])
            a['count']=int(a['seed']>0)
            rows[a['t'],a['merge'],a['skip']].update(a)
    return rows
def price(a):
    # Charge terminal byte followed by the word. Correct the marked split.
    def c(q):
        return .86*a['r']+.294*a['m']+q*a['probes']+.095*a['letters']
    def e(q):
        return (q+.52)*a['m']+.52*a['count']+(9.43-.52)*a['deep']+.017*a['area']
    # Sum of logical loads and writes for packed full records, not DRAM.
    mem=16*a['r']+16*a['probes']+24*a['exits']+2*a['letters']+16*a['m']
    op=c(1.33)+e(1.33)
    relaxed=op-1.33*(a['probes']-a['actions'])-.095*(a['letters']-a['words'])
    priced=op+4.5*a['splits']+(5.2-1.33)*a['masked']
    return [v/1e6 for v in (c(1.33),e(1.33),op,priced,c(4.45)+e(1.33),c(1.33)+e(4.45),c(4.45)+e(4.45),relaxed,mem,mem*.006)]
def report(groups):
    t=aggregate(groups)
    print(groups)
    print('t merge skip / m A roots steps deposits exits letters words actions / C E low event C-high E-high L3 free-opt MB seq')
    for k,a in sorted(t.items()):
        print(*k,*[round(a[k]/1e6,3) for k in ('m','arcs','roots','steps','draws','exits','letters','words','actions')],*[round(z,2) for z in price(a)])
    if len(groups)>1:
        for k in sorted(set(min((k for k in t if k[1]==b),key=lambda k:price(t[k])[q]) for b in (0,1) for q in (2,3,7))):
            a=t[k]
            print(k,dict(a))
            v=price(a)
            for j,name in [(2,'optimistic'),(3,'event'),(7,'free sharing')]:
                screen(a,f'{k} {name}',v[j]-v[1],v[1])
if __name__=='__main__':
    for g in ('train','test','c00','c07'):report([g])
    report(['train','test'])
