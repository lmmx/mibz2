import json,sys,math,collections,statistics as S,random
exec(open(__import__('os').path.join(__import__('os').path.dirname(__file__),'myscore.py')).read().split("R=[json")[0].replace("B=sys.argv[1]","B=sys.argv[1]"))
R=[json.loads(l) for l in open(B+'/runs.jsonl')][1:-1]
A=['base','lazy-pages','frames'];L=['default','jcc32']
t=[x for x in R if x['phase']=='time']
for i,x in enumerate(R): x['i']=i; x['prev']=R[i-1] if i else None
print('gate rounds: pos, ms, reads, writes, user, sys, others, before')
g=[x for x in R if x['phase']=='gate']
rr=collections.defaultdict(dict)
for j,x in enumerate(g):
    v=[float(q.split(',')[0])*1.048576 for q in x['perf_lines'] if 'uncore' in q]
    rr[x['round']][x['arm']]=(x['api_ms'],v[0],v[1])
    print(x['round'],j%3,x['arm'],x['api_ms'],'%.0f %.0f'%tuple(v),x['user_us']//1000,x['sys_us']//1000,x['others_busy'],x['others_busy_before'],x['minflt'])
fast=[r for r in rr if rr[r]['frames'][0]<118];slow=[r for r in rr if r not in fast]
print('slow frames',slow,'reads diff fast %.0f slow %.0f'%tuple(S.mean(rr[r]['frames'][1]-rr[r]['base'][1] for r in q) for q in(fast,slow)),'ms diff fast %.2f slow %.2f'%tuple(S.mean(rr[r]['frames'][0]-rr[r]['base'][0] for r in q) for q in(fast,slow)))
for a in A:
    q=sorted(x['api_ms'] for x in t if x['file']=='x4' and x['arm']==a); print(a,'timed',len(q),'top 14',q[-14:], '>med+4:',sum(v>S.median(q)+4 for v in q),'share over 120:',sum(v>120 for v in q))
print('frames timed over 119:',[(x['round'],x['layout'],x['pos'] if 'pos' in x else '',x['api_ms'],x['user_us']//1000,x['sys_us']//1000,x['others_busy'],x['minflt']) for x in t if x['file']=='x4' and x['arm']=='frames' and x['api_ms']>119])
T=collections.defaultdict(dict)
for x in t:T[x['file'],x['round']][x['layout'],x['arm']]=x
b=[S.mean(T['x4',r][l,'base']['api_ms'] for l in L) for r in range(129)];f=[S.mean(T['x4',r][l,'frames']['api_ms'] for l in L) for r in range(129)]
# overlap: every base vs every frames
B_=[x['api_ms'] for x in t if x['file']=='x4' and x['arm']=='base'];F_=[x['api_ms'] for x in t if x['file']=='x4' and x['arm']=='frames']
print('P(frames<base) over all pairs',sum(p<q for p in F_ for q in B_)/len(B_)/len(F_),'fastest base',min(B_),'frames calls under fastest base',sum(p<min(B_) for p in F_),'of',len(F_))
# chance of guards failing, normal approx with this run's spreads (t distribution by simulation)
random.seed(1);sd={}
for g_ in['x1','h06','text','random','records','runs','pattern','onebyte']:
    n=48 if g_ in('x1','h06') else 24
    v=[S.mean(math.log(T[g_,r][l,'frames']['api_ms']/T[g_,r][l,'base']['api_ms']) for l in L) for r in range(n)]
    sd[g_]=(n,S.stdev(v))
    print(g_,'sd of round log ratio %.4f'%sd[g_][1])
N=40000;c=collections.Counter();k=collections.Counter()
tc={24:tq(.975,23),48:tq(.975,47)}
for _ in range(N):
    n_=0
    for g_,(n,s) in sd.items():
        m=random.gauss(0,s/n**.5);sh=s*math.sqrt(random.gammavariate((n-1)/2,2)/(n-1))
        if m-tc[n]*sh/n**.5>0 and (n==48 or m>math.log(1.015)): n_+=1;k[g_]+=1
    c[n_]+=1
print('neutral arm fails this many guards',{q:c[q]/N for q in sorted(c)},{q:round(k[q]/N,4) for q in k})
for f_ in('records','onebyte'):
    lr=[S.mean(math.log(T[f_,r][l,'frames']['api_ms']/T[f_,r][l,'base']['api_ms']) for l in L) for r in range(24)]
    m=S.mean(lr);print(f_,'sign-flip two-sided p',sum(abs(sum(q*random.choice((-1,1)) for q in lr)/24)>=abs(m) for _ in range(N))/N)
