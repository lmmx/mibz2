# faults.py ROUNDS: the arms in random order, two calls each, ten workers; faults past the output's pages, paired by round
import subprocess,random,re,statistics as T,sys
S='/tmp/claude-0/s/453378708451/scratchpad/';C='/home/user/mibz2/corpora/'
A=('stock','v2','fp','b2','fpb','lb','fpl'); random.seed(11);R={}
for r in range(int(sys.argv[1])):
    for f in ('wikidata-x4','wikidata'):
        for a in random.sample(A,len(A)):
            o=subprocess.run([f'{S}tgt-b-{a}/release/r_{a}',C+f+'.bz2','10','2'],capture_output=True,text=True).stdout
            for c,l in enumerate(o.splitlines()):
                R.setdefault((f,c+1,a),[]).append((int(re.search(r'beyond (-?\d+)',l)[1]),re.search(r'hash (\w+)',l)[1],int(re.search(r'rss (\d+)',l)[1]),'true' in l))
base={'v2':'stock','fp':'v2','fpb':'b2','fpl':'lb','b2':'stock','lb':'stock'}
for k in sorted(R):
    v=R[k]; q=base.get(k[2]); t=''
    if q: b=[y[0]-x[0] for x,y in zip(R[k[:2]+(q,)],v)]; t=f'less {q} {T.mean(b):.0f} +- {T.stdev(b)/len(b)**.5:.0f}'
    print(*k,'n',len(v),'median',T.median(y[0] for y in v),'range',min(y[0] for y in v),max(y[0] for y in v),'rss MB %.1f'%(T.median(y[2] for y in v)/1024),t,{y[1] for y in v},'fell back',sum(y[3] for y in v))
