import csv
from collections import defaultdict

by = defaultdict(list)
for row in csv.DictReader(open('chords.csv')):
    if int(row['n']) < 65536:
        continue
    z={k:int(v) for k,v in row.items()}
    by[z['how'],z['block']].append(z)
for i in range(4):
    lines=[v for k,v in by.items() if k[0]==i]
    assert len(lines)==233
    print('policy',i)
    allrows=sum(lines,[])
    print('sums', {a:sum(t[a] for t in allrows)for a in 'active v e rank chosen open temporary double noloop loops cw ccw folded pieces powers labels rings'.split()})
    print('largest', {a:max(t[a] for t in allrows)for a in 'turns depth'.split()})
    print('passes completed remaining arcs nodes names volume')
    for d in range(1,max(map(len,lines))+1):
        run=[x[min(len(x),d)-1] for x in lines]
        print(d,sum(t['remaining']==1 for t in run),*[sum(t[a]for t in run)for a in 'remaining arcs nodes names vol'.split()])
lines=[{k:int(v) for k,v in row.items()} for row in csv.DictReader(open('spectrum.csv')) if int(row['n'])>=65536]
assert len(lines)==233
print('two passes', {k:sum(z[k]for z in lines)for k in lines[0] if k not in ('block','peak')})
print('largest', {k:max(z[k]for z in lines)for k in ('peak','passes')})
