import sys,csv
v=list(csv.DictReader(open(sys.argv[1])))
print(*list(v[0])[1:])
for k,b in ((1,1),(2,1),(3,1),(4,1),(4,0)):
 h=[u for u in v if int(u['K'])==k and int(u['both'])==b];assert len(h)==233
 print(k,b,*(sum(int(u[i])for u in h)for i in list(h[0])[3:]))
