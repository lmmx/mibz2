"""Fixed four CPUs. Reverse both worker order and arm order inside a pair of rounds."""
from pathlib import Path
import random,subprocess,sys
exe=Path(sys.argv[1])/"paid"
tmp=exe.parent
rng=random.Random(932175)
for block in range(8):
    workers=[3,4]
    ids=["0","1"]
    rng.shuffle(workers)
    rng.shuffle(ids)
    for side in range(2):
        for w in workers:
            extra=["c0","c1"] if block==0 and side==0 else []
            after=["c1","c0"] if block==7 and side==1 else []
            cmd=["taskset","-c","0-3",str(exe),str(tmp/"wiki.bz2"),str(tmp/"actual"),"4",str(w)]+extra+ids+after
            subprocess.run(cmd,check=True)
        workers.reverse()
        ids.reverse()

