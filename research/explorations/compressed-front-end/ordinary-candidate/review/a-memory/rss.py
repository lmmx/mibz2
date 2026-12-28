"""rss.py ROUTE WORKERS RUNS FILE..: kB resident at most, a process each, both programs in turn; median and highest; also over what the process had before"""
import subprocess, sys, statistics as st, pathlib, os
T="target-tool/release/tool"; route,w,runs,files=sys.argv[1],sys.argv[2],int(sys.argv[3]),sys.argv[4:]
rows=[]
for f in files:
    v=[[],[]]
    for r in range(runs):
        for k in ((0,1),(1,0))[r%2]:
            b,m=map(int,subprocess.run(["nice",T,"rss",str(k),route,w,f],capture_output=True,text=True,env={**os.environ,"WHOLE":"1"}).stdout.split()); v[k].append((m,m-b))
    a,b=([x[0] for x in y] for y in v); c,d=([x[1] for x in y] for y in v)
    rows.append((100*st.median(b)/st.median(a)-100,100*max(b)/max(a)-100,st.median(a),st.median(b),100*st.median(d)/max(1,st.median(c))-100,st.median(c),st.median(d),pathlib.Path(f).name))
rows.sort(reverse=True)
print(f"{route} {w} workers {runs} runs {len(rows)} files: median above 5%: {sum(r[0]>5 for r in rows)}, highest above 5%: {sum(r[1]>5 for r in rows)}, both {sum(r[0]>5 and r[1]>5 for r in rows)}; mean {st.mean(r[0] for r in rows):+.2f}%")
for r in rows[:int(os.environ.get("SHOW","6"))]: print("  %+.2f%% %+.2f%% median %d %d kB | over the start %+.1f%% %d %d %s"%r)
for r in rows[-2:]: print("  .. %+.2f%% %+.2f%% median %d %d kB | over the start %+.1f%% %d %d %s"%r)
