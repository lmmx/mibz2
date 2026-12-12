import csv,statistics as st,sys
for k in ['0','8']:
    rows=[x for x in csv.DictReader(open('programs.csv')) if x['k']==k]
    assert len(rows)==233
    total=lambda key:sum(int(x[key]) for x in rows)
    print(k,*[total(key) for key in ('n','size','parts','literal','shares','copy','bytes','stored')],*[round(total(key)/1e6,2) for key in ('init_ns','route_ns','layout_ns','normalize_ns')])
if len(sys.argv)==1: sys.exit()
groups={}
for r in csv.DictReader(open(sys.argv[1])):
    groups.setdefault(r['route'],{}).setdefault(r['trial'],{})[r['arm']]=r
for route,rounds in groups.items():
    assert len(rounds)==12
    for name in ('open','tour','edit','zero','order8','early'):
        calc=lambda k:[float(run[name][k]) for run in rounds.values()]
        med=lambda k:round(st.median(calc(k)),2)
        print(route,name,med('ms'),med('ticks'),med('hwm'))
    for a,b in [('tour','open'),('edit','open'),('zero','open'),('zero','tour'),('zero','edit'),('order8','edit'),('order8','zero'),('early','zero'),('early','edit'),('early','open')]:
        ratios=lambda k:[float(run[a][k])/float(run[b][k]) for run in rounds.values()]
        x=ratios('ms')
        print(route,a,b,'wall %.4f [%.4f,%.4f] lower %d/%d cpu %.4f'%(st.median(x),min(x),max(x),sum(y<1 for y in x),len(x),st.median(ratios('ticks'))))
