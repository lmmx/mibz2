"""dist.py WORKERS RUNS FILE..: the attempt's peak, one process a run, the three programs in turn: how often each height"""
import subprocess,collections,sys,statistics as st
B="/home/user/mibz2/target/cfe-text/b/mem/bin/split-"
for f in sys.argv[3:]:
    v={n:[] for n in ("stock","null","before","ours")}
    for r in range(int(sys.argv[2])):
        for n in sorted(v, key=lambda n:(hash((n,r)))):
            v[n].append(int(subprocess.run(["nice",B+n,sys.argv[1],"1",f],capture_output=True,text=True).stdout.split()[-1].split("/")[0]))
    print(f.rsplit("/",1)[1],sys.argv[1],"workers")
    for n,x in v.items():
        c=collections.Counter(round(i/9e5,1) for i in x); print(f"  {n:7} mean {st.mean(x):.0f} median {st.median(x):.0f} highest {max(x)}  in 900 kB:",*(f"{k}:{c[k]}" for k in sorted(c)))
