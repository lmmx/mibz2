from pathlib import Path
from shared_price import get
import sys
p=Path(sys.argv[1])
for q in [25000,100000]:
    raw={arm:get(p,q,arm) for arm in ['stock','fr','c3']}
    for rec in ('totals','summary'):
        t=raw['c3'][rec]
        for ref,th in [('stock',0.9),('fr',0.95)]:
            c=raw[ref][rec]
            print(q,rec,'c3 /',ref,*[f'{v}={t[v]/c[v]-1:+.5%}' for v in ('Ir','ops','d1','data','all','dirty','Bcm')],t['Ir']<=1.02*c['Ir'] and t['data']<=th*c['data'])
