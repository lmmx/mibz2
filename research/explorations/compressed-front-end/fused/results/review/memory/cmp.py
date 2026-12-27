"""cmp.py WORKERS RUNS OVERLAP FILE.. : stock, again and final in turn, a process each; medians and highest, against stock"""
import subprocess,sys,os
from statistics import median as m
B='/home/user/mibz2/target/cfe-fused/review/memory/w/bin/'
w,runs,ov,fs=sys.argv[1],int(sys.argv[2]),sys.argv[3],sys.argv[4:]
env={**os.environ,'OVERLAP':ov}; g={}
N=os.environ.get('NAMES','stock again final').split()
for r in range(runs):
    for n in N[r%len(N):]+N[:r%len(N)]:
        o=subprocess.run([B+'peaks-'+n,w,'1',*fs],env=env,capture_output=True,text=True,check=True).stdout.split('\n')[:-1]
        for f,l in zip(fs,o): g.setdefault((f,n),[]).append(int(l.split()[-1]))
for f in fs:
    s=g[f,N[0]]; print(f"w={w} ov={ov} {os.path.basename(f)}: {N[0]} median {m(s):.0f} highest {max(s)};",'; '.join(f"{n} {100*m(g[f,n])/m(s)-100:+.2f}% / {100*max(g[f,n])/max(s)-100:+.2f}% ({m(g[f,n]):.0f} / {max(g[f,n])})" for n in N[1:]),flush=True)
