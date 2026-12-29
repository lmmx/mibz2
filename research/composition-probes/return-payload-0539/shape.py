from pathlib import Path
import csv,gzip,sys,statistics as st
for path in sys.argv[1:]:
    data=[{k:int(v) for k,v in r.items()} for r in csv.DictReader(gzip.open(path,'rt'))]
    a=[r for r in data if not r['round']]
    assert len(data)==11*117 and len(a)==117
    ok=[r for r in a if r['admit']]
    def total(k,ls=a):return sum(r[k] for r in ls)
    print(Path(path).name, 'admit',len(ok),'visits',total('m',ok)/total('m'),'bytes',total('size',ok)/total('size'))
    print('all',*(f'{k}={total(k)}' for k in 'm size short big used base small large map far'.split()))
    print('kept',*(f'{k}={total(k,ok)}' for k in 'm size short big used base small large map far'.split()))
    print('max ratio',max(r['top']/r['stop'] for r in a),'nominal bytes incl map/base',sum(total(k) for k in ('small','large','map'))/total('base'))
    print('unintegrated standalone build only ms',st.median(total('ns',[r for r in data if r['round']==j]) for j in range(1,11))/1e6)
    print('refused',*[r['id'] for r in a if r not in ok])
