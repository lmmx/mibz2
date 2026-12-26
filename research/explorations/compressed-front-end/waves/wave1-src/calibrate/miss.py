import subprocess,re
P='/tmp/cfe/wave1/calibrate/'
T='/home/user/mibz2/target/cfe-traces/'
from concurrent.futures import ThreadPoolExecutor
def sim(f,*c):
    o=subprocess.run([P+'t-sim2/release/sim',f,'way=1','bind=1','share=4',*c],capture_output=True,text=True).stdout
    return {int(x.split()[0]):(int(x.split()[1]),int(x.split()[3]),int(x.split()[5])) for x in o.splitlines() if re.match(r'\s+\d+\s+\d+\s+\d+',x)}
fs=[('head',T+'head-73.t'),('old',T+'old-73.t')]+[(n,P+'runs/'+n+'.t') for n in 'rw-A rw-W1 rw-W4 rw-W4a rw-W4o rw-V6 st-A st-S1 st-D1 fx-A fx-G2000 rk-A rk-T rk-CMT ju-A ju-O1 ju-O2 ju-D4 ju-P0 ju-P'.split()]
with ThreadPoolExecutor(4) as ex:
    a=[ex.submit(sim,f) for _,f in fs]; b=[ex.submit(sim,f,'oracle=1') for _,f in fs]
for (n,_),x,y in zip(fs,a,b):
    x,y=x.result(),y.result()
    for k in ([1,2,3,5] if n in('head','old') else ['sum']):
        if k!='sum' and k not in x: continue
        ks=[k] if k!='sum' else [q for q in x if q<100]
        c=sum(x[q][0] for q in ks); s=sum(x[q][1] for q in ks); m=sum(x[q][2] for q in ks); o=sum(y[q][0] for q in ks)
        print(f'{n:9}{k!s:4} cycles {c:8} no-miss {o:8} slots/4 {s//4:8} misses {m:6}  a miss {(c-o)/m:5.1f} cycles; (cycles-slots/4)/miss {(c-s/4)/m:5.1f}')
