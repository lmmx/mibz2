import csv,sys,statistics as st
from collections import defaultdict
r=[{k:int(v) for k,v in x.items()}for x in csv.DictReader(open(sys.argv[1]))]
vis={k:sum(int(x['visits'])for x in csv.DictReader(open('test.csv'))if int(x['k'])==k)for k in range(2,5)}
for k in vis:
 a=[x for x in r if x['k']==k]
 p=[x for x in a if x['arm']==0 and not x['round']]
 assert len(p)==431
 print('k',k,'visits',vis[k],'load reduce collect (ms once)', *['%.2f'%(sum(x[j]for x in p)/1e6)for j in ('load','reduce','collect')])
 n=max(x['round']for x in a)
 print('arm pub walk crc all ns/visit total/explicit wins')
 u={}
 for m in range(3):
    rows=[x for x in a if x['arm']==m and x['round']]
    vals=[]
    for t in range(1,n+1):
        block=[x for x in rows if x['round']==t]
        assert [x['i']for x in block]==list(range(431))
        q=[sum(x[j]for x in block)/1e6 for j in ['publish','write','crc']]
        vals.append(q+[sum(q),q[1]*1e6/vis[k]])
    u[m]=vals
 for m in u:
    ratios=[x[3]/y[3]for x,y in zip(u[m],u[1])]
    print(m,*['%.3f'%st.median(j)for j in zip(*u[m])],'%.4f'%st.median(ratios),sum(y<1 for y in ratios),'/',n)
