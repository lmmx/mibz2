import sys,csv
v=list(csv.DictReader(open(sys.argv[1])))
print(*list(v[0])[1:])
for k in sorted(set(int(r['k'])for r in v)):
 u=[r for r in v if int(r['k'])==k]
 assert len(u)==233
 print(k,*((max if a=='longest'else sum)(int(r[a])for r in u)for a in list(v[0])[2:]))
