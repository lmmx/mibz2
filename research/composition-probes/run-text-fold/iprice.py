"""I projected transfers and measured-operation sensitivities."""
import csv
from collections import Counter,defaultdict
from price import screen

def summary(groups):
    t=defaultdict(Counter)
    for g in groups:
        for r in csv.DictReader(open('multi-'+g+'.csv')):
            a={k:int(v) for k,v in r.items()}
            assert a['steps']+a['bytes']==a['h']+a['seed']
            assert a['kt']>=a['kb']
            a['split']=int(a['seed']>0)
            a['blocks']=1
            t[a['b'],a['t']].update(a)
    for (b,u),a in t.items():
        for k in ['kt','m','rays','active','h','seed','long','area']:
            assert a[k]==t[128,u][k],(b,u,k)
    return t

def costs(b,c):
    million=1e6
    base=(91.87 if b==16 else 66.92)*c['r']/15.141602
    # Slope from H1 Direct over base. Use B32 for larger widths.
    leader=(383.43-91.87)/13.167376 if b==16 else (212.67-66.92)/6.555154
    init=(base+leader*c['hb'])/4
    prep=(c['kt']-c['kb']+c['coarse']+c['rays'])*.86+c['m']*.294
    extra=(c['r']-c['kt'])*.86
    put=(c['h']+c['seed'])*.095
    probes=c['steps']+c['rays']+c['blocks']
    out=1.85*(c['m']+c['split'])+(9.43-.52)*c['long']+.017*c['area']
    whole=init+prep+put
    view=whole+probes*1.33*2
    skip=whole+(c['jumps']+probes-c['rays']+c['active'])*1.33
    return [v/million for v in (init,prep,put,probes*1.33*2,out,skip+out,view+out,view+out+extra,whole+probes*4.45*2+out,whole+probes*7.4*2+out,view+out+5.55*c['jumps'],whole+(c['h']+c['seed']+c['rays']+c['blocks'])*1.33-init+base/4+out,view+out+extra+c['m']*(1.204-.294),extra)]
def report(t):
    print('b t / m rays h steps jumps distinct mat extra / init prep put probe E / skip both add-stable L3 7.4 put5.55 direct H2')
    for (b,u),a in sorted(t.items()):
        print(b,u,*[round(a[k]/1e6,3) for k in ['m','rays','h','steps','jumps','distinct','distinct_bytes','extra']],*[round(v,2) for v in costs(b,a)[:-1]])
if __name__=='__main__':
    train=summary(['train'])
    for g in ['train','test','c00','c07']:
        print(g);report(summary([g]))
    print('primary')
    all=summary(['train','test'])
    report(all)
    for key in sorted(train,key=lambda k:costs(k[0],train[k])[7])[:5]:
        c=all[key]
        a=costs(key[0],c)
        print(key,dict(c))
        screen(c,'merged two probes',a[6]-a[4],a[4])
        screen(c,'incl stable sweep',a[7]-a[4],a[4])
        screen(c,'incl H2 per-slot',a[12]-a[4],a[4])
        print('paid VM ceiling',round(4*(156.375-a[4]),3),'extra over partial',round(4*(156.375-a[4]-a[0]),3))
