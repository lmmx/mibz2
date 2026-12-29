"""Run the site's generator in a throwaway checkout with a cached ancestry predicate.
Same command-line arguments as docs/scripts/bench_history.py. No source edits.
The true indices of is-ancestor(tag, first_parent[i]) form a suffix. Check both
sides of the transition against Git before answering from that suffix.
"""
import functools
import subprocess
import sys
from pathlib import Path

sys.path.insert(0,str(Path('docs/scripts').resolve()))
import bench_history as b

original=subprocess.run
raw=b.release_positions
def efficient(log,order,entries,gaps):
    fp=[x[0] for x in reversed(log)]
    positions={c:i for i,c in enumerate(fp)}
    @functools.cache
    def boundary(sha):
        def isanc(i):
            p=original(['git','merge-base','--is-ancestor',sha,fp[i]])
            assert p.returncode in (0,1)
            return p.returncode==0
        l,r=0,len(fp)
        while l<r:
            m=(l+r)//2
            if isanc(m):r=m
            else:l=m+1
        assert (l==0 or not isanc(l-1)) and (l==len(fp) or isanc(l))
        print(sha,'first inclusion',fp[l] if l<len(fp) else '-',flush=True)
        return l
    def runner(args,*a,**kw):
        if args[3:5]==['merge-base','--is-ancestor'] and args[-1] in positions:
            rc=int(positions[args[-1]]<boundary(args[-2]))
            return subprocess.CompletedProcess(args,rc,b'',b'')
        return original(args,*a,**kw)
    try:
        subprocess.run=runner
        return raw(log,order,entries,gaps)
    finally:
        subprocess.run=original
b.release_positions=efficient
b.main()
