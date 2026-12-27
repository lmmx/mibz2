import json,sys,math,collections,statistics as S,random
exec(open(__import__('os').path.join(__import__('os').path.dirname(__file__),'myscore.py')).read().split("R=[json")[0].replace("B=sys.argv[1]","B=sys.argv[1]"))
R=[json.loads(l) for l in open(B+'/runs.jsonl')][1:-1]
A=['base','lazy-pages','frames'];L=['default','jcc32']
t=[x for x in R if x['phase']=='time']
for i,x in enumerate(R): x['i']=i; x['prev']=R[i-1] if i else None
# position in triple
cnt=collections.defaultdict(list)
for x in t: cnt[x['file'],x['round'],x['layout']].append(x)
bal=collections.Counter();lo=collections.Counter()
for k,v in cnt.items():
    for p,x in enumerate(v): x['pos']=p; bal[k[0],k[2],x['arm'],p]+=1
    assert [y['i'] for y in v]==list(range(v[0]['i'],v[0]['i']+3))
print('position balance unequal cells:',[k for k in bal if len({bal[k[0],k[1],a,p] for a in A for p in range(3)})>1])
first=collections.Counter()
for r in range(129): first[min(cnt['x4',r,l][0]['i'] for l in L)==cnt['x4',r,'default'][0]['i']]+=1
print('x4 default first',first)
T=collections.defaultdict(dict)
for x in t:T[x['file'],x['round']][x['layout'],x['arm']]=x
def d(f,a,b='base',ls=L,rs=None,key=lambda x:x['api_ms']):
    n=1+max(r for g,r in T if g==f)
    return [S.mean(key(T[f,r][l,a])-key(T[f,r][l,b]) for l in ls) for r in (rs if rs is not None else range(n))]
fm=lambda q:'%.2f [%.2f, %.2f]'%q
for a in A[1:]:
    print('=====',a)
    v=d('x4',a);
    print('mean',fm(ci(v)),'median %.2f'%S.median(v),'trim10 %.2f'%S.mean(sorted(v)[13:-13]),'won rounds',sum(q<0 for q in v),'/129; min max',min(v),max(v))
    for l in L:
        w=d('x4',a,ls=[l]);print(l,fm(ci(w)),'median %.2f'%S.median(w),'won',sum(q<0 for q in w))
    for n,rs in(('first10',range(10)),('h1',range(65)),('h2',range(65,129)),('q1',range(32)),('q2',range(32,64)),('q3',range(64,96)),('q4',range(96,129)),('last10',range(119,129)),('even',range(0,129,2)),('odd',range(1,129,2))): print(n,fm(ci(d('x4',a,rs=rs))),end='; ')
    print()
    m=S.mean(range(129));sl=sum((r-m)*q for r,q in enumerate(v))/sum((r-m)**2 for r in range(129));print('drift ms over run %.2f'%(sl*128))
    print('lag1 autocorr',sum((v[i]-S.mean(v))*(v[i+1]-S.mean(v)) for i in range(128))/sum((q-S.mean(v))**2 for q in v))
    for p in range(3):
        g=[x['api_ms'] for x in t if x['file']=='x4' and x['arm']==a and x['pos']==p];b=[x['api_ms'] for x in t if x['file']=='x4' and x['arm']=='base' and x['pos']==p]
        print('pos',p,len(g),'%.2f vs %.2f diff %.2f'%(S.mean(g),S.mean(b),S.mean(g)-S.mean(b)),end='; ')
    print()
    # same-order splits: arm before / after base
    for nm,c in(('arm before base',1),('arm after base',0)):
        g=[T['x4',r][l,a]['api_ms']-T['x4',r][l,'base']['api_ms'] for r in range(129) for l in L if (T['x4',r][l,a]['i']<T['x4',r][l,'base']['i'])==bool(c)];print(nm,len(g),fm(ci(g)))
    for k in('user_us','sys_us'):
        print(k,'ms',fm(ci(d('x4',a,key=lambda x:x[k]/1e3))),end='; ')
    print('cpu total',fm(ci(d('x4',a,key=lambda x:(x['user_us']+x['sys_us'])/1e3))),'cpu/wall cores',fm(ci(d('x4',a,key=lambda x:(x['user_us']+x['sys_us'])/1e3/x['api_ms']))), 'faults',fm(ci(d('x4',a,key=lambda x:x['minflt']))),'others',fm(ci(d('x4',a,key=lambda x:x['others_busy']))))
