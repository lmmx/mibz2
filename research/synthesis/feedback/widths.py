from statistics import median
import csv,sys
d=[{k:v if k=='p' else int(v) for k,v in x.items()} for x in csv.DictReader(open(sys.argv[1]))]
print('width policy r edges live cuts exits singletons length1 >8 letters actions words visits maxlive depth inputs')
for p in dict.fromkeys((r['w'],r['p'])for r in d):
    a=[x for x in d if (x['w'],x['p'])==p]
    assert len(a)==431
    s=lambda m:sum(x[m]for x in a)
    assert s('n')==209706557
    print(*p,*[s(m) for m in 'r edges live cuts exits one short longs letters actions records walk'.split()],max(x['live']for x in a),max(x['depth']for x in a),max(x['inputs']for x in a))
