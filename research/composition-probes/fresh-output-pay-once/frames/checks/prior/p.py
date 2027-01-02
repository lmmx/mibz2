import json,statistics as T,math
exec(open('i9.py').read().split("for b in('default'")[0])
# spread of A2 pairs, half-width by rounds, power for fp's shares
for b in('default','jcc32'):
    n,b0,m,h,sd=pair('time',b,'x4',10,lambda r:r['call_ms'])
    for N in(24,48,96,128,192): print(b,N,'half-width ms %.2f'%(1.98*sd/math.sqrt(N)),'MDE 80%% ms %.2f'%(2.8*sd/math.sqrt(N)))
def call(r): return r['call_ms']
v=[r['call_ms'] for r in R if r['phase']=='time']; print('calls',len(R),'sum call s %.0f'%(sum(r.get('call_ms',0) for r in R)/1e3))
for a in('base','A2'):
    for q0 in('minflt','sys_us'):
        x=[r[q0] for r in R if r['phase']=='time' and r['arm']==a and r['corpus']=='x4' and r['threads']==10 and r['build']=='default'];print(a,q0,T.median(x))
