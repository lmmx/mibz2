import json,glob,collections,random,statistics as T
random.seed(1)
f,=glob.glob('ev2/output-reuse/**/default.jsonl',recursive=True)
A=collections.defaultdict(dict)
for l in open(f):
    r=json.loads(l)
    for lap in ('first','later'):
        cs=[c for c in r['calls'] if (c['lap']==0)==(lap=='first')]
        g=lambda n:T.mean(c[n] for c in cs)
        A[r.get('cell'),r['arm'],lap][r.get('round')]=dict(w=g('call_ms'),u=g('user_ms'),s=g('sys_ms'),f=g('minflt'),gap=g('call_ms')-(g('user_ms')+g('sys_ms'))/r['workers'])
def d(cell,a,b,lap,q):
    x,y=A[cell,a,lap],A[cell,b,lap]; v=[x[i][q]-y[i][q] for i in x if i in y]; m=T.mean(v); return m,2.2*T.stdev(v)/len(v)**.5,len(v)
for cell in ('wikidata-x4','wikidata-distinct-1200','smallest first','small-32'):
    for a,b in (('0','S'),('W','SW'),('B','BSW')):
        for lap in ('first','later'):
            if (cell,b,lap) in A and (cell,a,lap) in A:
                q={k:d(cell,a,b,lap,k) for k in 'wusf'}; g=d(cell,a,b,lap,'gap')
                print(cell,a,'-',b,lap,'n',g[2],'wall %.2f+-%.2f user %.1f+-%.1f sys %.1f+-%.1f gap %.2f+-%.2f'%(*q['w'][:2],*q['u'][:2],*q['s'][:2],*g[:2]),'faults %.0f'%q['f'][0],'wall/page %.3f us'%(q['w'][0]/q['f'][0]*1e3) if q['f'][0]>3000 else '')
