"""rss.py WORKERS RUNS FILE.. : the peak resident set (kB) of a process that decodes the file once; medians, highest"""
import os,sys
from statistics import median as m
B='/home/user/mibz2/target/cfe-fused/review/memory/w/bin/'
w,runs,fs=sys.argv[1],int(sys.argv[2]),sys.argv[3:]
def once(n,f):
    import subprocess
    return int(subprocess.run([B+'rss',B+'peaks-'+n,w,'1',f],capture_output=True,text=True,check=True).stdout.split()[0])
def old(n,f):
    pid=os.fork()
    if pid==0:
        fd=os.open('/dev/null',os.O_WRONLY); os.dup2(fd,1); os.execv(B+'peaks-'+n,['peaks-'+n,w,'1',f])
    _,st,ru=os.wait4(pid,0); assert st==0; return ru.ru_maxrss
for f in fs:
    g={n:[] for n in ('stock','again','final')}
    for r in range(runs):
        for n in g: g[n].append(once(n,f))
    s=g['stock']; k=os.path.getsize(f)//1024
    print(f"w={w} {os.path.basename(f)[:40]}: stock {m(s):.0f}/{max(s)};",'; '.join(f"{n} {m(g[n]):.0f}/{max(g[n])} {100*m(g[n])/m(s)-100:+.1f}%/{100*max(g[n])/max(s)-100:+.1f}%" for n in ('again','final')),f'(input {k})',flush=True)
