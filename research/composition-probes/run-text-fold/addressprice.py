from collections import Counter
from price import screen
from oprice import read,costs
import csv

def total(group):
    counts=Counter()
    for g in group:
        for r in csv.DictReader(open('address-'+g+'.csv')):
            counts.update({k:int(v) for k,v in r.items()})
    return counts
if __name__=='__main__':
    for g in ('train','test','c00','c07'):
        print(g,dict(total([g])))
    groups=['train','test']
    c=total(groups)
    words=read(groups)[32]
    print('primary',dict(c))
    assert words['chain_visits']==c['v']
    emit=costs(words)[9]-c['seed']*1.33/1e6
    z=212.67/4
    j=c['writes']+c['patch']
    print('allowance ns/store', (156.375-z-emit)*1e6/j,'including metadata',j,c['words'])
    screen(c,'no publication',z,emit)
    for count in ('warm','warmbelady'):
        m=c[count]/1e6
        print(count,'break-even miss increment',(156.375-z-emit)/m)
        screen(c,count+' excl writes',z,emit+m*(4.45-1.33))
    for q in [0.294,(486.44-206.71)/4*1e6/c['writes']]:
        p=q*(j+c['words']*2)/1e6
        screen(c,f'publish {q:.3f} all L2',z+p,emit)
        screen(c,f'publish {q:.3f} MIN',z+p,emit+c['warmbelady']*(4.45-1.33)/1e6)
