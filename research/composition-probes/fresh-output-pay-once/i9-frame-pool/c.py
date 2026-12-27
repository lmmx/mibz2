import json,sys,math,statistics as S,collections
sys.path.insert(0,sys.argv[2])
import plan
R=[json.loads(l) for l in open(sys.argv[1]+'/runs.jsonl')]
D=R[1:-1]
print('wrong digest or size',sum((x['output_bytes'],x['hash'])!=plan.FILES[x['file']][:2] for x in D),'of',len(D))
t=[x for x in D if x['phase']=='time']
print('timed order as plan.visits', [(x['round'],x['file'],x['layout'],x['arm']) for x in t]==list(plan.visits()))
T=collections.defaultdict(dict)
for x in t:T[x['file'],x['round']][x['layout'],x['arm']]=x['api_ms']
for a in('frames','lazy-pages'):
    m=[S.mean(math.log(T[f,r][l,a]/T[f,r][l,'base']) for l in plan.LAYOUTS for f in plan.OTHER_GUARDS) for r in range(24)]
    h=2.0687*S.stdev(m)/24**.5;print(a,'six small guards averaged',[round(math.exp(q),4) for q in(S.mean(m),S.mean(m)-h,S.mean(m)+h)])
