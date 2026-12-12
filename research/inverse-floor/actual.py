import csv,sys
from itertools import product
rows=list(csv.DictReader(open(sys.argv[1]),delimiter='\t'))
for h,t in product([8,16],[8,16,24,32,64]):
 r=[{k:int(v) for k,v in x.items()} for x in rows if int(x['h'])==h and int(x['min'])==t]
 assert len(r)==431
 s={k:sum(x[k] for x in r) for k in r[0]}
 if t==8: print('common:',{k:s[k] for k in ['n','m','d','used','steps','lit','short']},'max d',max(x['d'] for x in r),'min free',min(x['free'] for x in r),'types',[sum(x['form']==i for x in r) for i in range(3)])
 print(h,t,'total',s['payload'],'pct',round(100*s['payload']/s['n'],3),'max cores',max(x['cores'] for x in r),*(f'{k}:{s[k]}' for k in 'pool outside sites over8 over16 hard upto5'.split()),'pass',s['payload']*10<3*s['n'] and s['sites']*100<=s['n'] and s['over16']*1000<s['steps'])
