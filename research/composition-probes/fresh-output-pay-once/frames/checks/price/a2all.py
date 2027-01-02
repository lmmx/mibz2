import json,collections,statistics as T,glob
f,=glob.glob('/tmp/claude-0/s/453378708451/scratchpad/ev2/ten-worker-traffic/*/counts.jsonl')
P=collections.defaultdict(dict)
for l in open(f):
    r=json.loads(l)
    if 'call_ms' in r and r.get('arm'): P[(r['phase'],r.get('corpus'),r['build'],r['threads'],r['arm'])][(r.get('group'),r['round'])]=r
def ci(v):
    m=T.mean(v);h=2.05*T.stdev(v)/len(v)**.5; return '%.2f [%.2f,%.2f]'%(m,m-h,m+h)
for k in sorted(P,key=str):
    if k[4]=='A2':
        b=P[k[:4]+('base',)]; j=[i for i in P[k] if i in b]
        if len(j)>2:
            print(k[:4],len(j),'base ms %.2f flt %.0f'%(T.mean(b[i]['call_ms'] for i in j),T.mean(b[i]['minflt'] for i in j)),*(f'{q}: '+ci([(P[k][i][q]-b[i][q])/s for i in j]) for q,s in (('call_ms',1),('minflt',1),('sys_us',1e3),('user_us',1e3))))
b={a:P[('time','x4','default',10,a)] for a in ('base','v0.5.38')}
# regression of wall on the fault difference
for bd in ('default','jcc32'):
    x=P[('time','x4',bd,10,'base')];y=P[('time','x4',bd,10,'A2')]
    dx=[y[i]['minflt']-x[i]['minflt'] for i in x if i in y];dy=[y[i]['call_ms']-x[i]['call_ms'] for i in x if i in y]
    mx,my=T.mean(dx),T.mean(dy);sxx=sum((a-mx)**2 for a in dx);s=sum((a-mx)*(b-my) for a,b in zip(dx,dy))/sxx
    se=(sum((b-my-s*(a-mx))**2 for a,b in zip(dx,dy))/(len(dx)-2)/sxx)**.5
    print(bd,'slope us/page %.3f +- %.3f'%(s*1e3,se*1e3),'intercept %.2f'%(my-s*mx),'sd diff wall',T.stdev(dy),'layouts base',T.mean(v['call_ms'] for v in x.values()))
