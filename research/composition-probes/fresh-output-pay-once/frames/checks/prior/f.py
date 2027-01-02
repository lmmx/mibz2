import subprocess,random,re,statistics as T,sys,os
S='/tmp/claude-0/s/453378708451/scratchpad/';C='/home/user/mibz2/corpora/';H=S+'check/prior/'
A={'stock':S+'tgt-b-stock/release/r_stock','v2':S+'tgt-b-v2/release/r_v2','fp':S+'tgt-b-fp/release/r_fp','p3987':H+'tgt/release/r_3987','fp+smallcopy':H+'tgt/release/r_fp'}
random.seed(3);R={}
for r in range(int(sys.argv[1])):
  for f in ('wikidata-x4','wikidata'):
    for a in random.sample(list(A),len(A)):
      e=dict(os.environ,LD_PRELOAD=H+'ms.so') if len(sys.argv)>2 else None
      p=subprocess.run([A[a],C+f+'.bz2','10','1'],capture_output=True,text=True,env=e)
      m=re.search(r'>2048: (\d+)',p.stderr)
      R.setdefault((f,a),[]).append((int(re.search(r'beyond (-?\d+)',p.stdout)[1]),re.search(r'hash (\w+)',p.stdout)[1],int(m[1])/1e6 if m else 0,int(re.search(r'rss (\d+)',p.stdout)[1])))
for k in R:
  v=R[k];b=[y[0]-x[0] for x,y in zip(R[k[0],'stock'],v)]
  print(k,'n',len(v),'median',T.median(y[0] for y in v),'less stock %.0f +- %.0f'%(T.mean(b),T.stdev(b)/len(b)**.5),'fill>2K MB %.1f'%T.mean(y[2] for y in v),'rss %.1f'%(T.median(y[3] for y in v)/1024),{y[1] for y in v})
