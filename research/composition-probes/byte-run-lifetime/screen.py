"""One fresh process for each (round, layout, input, worker request, arm)."""
from pathlib import Path
import argparse,csv,hashlib,os,resource,subprocess as sp,sys,time
p=argparse.ArgumentParser()
p.add_argument("work",type=Path)
p.add_argument("dest",type=Path)
p.add_argument("suite",choices=["primary","parallel","breadth","mix","limit","high"])
args=p.parse_args()
work=args.work.resolve()
arms=['base','reader','S','F']
first=['D','J']
corpora=['text','random','r4','r20','r255','giant']
def cells():
    if args.suite=='primary':
        yield ['wiki'],0,arms,12,4,0
    if args.suite=='parallel':
        for w in [1,2,3,4]:
            yield ['wiki'],w,['base','S'],5,3,0
    if args.suite=='high':
        for w in [10,20]:
            yield ['wiki'],w,['base','S'],3,3,0
    if args.suite=='breadth':
        for name in corpora:
            for w in [0,2,3,4]:
                yield [name],w,arms if not w else ['base','S'],3,3,0
    if args.suite=='mix':
        for w in [0,4]:
            for names in [['wiki','reverse','wiki','reverse'],['half','wiki','r20','random','reverse','half']]:
                yield names,w,arms if not w else ['base','S'],3,len(names),0
    if args.suite=='limit':
        for w,cap in [(0,272),(2,640),(4,768),(10,1536)]:
            for names in [['wiki'],['half','wiki','half']]:
                yield names,w,(['base','S','F'] if not w else ['base','S']),1,3,cap
def run(names,workers,mode,layout,n,cap):
    exe=work/(('base' if mode in ['base','reader'] else 'reuse')+layout+'.bin')
    data=[work/'data'/(s+'.bz2') for s in names]
    cpus=[2,3,1,4][:max(1,workers)]
    def setup():
        os.sched_setaffinity(0,cpus)
        resource.setrlimit(resource.RLIMIT_CORE,(0,0))
        if cap:
            resource.setrlimit(resource.RLIMIT_AS,(cap<<20,cap<<20))
    cmd=[str(exe),mode,str(workers),str(n),*map(str,data)]
    t=time.monotonic_ns()
    child=sp.Popen(cmd,preexec_fn=setup,stdout=sp.PIPE,stderr=sp.PIPE,text=True)
    # The harness prints at most six short rows, stderr is empty on success.
    stdout=child.stdout.read()
    stderr=child.stderr.read()
    _,status,r=os.wait4(child.pid,0)
    duration=time.monotonic_ns()-t
    child.returncode=os.waitstatus_to_exitcode(status)
    if child.returncode:
        print(cmd,cap,child.returncode,stderr,file=sys.stderr,flush=True)
    rows=list(csv.reader(stdout.splitlines()))
    assert len(rows)==n or child.returncode
    return (child.returncode,r.ru_maxrss,r.ru_minflt,r.ru_majflt,round(r.ru_utime*1e6),round(r.ru_stime*1e6),duration),rows
with args.dest.open('x') as f:
    wr=csv.writer(f,lineterminator='\n')
    wr.writerow('sequence,workers,limit_MiB,layout,pair,order,arm,rc,rss_KiB,minor,major,user_us,sys_us,process_ns,call,ns,free_ns,length,capacity,previous,same_ptr,hash'.split(','))
    hashes={}
    for names,w,modes,pairs,n,cap in cells():
        seq='+'.join(names)
        for i in range(pairs):
            for l in first[::1 if i%2==0 else -1]:
                j=(i+(l=='J'))%len(modes)
                order=modes[j:]+modes[:j]
                for pos,m in enumerate(order):
                    proc,rows=run(names,w,m,l,n,cap)
                    for row in rows:
                        name=names[int(row[0])%len(names)]
                        val=(row[3],row[-1])
                        assert val==hashes.setdefault(name,val)
                        assert int(row[3])==(work/'data'/(name+'.raw')).stat().st_size
                    for row in rows or [['']*8]:
                        wr.writerow([seq,w,cap,l,i,pos,m,*proc,*row])
                    f.flush()
                    if not cap: assert proc[0]==0
            print(seq,w,cap,i,flush=True)
