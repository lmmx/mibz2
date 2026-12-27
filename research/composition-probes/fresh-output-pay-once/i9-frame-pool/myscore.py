import json,sys,math,collections,statistics as S
B=sys.argv[1]
def tq(p,df):  # student t quantile by numeric integration + bisection
    c=math.exp(math.lgamma((df+1)/2)-math.lgamma(df/2))/math.sqrt(df*math.pi)
    f=lambda x:c*(1+x*x/df)**(-(df+1)/2)
    def cdf(x,n=2000):
        h=x/n; return .5+h/3*(f(0)+f(x)+sum((4 if i%2 else 2)*f(i*h) for i in range(1,n)))
    a,b=0,50
    for _ in range(60):
        m=(a+b)/2
        if cdf(m)<p:a=m
        else:b=m
    return a
def ci(v):
    n=len(v);m=S.mean(v);h=tq(.975,n-1)*S.stdev(v)/n**.5
    return m,m-h,m+h
R=[json.loads(l) for l in open(B+'/runs.jsonl')]
bad=[]
sha={}
for l in open(B+'/binaries.sha256'):
    h,p=l.split();sha[p]=h
bins=json.load(open(B+'/bins.json'))
m=R[0]; assert m['phase']=='machine' and R[-1]['phase']=='end'
if R[-1]['records']!=len(R)-1: bad.append('end count')
for k,p in bins.items():
    if sha[p]!=m['builds'][k]: bad.append('build map '+k)
if len(set(sha.values()))!=6: bad.append('same build twice')
want={'x4':'0bb184f44d120804'}
hs=collections.defaultdict(set); ob=collections.defaultdict(set)
A=['base','lazy-pages','frames'];L=['default','jcc32'];F=['x4','x1','h06','text','random','records','runs','pattern','onebyte']
for i,x in enumerate(R[1:-1]):
    x['i']=i
    if x['exe_sha256']!=m['builds'][x['layout']+'/'+x['arm']]: bad.append(('exe',i))
    hs[x['file']].add(x['hash']);ob[x['file']].add(x['output_bytes'])
    if x['threads']!=10: bad.append(('threads',i))
    if x.get('anon_huge_kb',0)!=0: bad.append(('thp',i))
    if x['phase']=='route' and (x['workers']!=10 or x['fallback']): bad.append(('route',i))
    for k in('exit','rc','error','returncode'):
        if k in x: bad.append((k,i))
print('hash per file',dict(hs)); print('bytes',dict(ob))
exp=collections.Counter()
N={'x4':129,'x1':48,'h06':48}
for a in A:
    for l in L:
        for f in F:
            for p in('check','route','warm'): exp[p,l,a,f,0]+=1
            for r in range(N.get(f,24)): exp['time',l,a,f,r]+=1
    for r in range(12): exp['gate','default',a,'x4',r]+=1
got=collections.Counter((x['phase'],x['layout'],x['arm'],x['file'],x['round']) for x in R[1:-1])
print('planned',sum(exp.values()),'got',sum(got.values()),'diff',list((exp-got).items())[:5],list((got-exp).items())[:5])
# gate
G=collections.defaultdict(dict);en=[]
for x in R[1:-1]:
    if x['phase']!='gate':continue
    d={'minflt':x['minflt'],'ms':x['api_ms']}
    pl=x['perf_lines']
    if [q for q in pl if 'Events' in q]!=['Events disabled','Events enabled','Events disabled']: bad.append(('bracket',x['i'],pl))
    for q in pl:
        if 'uncore' in q:
            v,u,e,t,pc=q.split(',')[:5]
            assert u=='MiB'; en.append(float(pc))
            d['r' if 'reads' in e else 'w']=float(v)*1.048576
            d['t'+e]=float(t)/1e6-x['api_ms']
    G[x['round']][x['arm']]=d
print('counter enabled min',min(en),'n',len(en),'bracket minus api ms max',max(v for r in G.values() for d in r.values() for k,v in d.items() if k.startswith('t')))
for a in A: print(a,{k:round(S.mean(G[r][a][k] for r in G),1) for k in('r','w','minflt','ms')})
for a in A[1:]:
    for k in('r','w','minflt','ms'):
        v=[G[r][a][k]-G[r]['base'][k] for r in G];print('gate',a,k,'%.2f [%.2f, %.2f]'%ci(v), 'all rounds same sign' if len({q>0 for q in v})==1 else sum(q<0 for q in v))
