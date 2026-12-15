"""Paired VM transfers. A pair and its reverse order form one cluster."""
import random,subprocess,sys,time
from pathlib import Path
tmp=Path(sys.argv[1])
exe=tmp/sys.argv[2]
for copies,workers,reps in [(1,1,12),(4,2,16)]:
    order=["c0","c1"]
    for i in range(reps//2):
        pair=["0","1"]
        random.Random(21089+copies+i).shuffle(pair)
        order+=pair+pair[::-1]
    order+=["c1","c0"]
    cmd=["taskset","-c","0-1" if workers==1 else "0-2",str(exe),str(tmp/"wiki.bz2"),str(tmp/"actual"),str(copies),str(workers)]+order
    with open(f"results/{exe.name}_full{copies}.txt","x") as f:
        subprocess.run(cmd,stdout=f,check=True)

