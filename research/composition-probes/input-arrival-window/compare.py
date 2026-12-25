import subprocess,sys,re,random,resource,os,statistics as s
f,t,n=sys.argv[1],sys.argv[2],int(sys.argv[3]); arms=sys.argv[4:]
R={a:[] for a in arms}
for i in range(n):
    for a in (arms if i%2==0 else arms[::-1]):
        o=subprocess.run(['/usr/bin/env','python3','-c','''import os,sys
p=os.spawnvp(os.P_NOWAIT,sys.argv[1],sys.argv[1:]);_,st,ru=os.wait4(p,0)
print("rss",ru.ru_maxrss/1024,"cpu",(ru.ru_utime+ru.ru_stime)*1e3,"st",st)''',a,f,*t.split(',')],capture_output=True,text=True).stdout
        d={k:float(v) for k,v in re.findall(r'(wall|first|rss|cpu|st|bytes) ([\d.]+)',o)}
        assert d['st']==0,o
        R[a].append(d|{'sum':o.split('sum ')[1][:16]})
assert len({(x['sum'],x['bytes']) for a in arms for x in R[a]})==1
b=arms[0]; random.seed(1)
for a in arms:
    line=a.split('/')[-1].ljust(8)+' '.join(f"{k} {s.median(x[k] for x in R[a]):.2f}" for k in('wall','first','cpu','rss'))
    if a!=b:
        r=[x['wall']/y['wall'] for x,y in zip(R[a],R[b])]
        q=sorted(s.median(random.choices(r,k=n)) for _ in range(4000)); line+=f"  wall ratio {s.median(r):.4f} [{q[100]:.4f}, {q[3899]:.4f}]"
    print(line)
