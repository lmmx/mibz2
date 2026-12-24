from collections import Counter,defaultdict
from price import screen
import csv

def read(group):
    return ({k:int(v) for k,v in row.items()} for row in csv.DictReader(open(group+'.csv')))

def aggregate(groups):
    sums=defaultdict(Counter)
    for group in groups:
        base={(a['id'],a['b'],a['depth']):a for a in read('halo-'+group) if a['psi']}
        for a in read('gapped-'+group):
            if a['g']==0:
                x=base[a['id'],a['b'],a['depth']]
                for k in ('n','r','last','coverage','nodes','contacts','visits','single','long','area'):
                    assert a[k]==x[k], (group,a,k,x)
            sums[a['b'],a['depth'],a['g']].update(a)
    return sums

def prices(a):
    base=.86*a['r']+.095*a['letters']
    def c(p,q):
        return base+p*a['queries']+q*a['contacts']
    def e(p):
        return (p+.52)*a['visits']+(9.43-.52)*a['long']+.017*a['area']
    cheap=c(1.33,.294)
    def mode(key):
        # G3a transfer sensitivity, no trim or address charge.
        return (111.30*a['r']/15141602+42.47*a[key]/2.37e6)*1e6/4+e(1.33)
    return [v/1e6 for v in (cheap,e(1.33),cheap+e(1.33),c(1.33,7.4)+e(1.33),c(4.45,.294)+e(4.45),mode('nodes'),mode('groups'),mode('packets'))]

def report(t):
    print('B d G / M atoms probes contacts groups packets final-area visits / C E CE high-contact L3 G3a@4-atoms G3a@4-classes G3a@4-packets net-within-B')
    for key in sorted(t):
        a=t[key]
        ref=t[key[:2]+(0,)]
        val=prices(a)
        print(*key,*[round(a[k]/1e6,3) for k in ('nodes','queries','contacts','groups','packets','coverage','visits')],
              *[round(x,2) for x in val],round(prices(ref)[2]-val[2],2))
if __name__=='__main__':
    for g in ('train','test','c00','c07'):
        print(g)
        report(aggregate([g]))
    print('combined primary')
    t=aggregate(['train','test'])
    report(t)
    for name,j in [('optimistic',2),('scalar contact',3),('L3',4),('G3a atoms',5),('G3a classes',6),('G3a packets',7)]:
        k=min((k for k in t if k[2]),key=lambda k:prices(t[k])[j])
        a=t[k]
        print(name,k,dict(a))
        e=prices(a)[1] if j!=4 else prices(a)[1]+(4.45-1.33)*a['visits']/1e6
        screen(a,name,prices(a)[j]-e,e)
