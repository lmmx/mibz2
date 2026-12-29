"""VM diagnostic. Fresh process, balanced orders, one timed call per process."""
import argparse, hashlib, json, os, random, subprocess, sys
from pathlib import Path
def output(record):
    print(json.dumps(record,separators=(',',':')),flush=True)
def call(exe, inp, copies, workers, ref='-'):
    cmd=[str(x) for x in (exe,inp,ref,copies,workers,1)]
    p=subprocess.Popen(cmd,stdout=subprocess.PIPE)
    pid,status,r=os.wait4(p.pid,0)
    p.returncode=os.waitstatus_to_exitcode(status)
    line=p.stdout.read().decode('utf8').strip()
    p.stdout.close()
    assert pid==p.pid and not p.returncode and line.startswith('ok '),(cmd,status,line)
    ok,round_,used,ns,size,digest=line.split()
    return dict(used=int(used),ns=int(ns),size=int(size),digest=digest,
                minor=r.ru_minflt,major=r.ru_majflt,rss=r.ru_maxrss,usr=r.ru_utime,sys=r.ru_stime,
                voluntary=r.ru_nvcsw,involuntary=r.ru_nivcsw)
def orders(arms,n,seed):
    rng=random.Random(seed)
    if n%len(arms)==0:
        blocks=[]
        for i in range(n//len(arms)):
            row=arms[:]
            rng.shuffle(row)
            for j in range(len(arms)):
                blocks.append(row[j:]+row[:j])
        rng.shuffle(blocks)
    else:
        assert n%2==0
        blocks=[]
        for i in range(n//2):
            row=arms[:]
            rng.shuffle(row)
            blocks.extend([row,row[::-1]])
        rng.shuffle(blocks)
    return blocks
def run(w,arms,n,seed,workers,corpus,copies,tag):
    inp=w/(corpus+'.bz2')
    want=w/(corpus+'.ref')
    exe={a:w/(a+'-'+tag) for a in arms}
    order=orders(arms,n,seed)
    output(dict(kind='init',arms=arms,rounds=n,seed=seed,workers=workers,corpus=corpus,copies=copies,
                layout=tag,order=order,cpu=sorted(os.sched_getaffinity(0)),
                source=hashlib.sha256(inp.read_bytes()).hexdigest(),
                oracle=hashlib.sha256(want.read_bytes()).hexdigest(),
                exe={a:hashlib.sha256(p.read_bytes()).hexdigest() for a,p in exe.items()}))
    expected=None
    for i,row in enumerate([arms]+order,-1):
        for pos,a in enumerate(row):
            r=call(exe[a],inp,copies,workers,want if i<0 else '-')
            output(dict(kind='check' if i<0 else 'time',round=i,pos=pos,arm=a,**r))
            signature=r['used'],r['size'],r['digest']
            if expected is None: expected=signature
            assert r['used']>0 and signature==expected and r['size']==want.stat().st_size*copies
if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('workspace',type=Path)
    p.add_argument('corpus')
    p.add_argument('copies',type=int)
    p.add_argument('rounds',type=int)
    p.add_argument('arms',nargs='+')
    p.add_argument('--seed',type=int,default=291223)
    p.add_argument('--workers',type=int,default=4)
    p.add_argument('--tag',default='direct')
    a=p.parse_args()
    run(a.workspace,a.arms,a.rounds,a.seed,a.workers,a.corpus,a.copies,a.tag)
