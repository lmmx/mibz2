"""Paid observation after the archive builds. Run from this directory."""
import csv, hashlib, pathlib, statistics, subprocess, sys
from collections import Counter
from random import Random
work,data=map(pathlib.Path,sys.argv[1:3])
arms=sys.argv[3:]
assert arms[0]=='open' and len(arms)>1
corpus=data/'wiki.bz2'
assert hashlib.sha256(corpus.read_bytes()).hexdigest()=='82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915'
gold=subprocess.check_output(['bzip2','-dc',str(corpus)])
assert len(gold)==209700196
for arm in arms+['audit']:
    dest=work/'verified'
    r=subprocess.run([work/arm,corpus,'verify',dest],capture_output=True,check=True)
    assert dest.read_bytes()==gold
    if arm=='audit':
        rows=[]
        admits=[]
        for line in r.stderr.splitlines():
            kind,*items=line.split()
            assert kind in [b'level',b'admit',b'seams']
            if kind==b'level': rows.append(tuple(map(int,items)))
            if kind==b'admit': admits.append(int(items[0]))
        expected=[int(x['n']) for x in csv.DictReader(open('../diagonal/projection.csv')) if int(x['n'])>=65536]
        assert Counter(admits)==Counter(expected) and len(rows)==233
        with open(work/(arms[-1]+'.csv'),'w') as f:
            receipt=csv.writer(f,lineterminator='\n')
            receipt.writerow('bytes retained tiles slots literal holes0 holes1_2 holes3_4 holes5_8 holes9_16 holes17_up'.split())
            receipt.writerows(sorted(rows))
        print('audit',len(rows),list(map(sum,zip(*rows))),file=sys.stderr)
    else:
        assert not r.stderr,r.stderr
del gold
rng=Random(1729)
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['arm','round','workers','ms','bytes','sum'])
check=None
for w in (3,1,9):
    values={x:[] for x in arms}
    order=list(arms)
    rng.shuffle(order)
    rounds=6
    for j in range(rounds+1):
        if j==1: rng.shuffle(order)
        if j==1+len(arms): order.reverse()
        order=order[1:]+order[:1]
        times={}
        for arm in order:
            r=subprocess.run([work/arm,corpus,str(w),'1'],check=True,capture_output=True,text=True)
            assert not r.stderr,r.stderr
            row=r.stdout.strip().split(',')
            if check is None: check=row[2:]
            assert row[2:]==check
            out.writerow([arm,j,*row])
            sys.stdout.flush()
            times[arm]=float(row[1])
        if j:
            for arm in arms: values[arm].append(times[arm]/times['open'])
    for name in arms[1:]:
        print('workers',w,name,'median paired ratio',statistics.median(values[name]),file=sys.stderr)
