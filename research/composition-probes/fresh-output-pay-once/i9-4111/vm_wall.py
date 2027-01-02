import subprocess,sys,time,statistics as st,random,os
S='/tmp/claude-0/s/453378708451/scratchpad/'
f,w,n,*arms=sys.argv[1:]; n=int(n); R={a:[] for a in arms}
for i in range(n):
    o=arms[:]; random.Random(i).shuffle(o)
    for a in o:
        t=time.perf_counter(); subprocess.run([f'{S}tgt-b-{a}/release/r_{a}',f,w,'1','q'],stdout=subprocess.DEVNULL,check=True); R[a].append(time.perf_counter()-t)
P=dict(x.split(":") for x in os.environ["PAIRS"].split(","))
import math
for a in P:
    d=[math.log(x/y) for x,y in zip(R[a],R[P[a]])]; d.sort(); k=len(d)//5; t=d[k:len(d)-k] or d
    print('%-12s w%s wall min %.4f med %.4f | trimmed paired %+.2f%% +- %.2f'%(a+"/"+P[a],w,min(R[a]),st.median(R[a]),100*st.fmean(t),100*2*1.3*st.stdev(t)/len(t)**.5 if len(t)>1 else 0),flush=True)