v=[G[r]['frames']['r']-G[r]['base']['r'] for r in G];q=[G[r]['frames']['minflt']-G[r]['base']['minflt'] for r in G]
print('GATE open',ci(v)[2]<0 and S.mean(v)<=-90 and S.mean(q)<=-3300)
T=collections.defaultdict(dict)
for x in R[1:-1]:
    if x['phase']=='time':T[x['file'],x['round']][x['layout'],x['arm']]=x
def cmp(f,a,b):
    rr=[v for (g,r),v in T.items() if g==f and len(v)==6]
    lr=lambda v,l:math.log(v[l,a]['api_ms']/v[l,b]['api_ms'])
    o={}
    o['n']=len(rr)
    o['pool']=[math.exp(q) for q in ci([(lr(v,L[0])+lr(v,L[1]))/2 for v in rr])]
    for l in L:o[l]=[math.exp(q) for q in ci([lr(v,l) for v in rr])]
    o['ms']=ci([S.mean(v[l,a]['api_ms']-v[l,b]['api_ms'] for l in L) for v in rr])
    med=lambda c:S.median(v[l,c]['peak_kb'] for v in rr for l in L)
    o['mem']=med(a)/med(b)
    o['memL']=[S.median(v[l,a]['peak_kb'] for v in rr)/S.median(v[l,b]['peak_kb'] for v in rr) for l in L]
    o['arith']=S.mean(math.exp((lr(v,L[0])+lr(v,L[1]))/2) for v in rr)
    return o
def loses(f,o):
    r=[]
    if o['pool'][1]>1 and (f in('x1','h06') or o['pool'][0]>1.015): r.append('time')
    if o['mem']>1.05: r.append('mem')
    return r
res={}
for a,b in(('frames','base'),('lazy-pages','base'),('frames','lazy-pages')):
    print('==',a,'/',b)
    for f in F:
        o=res[a,b,f]=cmp(f,a,b)
        print('%-8s n=%3d pooled %.4f [%.4f, %.4f] D %.4f [%.4f, %.4f] J %.4f [%.4f, %.4f] ms %.3f [%.3f, %.3f] mem %.4f (%.4f %.4f) arith %.4f %s'%(f,o['n'],*o['pool'],*o['default'],*o['jcc32'],*o['ms'],o['mem'],*o['memL'],o['arith'],loses(f,o) if f!='x4' else ''))
def pas(a):
    o=res[a,'base','x4'];x=o['pool'][2]<1 and o['ms'][0]<=-.5 and all(o[l][0]<1 for l in L)
    ls=[(f,loses(f,res[a,'base',f])) for f in F if (f!='x4' and loses(f,res[a,'base',f])) or (f=='x4' and o['mem']>1.05)]
    print(a,'x4 ok',x,'guards lost',ls);return x and not ls
p=pas('frames');q=pas('lazy-pages');o=res['frames','lazy-pages','x4']
b=o['pool'][2]<1 and all(o[l][0]<1 for l in L) and not any(loses(f,res['frames','lazy-pages',f]) for f in('x1','h06'))
print('beats',b);print('INVALID' if bad else 'FRAMES' if p and b else 'LAZY_PAGES' if q else 'STOP',bad[:10])
for f in F:
    b=[S.mean(v[l,'base']['api_ms'] for l in L) for (g,r),v in T.items() if g==f];
    print(f,'base mean ms %.4f'%S.mean(b), 'median D/J', [S.median(v[l,'base']['api_ms'] for (g,r),v in T.items() if g==f) for l in L],{a:round(S.median(v[l,a]['api_ms'] for (g,r),v in T.items() if g==f for l in L),3) for a in A})
ol=[x['others_busy'] for x in R[1:-1]];print('others_busy max',max(ol),'over .5',sum(q>.5 for q in ol),'over 1',sum(q>1 for q in ol)); 
print('majflt',sum(x.get('majflt',0) for x in R[1:-1]))
