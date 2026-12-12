from collections import Counter,defaultdict
import sys,csv
from pathlib import Path
def rows(path):
    for row in csv.DictReader(open(path),delimiter="\t"):yield {k:int(v) for k,v in row.items()}
prior={(x['block'],x['k']):x for x in rows(Path(__file__).with_name('predictions.tsv'))}
t=defaultdict(Counter);peak=defaultdict(Counter)
entries={}
for x in rows(sys.argv[1]):
    a=x['k'],x['rule'];r=prior[x['block'],x['k']]
    assert x['h']==r['h'] and x['packets']==r['bands'] and x['weight']+x['frozen']==x['n']
    x['meta']=8*(x['h']+x['packets'])+x['frozen']
    x['B']=x['meta']+x['decoded'];x['input']=x['meta']+x['raw']
    t[a].update(x)
    for j in ['max','vertices','edges','B','input']:peak[a][j]=max(peak[a][j],x[j])
    entries[x['block'],x['k'],x['rule']]=x
for (b,k,r),x in entries.items():
    if r==3:
        for i in range(3):
            y=entries[b,k,i]
            assert x['decoded']<=y['decoded'] and x['payload']==y['payload']
print('k rule raw decoded B positive codes chunks max %H %B %input %cmd changes seam setup(once) select ms')
for (k,r),x in sorted(t.items()):
    n=x['n'];assert n==209706557 and x['block']==431*216
    passed=x['h']<=.02*n and x['B']<=.4*n and x['chunks']<=n/16
    print(k,['early','hash3','tied','event'][r],*(x[j] for j in ['raw','decoded','B','uses','live','chunks']),peak[k,r]['max'],*(round(100*x[j]/n,4) for j in ['h','B','input','chunks']),x['change'],x['seam'],round(x['setup_ns']*1e-6,2),round(x['choose_ns']*1e-6,2),'*' if passed else '')
print('K32 event',dict(t[32,3]),dict(peak[32,3]))
