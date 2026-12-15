"""Use the whole four-core allocation. Fixed code, test worker count and decoder separately."""
import subprocess, sys,random
from pathlib import Path
tmp=Path(sys.argv[1])
exe=tmp/sys.argv[2]
for workers,reps in [(4,16),(3,12)]:
    order=["c1","c0"]
    for i in range(reps//2):
        pair=["1","0"]
        random.Random(312310+workers*911+i).shuffle(pair)
        order+=pair+pair[::-1]
    order+=["c0","c1"]
    cmd=["taskset","-c","0-3",str(exe),str(tmp/"wiki.bz2"),str(tmp/"actual"),"4",str(workers)]+order
    with open(f"results/{exe.name}_cpu{workers}.txt","x") as f:
        subprocess.run(cmd,stdout=f,check=True)

