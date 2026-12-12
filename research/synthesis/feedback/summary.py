import csv,sys
from statistics import median
data=[{k:v if k=='method' else int(v)for k,v in x.items()}for x in csv.DictReader(open(sys.argv[1]))]
summary=[]
for k in dict.fromkeys(x['method']for x in data):
    a=[x for x in data if x['method']==k]
    assert len(a)==431
    s=lambda j:sum(x[j]for x in a)
    m=lambda j:max(x[j]for x in a)
    if not summary:
        print('chars vertices arcs lower',*[s(j)for j in 'n r a mx'.split()])
        print('method live maxlive avgpath arcs vertices singles full shorts big livearcs maxarcs')
    summary.append((k,s('live'),m('live'),'%.2f'%(s('n')/s('live')),*[s(j) for j in 'arcs cut one full shorts big livearcs'.split()],m('livearcs')))
for r in sorted(summary,key=lambda x:x[1]):print(*r)
