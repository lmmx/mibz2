import csv,sys,collections
counts=collections.defaultdict(collections.Counter)
for a in csv.DictReader(open(sys.argv[1])):
    for k in list(a)[4:]:
        counts[a['kind'],a['unit']][k]+=int(a[k])
print(*list(a)[4:])
for k,v in sorted(counts.items()):print(*k,*v.values())