print('== by predecessor (previous process) of x4 calls')
pp=collections.defaultdict(list)
for x in t:
    if x['file']=='x4': pp[x['arm'],x['prev']['file']+'/'+x['prev']['arm']].append(x['api_ms'])
for k in sorted(pp): print(k,len(pp[k]),round(S.mean(pp[k]),2),round(S.median(pp[k]),2))
print('== absolute')
for a in A:
    for l in L:
        g=[T['x4',r][l,a] for r in range(129)];q=[x['api_ms'] for x in g]
        print(a,l,'mean %.2f median %.2f min %.2f p10 %.2f p90 %.2f max %.2f sd %.2f'%(S.mean(q),S.median(q),min(q),sorted(q)[13],sorted(q)[-14],max(q),S.stdev(q)),'user %.0f sys %.0f'%(S.mean(x['user_us'] for x in g)/1e3,S.mean(x['sys_us'] for x in g)/1e3), 'h1 med %.2f h2 med %.2f'%(S.median(q[:65]),S.median(q[65:])))
print('others_busy by file: median, max, n>1');
for f in ['x4','x1','h06','text','random','records','runs','pattern','onebyte']:
    for a in A:
        g=[x['others_busy'] for x in t if x['file']==f and x['arm']==a];print(f,a,S.median(g),max(g),sum(q>1 for q in g),end=' | ')
    print()
for f in ['x4']:
    for th in(.1,.2):
        rs=[r for r in range(129) if all(x['others_busy']<th for x in T[f,r].values())]
        for a in A[1:]: print('quiet rounds <',th,len(rs),a,fm(ci(d(f,a,rs=rs))) if len(rs)>2 else '')
for ph in('check','warm','gate'):
    for a in A: print(ph,a,[x['api_ms'] for x in R if x['phase']==ph and x['file']=='x4' and x['arm']==a])
# controls: other files user time
print('== cpu change by file, frames & lazy %')
for f in ['x4','x1','h06','text','random','records','runs','pattern','onebyte']:
    for a in A[1:]:
        for k in('api_ms','user_us','sys_us'):
            print(f,a,k,'%.4f [%.4f, %.4f]'%tuple(math.exp(q) for q in ci([S.mean(math.log(max(1,T[f,r][l,a][k])/max(1,T[f,r][l,'base'][k])) for l in L) for r in range(1+max(r for g,r in T if g==f))])),end=' | ')
        print()
# guards sensitivity
for f in('records','onebyte'):
    lr=[S.mean(math.log(T[f,r][l,'frames']['api_ms']/T[f,r][l,'base']['api_ms']) for l in L) for r in range(24)]
    print(f,'median %.4f'%math.exp(S.median(lr)),'lost',sum(q>0 for q in lr),'h1 %.4f h2 %.4f'%(math.exp(S.mean(lr[:12])),math.exp(S.mean(lr[12:]))),'drop-one range',[round(math.exp(q),4) for q in (min(S.mean(lr[:i]+lr[i+1:]) for i in range(24)),max(S.mean(lr[:i]+lr[i+1:]) for i in range(24)))],
      'drop-one still loses',sum((lambda c:c[1]>0 and math.exp(c[0])>1.015)(ci(lr[:i]+lr[i+1:])) for i in range(24)),'/24', 'rounds',[round((math.exp(q)-1)*100,1) for q in lr])
    for p in range(3): print(' pos',p,{a:round(S.mean(x['api_ms'] for x in t if x['file']==f and x['arm']==a and x['pos']==p),4) for a in A},end='')
    print()
    # exact-ish two sided p
    for tq_ in [lr]:
        c=S.mean(tq_)/(S.stdev(tq_)/24**.5);print(' t=%.2f'%c)
