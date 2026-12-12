import csv,sys
v=list(csv.DictReader(open(sys.argv[1])))
print(*list(v[0])[1:])
for k in range(4):
 z=[u for u in v if int(u['kind'])==k]
 assert len(z)==233
 print(k,*((max if t=='longest'else sum)(int(u[t])for u in z)for t in list(v[0])[2:]))
