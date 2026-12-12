import collections,csv
s=collections.defaultdict(list)
for v in csv.DictReader(open('metrics.csv')):
    z={k:int(x) for k,x in v.items()}
    s[z['X'],z['Y']].append(z)
print('X Y rows runs symbols visits changes active binary tiny pairs value_bits')
for k,g in sorted(s.items()):
    assert len(g)==233
    print(*k,*[sum(r[i] for r in g)for i in 'm runs symbols arrivals changes active binary tiny pairs bits'.split()])
