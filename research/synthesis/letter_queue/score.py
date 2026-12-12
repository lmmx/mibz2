import csv,sys
from statistics import median as md
d=list(csv.DictReader(open(sys.argv[1])))
for route in ('w3','d10'):
    print(route)
    arms=['open','tour','letter']
    rows={a:[r for r in d if r['arm']==a and r['route']==route] for a in arms}
    for a,r in rows.items():
        assert [int(x['trial']) for x in r]==list(range(8))
        print(a,'ms %.3f ticks %.1f hwm %.1f'%tuple(md(float(x[k]) for x in r) for k in ('ms','ticks','hwm')))
    for a,b in [('tour','open'),('letter','open'),('letter','tour')]:
        u=[[float(x[k])/float(y[k]) for x,y in zip(rows[a],rows[b])] for k in ('ms','ticks','hwm')]
        r=sorted(u[0])
        print(f'{a}/{b} ms {md(r):.4f} second {r[1]:.4f} seventh {r[-2]:.4f} wins {sum(z<1 for z in r)}/8 ticks {md(u[1]):.4f} hwm {md(u[2]):.4f}')
