"""Diagnostic worker nanoseconds, including warmup in the raw data only."""
import collections, json, os, subprocess, sys
from pathlib import Path
from statistics import median

def measure(work):
    os.sched_setaffinity(0,{1,2,3,4})
    expected = {'wiki': '7c8f9ec6cf35f47a', 'h06': '27d8fdfe8a3cb025'}
    with open('clocks.jsonl','x') as f:
        for i in range(8):
            for n in ('wiki','h06'):
                for layout in ('DJ' if i%2 else 'JD'):
                    order=['base','IW']
                    if (i+(layout=='D')+(n=='wiki'))%2:
                        order.reverse()
                    for arm in order:
                        b = work/'clock'/(arm+'-'+layout)/'driver'
                        p=work/'data'/(n+'.bz2')
                        r = subprocess.run([b,p,'whole','4','2',str(Path(str(p)+'.out').stat().st_size),'4'],
                                           text=True,capture_output=True,check=True)
                        times=[json.loads(x) for x in r.stderr.splitlines()]
                        calls=[json.loads(x) for x in r.stdout.splitlines()]
                        assert len(times)==len(calls)==2
                        assert all(c['hash']==expected[n] for c in calls)
                        print(json.dumps([i,n,layout,arm,times,calls]),file=f,flush=True)

def report():
    data=collections.defaultdict(dict)
    for line in open('clocks.jsonl'):
        i,n,layout,arm,times,calls=json.loads(line)
        data[n,layout][i,arm]=times[1]
    print('file layout scope calls base_ms IW_ms ratio wins'.replace(' ','\t'))
    assert len(data)==4
    for (n,layout),values in sorted(data.items()):
        for j,label in enumerate(('arena','elimination','seal','wire','sum')):
            a,b,ratios=[],[],[]
            counts=set()
            for i in range(8):
                x,y=[values[i,arm] for arm in ('base','IW')]
                assert x[4:]==y[4:] and min(x[4:])>0
                def value(v):
                    return (sum(v[:4]) if j==4 else v[j])/1e6
                counts.add(x[j+4] if j<4 else '-')
                a.append(value(x))
                b.append(value(y))
                ratios.append(value(y)/value(x))
            print(n,layout,label,','.join(map(str,sorted(counts))),round(median(a),3),
                  round(median(b),3),round(median(ratios),5),sum(v<1 for v in ratios),sep='\t')

if __name__=='__main__':
    if len(sys.argv)>1:
        measure(Path(sys.argv[1]))
    report()
