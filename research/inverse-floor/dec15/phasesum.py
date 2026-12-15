import statistics as st,json,sys
for f in sys.argv[1:]:
 for k in ('default','glibc.malloc.hugetlb=1'):
    rows=[json.loads(l[l.index('['):]) for l in open(f) if k in l][1:]
    print(k,len(rows),[round(st.median(vals)/1e6,2) for vals in zip(*rows)])
