"""Disjoint fresh processes. Read Linux peak RSS after output verification."""
import os, sys, subprocess as sp, random
from pathlib import Path
root, data, raw, rounds, *arms=sys.argv[1:]
r=random.Random(54811)
for i in range(int(rounds)):
    r.shuffle(arms)
    for a in arms:
        lib,m=a.split(':')
        env=dict(os.environ)
        if '+' in lib:
            env['GLIBC_TUNABLES']='glibc.malloc.hugetlb=1'
        exe=Path(root)/lib.split('+')[0]/'owned'
        with sp.Popen([exe,data,raw,'4',m],env=env,stdin=sp.PIPE,stdout=sp.PIPE,text=True) as c:
            assert c.stdout.readline().strip()=='ok'
            print(m,file=c.stdin,flush=True)
            row=c.stdout.readline().split()
            assert len(row)==10 and row[0]==m
            stats=dict(s.split(':',1) for s in Path(f'/proc/{c.pid}/status').read_text().splitlines() if ':' in s)
            print(i,a,stats['VmHWM'].split()[0],stats['VmPeak'].split()[0],*row[1:],flush=True)
            c.stdin.close()
            assert c.wait()==0
