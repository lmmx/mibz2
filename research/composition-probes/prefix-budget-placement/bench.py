"""Fresh result in a fresh process. Exact output check also precedes all timing."""
from pathlib import Path
import bz2, hashlib, os, random, subprocess as sp, sys

EXPECTED={
"wikidata":("82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",209700196,2558653476143091301),
"text":("ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed",7937675,3777856106961498984),
"text-x8":("7525a06520fb1751073221249067a61d39731ff3200b31445a137cfbb4942de5",63501400,8102099357862478718),
"random":("69a37c69ea1a77c38127de16424fd6e779b42e264dd964a011141d1505695198",2000000,3673992229501477473),
}

def run(binary, path, result, workers, rounds, seed, arms):
    digest,size,fold=EXPECTED[path.name]
    assert len(arms)==len(set(arms)) and len(arms)>1
    assert hashlib.sha256(path.read_bytes()).hexdigest()==digest
    env=dict(os.environ)
    env.pop("GLIBC_TUNABLES",None)
    env.pop("MALLOC_ARENA_MAX",None)
    cmds={a:["taskset","-c","0-3",binary,a,path,str(workers)] for a in arms}
    reference=bz2.decompress(path.read_bytes())
    assert len(reference)==size
    for a,cmd in cmds.items():
        v=sp.run(cmd+["write"],env=env,check=True,capture_output=True,timeout=120)
        assert v.stdout==reference,(path.name,a)
        assert ("width=0 " in v.stderr.decode())==(a=="shipped"),v.stderr
        del v
    del reference
    r=random.Random(seed)
    with result.open("x") as f:
        for i in range(rounds+1):
            order=list(arms)
            r.shuffle(order)
            for arm in order:
                row=sp.check_output(cmds[arm],env=env,text=True,input=str(i)+"\n",timeout=120).split()
                assert len(row)==14 and row[1]==arm and int(row[0])==i
                assert (int(row[6]),int(row[7]))==(size,fold)
                assert (int(row[2])==0)==(arm=="shipped")
                assert int(row[3])<=int(row[4])<=int(row[5])
                if i:print(*row,file=f,flush=True)
    print(path.name,rounds,"full rounds, every fold and dispatch valid",flush=True)

if __name__=="__main__":
    _,binary,root,out,workers,rounds,seed,*arms=sys.argv
    for i,name in enumerate(EXPECTED):
        run(Path(binary),Path(root)/name,Path(out+"-"+name+".log"),int(workers),int(rounds),int(seed)+i,arms)
