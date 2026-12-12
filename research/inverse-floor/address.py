import csv
rows=[{k:int(x) for k,x in r.items()} for r in csv.DictReader(open("address.tsv"),delimiter="\t")]
assert len(rows)==431
c=list(rows[0])
f=next(i for i,k in enumerate(c) if k=='fresh0')
def total(k):return sum(t[k] for t in rows)
for k in c[:f]:
    print(k,total(k),max(t[k] for t in rows))
print("first value in bin is inclusive")
for j in range(f,len(c),17):
    print(*[k+":"+str(total(k)) for k in c[j:j+17]])
print("no displacement",total("distance0"))
n=total('frames')+total('copy')
print("dynamic",n,"positive",n-total("distance0"),"cross",n-total("cross0"),"more-than-one",n-total("cross0")-total("cross1"))
print("max IDs at 24 bits minus 8-bit offset, 18 bits for singleton",max(t['wide_slots']+((t['S_S']+t['S_W']+255)//256) for t in rows))
print("hot packed 4 B/slot+24 B/whole+Bmax index, capacity estimate")
v=[4*(t['S_S']+t['S_W'])+24*t['wide_slots']+t['bitmap'] for t in rows]
print(sum(v),max(v))
