"""One VM rehearsal using the same real decoder image for every alternative."""
import sys,random,subprocess,time
from pathlib import Path

exe,work,tag,arms=sys.argv[1:5]
reps=int(sys.argv[5])
choices=list(map(int,arms.split(",")))
tmp=Path(work)
for copies,workers in [(1,1),(4,2)]:
    order=[]
    for t in range(reps//2):
        perm=choices.copy()
        random.Random(124579+118*t+copies).shuffle(perm)
        order+=perm+perm[::-1]
    extra=["c"+str(i) for i in choices]
    cmd=["taskset","-c","0-1" if copies==1 else "0-2",exe,str(tmp/"wiki.bz2"),str(tmp/"actual"),str(copies),str(workers)]
    cmd+=extra+list(map(str,order))+extra[::-1]
    out=Path("results")/f"{tag}_cell{copies}.txt"
    begin=time.monotonic()
    with out.open("x") as log:
        subprocess.run(cmd,stdout=log,check=True)
    print(out,time.monotonic()-begin,flush=True)

