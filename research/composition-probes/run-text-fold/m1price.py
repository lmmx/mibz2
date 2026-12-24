from statistics import median
from collections import Counter,defaultdict
import csv
from fringeprice import aggregate,prices,rows
from price import screen
def compare(groups):
    t=aggregate(groups)
    clock=defaultdict(Counter)
    info=defaultdict(Counter)
    for g in groups:
        for a in csv.DictReader(open('M1/'+g+'.csv')):
            clock[a['arm']][int(a['rep'])]+=int(a['ns'])
        for r in rows('M1/counts-'+g+'.csv'):
            a=info[r['t']]
            for x in ('book','direct','index','both'):a[x]=max(a[x],r.pop(x))
            a['maxcodes']=max(a['maxcodes'],r['codes'])
            # Grant 4096 initially resident edge lines, no conflicts,
            # and one completely untouched slot on the clipped final edge.
            a['outside']+=max(0,(r['visits']+15)//16-4096)
            a['blocks']+=1
            a.update(r)
    print(groups)
    for u in (8,16):
        a=info[u]
        z=t[1,u]
        assert all(a[k]==z[k] for k in ('m','n','steps','push','leaves','eq','tape','seed'))
        base,book,sparse,direct=[median(clock[k+str(u)].values())/1e6 for k in ('gather','book','index','direct')]
        e0=prices(z)[1]
        e=(1.33*a['visits']+.52*(a['visits']+a['blocks'])+(9.43-.52)*a['long']+.017*a['area'])/1e6
        slow=e0+1.33*z['m']/1e6
        extra=1.33*a['visits']/1e6
        print(u,'book | direct | sparse | both capacities',a['book'],a['direct'],a['index'],a['both'],'maxcodes',a['maxcodes'])
        print('gather book indexed direct Eprev Esparse-min Edirect +code +compulsory',*[round(v,3) for v in (base,book,sparse,direct,e0,slow,e,extra,3.12*a['outside']/1e6)])
        if len(groups)>1:
            print(dict(a))
            for k,c,x in [('sparse min',sparse,slow),('sparse 2 L3',sparse,slow+2*3.12*a['m']/1e6),('direct min',direct,e),('compulsory',direct,e+3.12*a['outside']/1e6),('one code',direct,e+extra),('min freq',direct*4*2.30/4.881,e)]:
                screen(a,f'M {u} {k}',c/4,x)
            print('direct VM room',round(4*(156.375-e),3),'sparse VM room',round(4*(156.375-slow),3))
if __name__=='__main__':
    for g in ('train','test','c00','c07'):compare([g])
    compare(['train','test'])
