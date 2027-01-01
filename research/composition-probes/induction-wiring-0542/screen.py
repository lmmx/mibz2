"""Serial fresh-process, paired wall and peak RSS screen with the release ledger driver."""
import json, os, random, subprocess, sys
from pathlib import Path

work, variant = Path(sys.argv[1]), sys.argv[2]
log = Path(variant+'.jsonl')
os.sched_setaffinity(0, {1,2,3,4})
plan = [(name, 'direct', 12) for name in ('wiki','h06')]
plan += [('x4','direct',6)]
plan += [(name,api,6) for name in ('wiki','h06') for api in ('whole','one','memory','stream')]
plan += [(name,'direct',4) for name in ('text','records','random','pattern','runs')]
expected = {'wiki':'7c8f9ec6cf35f47a','h06':'27d8fdfe8a3cb025'}
rng = random.Random(542)
# Rotate both layouts and execution order. Both members see the same input and driver mode.
jobs=[]
for round_id in range(12):
    cells=[(i,n,api) for i,(n,api,count) in enumerate(plan) if round_id < count]
    rng.shuffle(cells)
    for i,n,api in cells:
        for j in range(2):
            layout='DJ'[(i+round_id+j)%2]
            order=['base',variant]
            if (round_id+i+(layout=='J'))%2:
                order.reverse()
            for arm in order:
                jobs.append((round_id,n,api,layout,arm))

def run(round_id,n,api,layout,arm):
    binary = work/(arm+'-'+layout)/'driver'
    path = work/'data'/(n+'.bz2')
    size = 838800784 if n == 'x4' else Path(str(path)+'.out').stat().st_size
    mode = 'whole' if api=='direct' else api
    cmd = [binary, path, mode, '1' if mode=='one' else '4', '2', str(size)]
    if api == 'direct':
        cmd.append('4')
    # Two small JSON lines fit in the pipe. wait4 obtains this child's peak, not a cumulative max.
    with subprocess.Popen(cmd,stdout=subprocess.PIPE) as p:
        output = p.stdout.read()
        _, status, usage = os.wait4(p.pid,0)
        p.returncode = os.waitstatus_to_exitcode(status)
        assert p.returncode == 0, (cmd, p.returncode)
    calls = [json.loads(row) for row in output.splitlines()]
    assert len(calls)==2
    for c in calls:
        assert c['hash']==expected.setdefault(n,c['hash']), (cmd,c)
    return dict(pair=round_id,file=n,api=api,layout=layout,arm=arm,
                rss_kib=usage.ru_maxrss,utime=usage.ru_utime,stime=usage.ru_stime,
                faults=usage.ru_minflt,csw=usage.ru_nivcsw,calls=calls)

print(len(jobs),'processes',flush=True)
with log.open('x') as f:
    for i,job in enumerate(jobs):
        row=run(*job)
        print(json.dumps(row,separators=(',',':')),file=f,flush=True)
        if i%20==0:
            print(i,job,row['calls'][1]['ms'],flush=True)
