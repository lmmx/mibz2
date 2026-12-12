from statistics import median
from collections import Counter
import csv,sys
d=[{k:int(v)for k,v in x.items()}for x in csv.DictReader(open(sys.argv[1]))]
assert len(d)==431*9*4
def totals(arm):
    r=[u for u in d if u['arm']==arm]
    assert set(Counter(x['iteration']for x in r).values())=={431}
    print('arm',arm,'wrong moved trials swaps',*[sum(x[k]for x in r if not x['iteration']) for k in ('wrong','moved','trials','swapped')])
    return [sum(x['cpu_ns']for x in r if x['iteration']==i)/1e6 for i in range(1,9)]
t=[totals(i) for i in range(4)]
for i,x in enumerate(t):
    y=sorted(a/b for a,b in zip(x,t[0]))
    print(i,'ms %.3f /S %.4f second %.4f seventh %.4f /Z %.4f'%(median(x),median(y),y[1],y[6],median(a/b for a,b in zip(x,t[1]))))
