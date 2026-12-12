import sys,csv
v=list(csv.DictReader(open(sys.argv[1])))
assert len(v)==233
w=list(v[0])
for a,b in ((0,20),(20,len(w))):
 k=w[a:b];print(*k)
 print(*(sum(int(u[i])for u in v)if i!='largest'else max(int(u[i])for u in v)for i in k))
