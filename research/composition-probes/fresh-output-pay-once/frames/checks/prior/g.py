import subprocess,random,re,statistics as T
S='/tmp/claude-0/s/453378708451/scratchpad/';C='/home/user/mibz2/corpora/';H=S+'check/prior/'
A={'stock':S+'tgt-b-stock/release/r_stock','v2':S+'tgt-b-v2/release/r_v2','fp':S+'tgt-b-fp/release/r_fp','p3987':H+'tgt/release/r_3987'}
random.seed(5);R={}
for r in range(8):
  for f in ('wikidata-x4','wikidata'):
    for a in random.sample(list(A),len(A)):
      p=subprocess.run([A[a],C+f+'.bz2','10','2'],capture_output=True,text=True)
      for c,l in enumerate(p.stdout.splitlines()):
        R.setdefault((f,c+1,a),[]).append((int(re.search(r'beyond (-?\d+)',l)[1]),re.search(r'hash (\w+)',l)[1],'true' in l))
def d(a,b):
  v=[y[0]-x[0] for x,y in zip(b,a)]; return '%.0f +- %.0f'%(T.mean(v),T.stdev(v)/len(v)**.5)
for k in sorted(R):
  v=R[k];print(k,len(v),'median',T.median(y[0] for y in v),'less stock',d(v,R[k[0],k[1],'stock']),'less v2',d(v,R[k[0],k[1],'v2']),'less 3987',d(v,R[k[0],k[1],'p3987']),{y[1] for y in v},sum(y[2] for y in v),flush=True)
print('END',flush=True)
