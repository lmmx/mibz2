from fringeprice import rows
from price import screen
from collections import Counter,defaultdict


def sums(groups):
    grid=defaultdict(Counter)
    for g in groups:
        for x in rows('lift-'+g+'.csv'):
            p=x.pop('penalty')
            assert x['states']==x['cores']+x['forced']<=min(x['left'],x['right'])
            assert x['score']+p*(x['cores']-1)==x['success']
            assert x['m']==x['cut0']+x['cut']
            assert 0<=x['cut0']+x['success']-x['n']<=1
            assert x['states']-1<=x['volume']<x['n']
            c=grid[p]
            for key in ('depth','maxwidth','maxlen'):c[key]=max(c[key],x.pop(key))
            x['blocks']=1
            c.update(x)
    assert len(grid)==7 and len({c['n'] for c in grid.values()})==1
    return grid


def estimate(a):
    pre=(.86+.294)*a['r']+.86*a['selected']
    lift=(1.33+.294)*a['states']
    graph=1.33*a['states']+.294*a['m']+.095*a['book']
    C=pre+lift+graph
    E=(1.33+.52)*a['m']+(9.43-.52)*a['long']+.017*a['deep']
    extra=(1.33+5.20)*a['gapped']
    splice=1.33*a['gaps']
    cold=3.12*(a['states']+a['gapped']+a['m'])
    return [v/1e6 for v in (pre,lift,graph,C,E,C+E,C+E-pre,C+E+extra,C+E+extra+splice,C+E+extra+splice+cold)]


def report(groups):
    grid=sums(groups)
    print(groups,'M')
    keys='selected cores forced gapped volume left right states cut m goodruns gaps errruns book positive long'.split()
    print('p',*keys,'| pre lift graph C E CE CE-no-selection +bent +splice +L3')
    for p,a in grid.items():
        print(p,*[round(a[k]/1e6,3) for k in keys],'|',*[round(v,2) for v in estimate(a)])
    return min(grid,key=lambda p:estimate(grid[p])[5])


if __name__=='__main__':
    p=report(['train'])
    for g in ['test','c00','c07']:report([g])
    report(['train','test'])
    a=sums(['train','test'])[p]
    print('selected',p,dict(a))
    pre,lift,graph,C,E,CE,free,bent,splice,cold=estimate(a)
    for name,t in [('base',CE),('no selection',free),('bent',bent),('with splices',splice),('also L3',cold)]:
        screen(a,name,t-E,E)
    print('VM allowance for partition after graph, after graph+splice, all C',*[round(4*(156.375-E-u),3)for u in (graph,graph+splice-bent,0)])
