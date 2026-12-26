import json,statistics as T,math
R=[json.loads(l) for l in open('ev/run-20261226T191212Z/counts.jsonl')]
def pair(ph,b,c,t,f,g=None,a='A2',z='base'):
    d={}
    for r in R:
        if r['phase']==ph and r.get('build')==b and r.get('corpus')==c and r.get('threads')==t and r.get('group')==g and 'call_ms' in r: d.setdefault(r['round'],{})[r['arm']]=f(r)
    v=[x[a]-x[z] for x in d.values() if a in x and z in x]; b0=T.median(x[z] for x in d.values() if z in x)
    return len(v),b0,T.mean(v),1.98*T.stdev(v)/math.sqrt(len(v)),T.stdev(v)
for b in('default','jcc32'):
    for f in('call_ms','minflt','user_us','sys_us','maxrss_kb'): print(b,'x4',f,pair('time',b,'x4',10,lambda r:r[f]))
for c in('x1','text','distinct','random','records','runs','pattern'):
    print(c,'wall',pair('time','default',c,10,lambda r:r['call_ms']),'flt',pair('time','default',c,10,lambda r:r['minflt'])[1:4])
def q(i): 
    def f(r):
        import re
        x=[l for l in r['perf_lines'] if 'uncore_imc' in l][i].split(','); return float(x[0])*({'MiB':1.048576}.get(x[1],1))
    return f
for i in(0,1): print('imc',i,pair('imc','default','x4',10,q(i)))
fl=[r['minflt'] for r in R if r['phase']=='time' and r['arm']=='base' and r['corpus']=='x4' and r['threads']==10]
print('flt range',min(fl),T.median(fl),max(fl), 'out pages',838800784/4096)
print([r['perf_lines'] for r in R if r['phase']=='imc'][0])
