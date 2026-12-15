import re,sys,statistics as st
from collections import defaultdict
for path in sys.argv[1:]:
 data=defaultdict(list)
 for row in open(path):
  if row.startswith('mode'):
   a=row.split()[1][:-1]
   d={k:int(v)for k,v in re.findall(r'(\w+): (\d+)',row)}
   data[int(a)].append(d)
 print(path)
 if max(map(len,data.values()))==1:
  for k in next(iter(data.values()))[0]:
   if not k.endswith('_ns'): print(k,*[data[i][0][k]for i in sorted(data)])
 else:
  for a in sorted(data):
   rows=data[a][1:]
   for x in rows:x['chain_ns']=sum(x[k+'_ns']for k in ('wire','chase','spell'))
   print(a,len(rows),' '.join(k[:-3]+' '+str(round(st.median(x[k]for x in rows)/1e6,3))for k in rows[0]if k.endswith('_ns')and any(x[k]for x in rows)))
