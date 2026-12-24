from price import screen
from gridprice import aggregate as griddata
import csv
from collections import defaultdict,Counter

def aggregate(groups):
    t=defaultdict(Counter)
    for name in groups:
        for row in csv.DictReader(open(f'halo-{name}.csv')):
            a={k:int(v) for k,v in row.items()}
            t[a['psi'],a['b'],a['depth']].update(a)
    return t

def prices(c):
    m=1e6
    prep=c['r']*.86+c['thin']*.294
    # A word of length d is stored with each interval. Only one child
    # lookup is charged in the optimistic sample screen.
    sample=prep+c['tests']*1.33+c['all_letters']*.095
    sparse=prep+c['contacts']*7.4+c['letters']*.095
    word=sparse+c['puts']*5.55+c['longputs']*13.8
    cheap=sparse+.52*(c['puts']+c['longputs'])
    def e(x,l,a,p):
        return (p+.52)*x+(9.43-.52)*l+.017*a
    def cost(p):return e(c['visits'],c['long'],c['area'],p)
    pages=e(c['pages'],c['plong'],c['parea'],1.33)
    return [v/m for v in (prep,sample,sparse,word,cost(1.33),sample+cost(1.33),sparse+cost(1.33),sparse+cost(2.66),sparse+cost(4.45),word+cost(1.33),cheap+cost(1.33),sparse+pages,sparse+1.85*c['ideal'])]
def report(t):
    print('psi b d / thin ideal visits contacts fragments (M) / prep samples zip puts E / sample-1 zip-1 zip-2 zip-L3 puts-1 cheap-1 page-1 ideal-1')
    for key in sorted(t):
        c=t[key]
        print(*key,*[round(c[k]/1e6,3) for k in ('thin','ideal','visits','contacts','fragments')],*[round(x,2) for x in prices(c)])
if __name__=='__main__':
    for g in ('train','test','c00','c07'):
        print(g)
        report(aggregate([g]))
    print('primary')
    t=aggregate(['train','test'])
    report(t)
    for key in ((1,64,64),min(t,key=lambda x:prices(t[x])[5]),min(t,key=lambda x:prices(t[x])[6])):
        c=t[key]
        print(key,dict(c))
        v=prices(c)
        for kind,idx in [('one nearest sample',5),('sparse zip',6),('sparse zip & puts',9)]:
            screen(c,kind,v[idx]-v[4],v[4])
        for kind,idx in [('two probes',7),('aligned use',11)]:
            screen(c,kind,v[2],v[idx]-v[2])
