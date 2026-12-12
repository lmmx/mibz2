import csv,collections
z=collections.defaultdict(collections.Counter)
for row in csv.DictReader(open("coverage.tsv"),delimiter="\t"):
    z[tuple(int(row[k]) for k in ("min","co","w"))].update({k:int(v) for k,v in row.items()})
print("min co w fresh pool pad pieces ops pages count inspect B setup+split+code scan")
for (m,c,w),r in z.items():
    assert r["raw"]==209706557 and r["counts"]==12029
    print(m,c,w,*(r[k] for k in ('fresh','pool','pads','gaps','ops','pages','counts','inspect')),
        r['pool']+4*(r['ops']+r['pages'])+431*w,
        round((r["setup_ns"]+r["split_ns"]+r["code_ns"])/1e6,1),round(r['scan_ns']/1e6,1))
