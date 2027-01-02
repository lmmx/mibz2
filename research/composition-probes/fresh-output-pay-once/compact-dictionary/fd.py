# fd.py ROUNDS FILE...: faults past the output's pages at ten workers, the dictionary arms paired by round with their bases
import subprocess,random,re,statistics as T,sys
S='/tmp/claude-0/s/453378708451/scratchpad/'
P=[p.split(':') for p in 'd:stock db:b2 df:fp dc:fpb'.split()]; A=sorted({x for p in P for x in p}); random.seed(7)
for f in sys.argv[2:]:
    R={}
    for r in range(int(sys.argv[1])):
        for a in random.sample(A,len(A)):
            o=subprocess.run([f'{S}tgt-b-{a}/release/r_{a}',f,'10','2','q'],capture_output=True,text=True).stdout.splitlines()
            for c,l in enumerate(o): R.setdefault((c+1,a),[]).append((int(re.search(r'beyond (-?\d+)',l)[1]),int(re.search(r'rss (\d+)',l)[1])))
    for c in (1,2):
        for a,b in P:
            d=[y[0]-x[0] for x,y in zip(R[c,b],R[c,a])]; m=[(y[1]-x[1])/1024 for x,y in zip(R[c,b],R[c,a])]
            print(f.split('/')[-1],'call',c,a,'less',b,f'{T.mean(d):+.0f} +- {T.stdev(d)/len(d)**.5:.0f} (base {T.median(x[0] for x in R[c,b])}) rss MB {T.mean(m):+.1f} +- {T.stdev(m)/len(m)**.5:.1f}',flush=True)
