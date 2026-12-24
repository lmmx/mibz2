import subprocess,sys,statistics as st,random
f,copies,thr,mode,rounds=sys.argv[1:6]; reps=sys.argv[6] if len(sys.argv)>6 else '3'
A,B=(sys.argv[7].split(',') if len(sys.argv)>7 else ('base','head'));R={A:[],B:[]}
def run(t): return [list(map(float,l.split())) for l in subprocess.run([f'/tmp/w/t_{t}/release/h_{t}',f,copies,thr,reps,mode],capture_output=True,text=True,check=True).stdout.splitlines()]
for r in range(int(rounds)):
    o=[A,B]; 
    if r%2:o.reverse()
    for t in o:
        x=run(t); R[t].append([st.median(c) for c in zip(*x)])
print(f.split('/')[-1],copies,'t'+thr,mode, 'bytes equal',{x[3] for x in R[A]}=={x[3] for x in R[B]})
for i,n in enumerate(['wall','scan_cpu','first_byte']):
    ra=[h[i]/b[i] for b,h in zip(R[A],R[B])]; ra.sort()
    bs=sorted(st.median(random.choices(ra,k=len(ra))) for _ in range(2000))
    print(f"  {n:10} base {st.median(b[i] for b in R[A]):8.2f} head {st.median(b[i] for b in R[B]):8.2f} ratio {st.median(ra):.4f} [{bs[50]:.4f},{bs[1949]:.4f}]")
