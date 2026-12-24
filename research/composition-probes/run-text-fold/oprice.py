"""H. Counts in individual operations. Timing columns in core ms x1."""
from collections import Counter,defaultdict
from price import screen
import csv

def read(groups):
    t=defaultdict(Counter)
    for g in groups:
        for row in csv.DictReader(open(f'overlap-{g}.csv')):
            a={k:int(v) for k,v in row.items()}
            assert a['opt']<=min(a[v+'_visits'] for v in ('left','long','fixed'))
            assert a['long_visits']-a['long_positive']<=a['long_single']<=a['long_visits']-a['long_positive']+1
            assert abs(a['fixed_visits']-a['blocked'])<=1
            a['blocks']=1
            t[a['b']].update(a)
    return t

def costs(c,d=16):
    z=str(d)
    nn=c['nodes'+z]
    jumps=c['nonzero'+z]+(d.bit_length()*c['blocks']+c['seed']//d)
    probes=c['probes'+z]+(d.bit_length()*c['blocks']+c['seed']//d)
    words=c['letters'+z]-c['k']
    write=(c['H']+c['seed'])*.095+c['paths']*.86
    # optimistic on control flow and selection. A separate final layout is
    # necessary. Charge a scatter per original strip, .294 per address.
    addresses=c['covered']*.294
    prep=c['r']*.86
    merge=prep+words*.095+c['contacts'+z]*7.4
    pre=prep+words*.095+(nn-c['k'])*1.33
    searching=write+jumps*1.33
    paid=(c['r']*(111.30/15.1416)+(nn-c['k'])*(42.47/2.37))/4
    def e(p,fee,extra=0):
        v=c[p+'_visits']
        return (fee+.52)*v+(9.43-.52)*c[p+'_long']+.017*c[p+'_area']+extra*c[p+'_positive']
    fwd=e('long',1.33)
    C=paid+searching+addresses
    return [v/1e6 for v in (c['H']*1.33,searching,addresses,pre,merge,paid,1.85*c['opt'],e('fixed',1.33),fwd,e('chain',1.33),pre+searching+addresses+fwd,merge+searching+addresses+fwd,C+fwd,C+e('long',1.33,1.33),C+e('long',4.45),C+fwd+(probes*7.4-jumps*1.33),C+fwd+addresses*(.86/.294-1))]

def report(t,brief=False):
    print('B / blocked starts positive letters coverage min fixed left long chain / max')
    for b,c in t.items():
        print(b,*[round(c[k]/1e6,4) for k in ('blocked','paths','positive','H','covered','opt','fixed_visits','left_visits','long_visits','chain_visits')])
    print('B D direct probe address indexed zip G3a/4 ideal Efixed Elong Echain / indexed zip G3a/4 extra L3 7.4 scatter')
    for b,c in t.items():
        for d in ([16] if brief else (16,64,256)):
            print(b,d,*[round(x,2) for x in costs(c,d)])
if __name__=='__main__':
    for g in ['train','test','c00','c07']:
        print(g);report(read([g]),True)
    print('primary')
    t=read(['train','test'])
    report(t)
    for b,c in t.items():
        a=costs(c)
        v=a[12]-a[8]
        print(b, 'C budget VM',round(4*(156.375-a[8]),2), 'scaled provisional',round(4*v,2))
        screen(c,'projected 4x G3a',v,a[8])
        screen(c,'probes at intersection',a[15]-a[8],a[8])
