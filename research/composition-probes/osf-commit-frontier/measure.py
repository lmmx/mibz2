"""Resident input through ordered consumption and reader destruction."""
import hashlib, os, random, subprocess as sp, sys
from pathlib import Path

d,w,ref,copies,rounds,seed,target,*arms = sys.argv[1:]
assert len(arms)>=2 and len(set(arms))==len(arms)
assert hashlib.sha256(Path(w).read_bytes()).hexdigest()=="82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
assert hashlib.sha256(Path(ref).read_bytes()).hexdigest()=="3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
env=dict(os.environ)
env.pop("GLIBC_TUNABLES",None)
rng=random.Random(int(seed))
children={}
try:
    expected=None
    for a in arms:
        cmd=["taskset","-c","0-3",Path(d)/a/"read",w,ref,copies]
        verified=sp.check_output(cmd,text=True,stdin=sp.DEVNULL,env=env).split()
        assert len(verified)==3 and verified[0]=="ok"
        assert expected is None or verified==expected
        expected=verified
        cmd[-2]="-"
        children[a]=sp.Popen(cmd,text=True,env=env,stdin=sp.PIPE,stdout=sp.PIPE)
        assert children[a].stdout.readline().split()==expected
    with Path(target).open("x") as f:
        for i in range(int(rounds)+1):
            order=arms[:]
            rng.shuffle(order)
            for a in order:
                c=children[a]
                print(a,file=c.stdin,flush=True)
                row=c.stdout.readline().split()
                assert len(row)==9 and row[0]==a and row[2:4]==expected[1:]
                if i: print(*row,file=f,flush=True)
finally:
    for c in children.values():
        c.stdin.close()
        assert c.wait()==0
