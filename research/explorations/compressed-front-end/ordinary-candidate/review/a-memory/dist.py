"""dist.py WORKERS RUNS OVERLAP FILE..: how often each program's peak lies at which height, both in turn, a process each"""
import subprocess,sys,collections,os,statistics as st
B="w/bin/peaks-"; w,n,o=sys.argv[1],int(sys.argv[2]),sys.argv[3]
for f in sys.argv[4:]:
    v={"stock":[],"text":[]}
    for r in range(n):
        for k in (("stock","text"),("text","stock"))[r%2]:
            v[k].append(int(subprocess.run(["nice",B+k,w,"1",f],env={**os.environ,"OVERLAP":o},capture_output=True,text=True).stdout.split()[-1]))
    print(f,w,"workers",n,"runs overlap",o,"median %+.2f%%"%(100*st.median(v["text"])/st.median(v["stock"])-100))
    for k in v: print("  ",k,dict(sorted(collections.Counter(round(x/1e6,1) for x in v[k]).items())))
