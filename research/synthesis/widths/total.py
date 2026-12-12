import csv,sys
d={}
for r in csv.DictReader(open(sys.argv[1])):
    if int(r['n'])<65536:continue
    for k,v in r.items():d.setdefault(k,[]).append(int(v))
print(len(d['n']))
for k,x in d.items(): print(k,sum(x),max(x))
