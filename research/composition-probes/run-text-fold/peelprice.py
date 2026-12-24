import csv
import sys
from collections import Counter,defaultdict
from price import screen


def sums(groups):
    by=defaultdict(Counter)
    for g in groups:
        with open('peel-'+g+'.csv') as f:
            for r in csv.DictReader(f):
                mode=r.pop('mode')
                a={k:int(v) for k,v in r.items()}
                assert a['mass']==a['n']
                assert a['P']==a['actions']+a['I']-a['same']
                assert a['ranges']==a['split']+a['roots']
                assert a['moves']>=a['P']-a['I']>=a['split']
                assert a['H']<=a['D']<=a['branched']
                assert a['Z']<=a['ranges']
                a['blocks']=1
                by[mode].update(a)
    assert len({c['n'] for c in by.values()})==1
    return by


def cost(c):
    M=1e6
    init=.86*c['r']+.294*(c['P']+c['m'])+.095*c['tape']
    visit=1.33*(c['I']+c['moves'])
    emit=1.33*c['m']+.52*(c['m']-c['long'])+9.43*c['long']+.017*c['deep']
    return [q/M for q in (init,visit,emit)]


def report(g):
    raw=sums(g)
    print(g,'millions')
    keys='m roots actions I branches branched H D moves split Z ranges tape long deep'.split()
    print(*keys,'| C E total desc L3 isect all')
    for name,c in raw.items():
        init,visit,emit=cost(c)
        desc=1.33*c['m']/1e6
        hot=init+visit+emit
        l3=3.12*(c['I']+c['moves']+c['m'])/1e6
        contact=(7.4-.294)*c['P']/1e6
        print(f'{name:5}',*[round(c[k]/1e6,3) for k in keys],'|',*[round(q,2) for q in [init+visit,emit,hot,hot+desc,hot+l3,hot+contact,hot+desc+l3+contact]])
    if len(g)==2:
        print('Paid VM allowances at one quarter. CE, C limit, I at M-average free routing and run rate')
        for name,c in raw.items():
            x,y,e=cost(c)
            allowed=4*(156.375-e)
            loose=allowed*1e6/c['I']
            print(f'{name:5}',*[round(u,3) for u in [x+y+e,allowed,loose]])
            screen(c,name,x+y,e)
            screen(c,name+' C without I',x+1.33*c['moves']/1e6,e)
            screen(c,name+' I at V6',x+1.33*c['moves']/1e6+4.5*c['I']/1e6,e)


if __name__=='__main__':
    if len(sys.argv)>1:report(sys.argv[1:])
    else:
        for i in ['train','test','c00','c07']:report([i])
        report(['train','test'])
