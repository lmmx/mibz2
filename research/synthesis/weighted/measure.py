"""Run after build.sh and replay.sh. No formal timing inference."""
import bz2, csv, hashlib, pathlib, statistics, subprocess, sys
from collections import Counter
work, data = map(pathlib.Path,sys.argv[1:3])
corpus=data/'wiki.bz2'
assert hashlib.sha256(corpus.read_bytes()).hexdigest()=='82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915'
gold=bz2.decompress(corpus.read_bytes())
assert len(gold)==209700196
trial=sys.argv[3] if len(sys.argv)>3 else 'trial'
for arm in ('open',trial,'audit'):
    dest=work/'verified'
    r=subprocess.run([work/arm,corpus,'verify',dest],capture_output=True,check=True)
    assert dest.read_bytes()==gold
    if arm=='audit':
        rows=[int(x.split()[1]) for x in r.stderr.splitlines() if x.startswith(b'admit ')]
        extra=[x for x in r.stderr.splitlines() if not x.startswith(b'admit ')]
        assert all(x.startswith((b'level ',b'seams ')) for x in extra),extra
        if extra: (work/(trial+'.log')).write_bytes(b'\n'.join(extra)+b'\n')
        print('admit',len(rows),sum(rows),file=sys.stderr)
        expected=[int(r['n']) for r in csv.DictReader(open('../diagonal/projection.csv')) if int(r['n'])>=65536]
        print('unaccounted',Counter(expected)-Counter(rows),file=sys.stderr)
    else:
        assert not r.stderr,r.stderr
del gold
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['arm','round','workers','ms','bytes','sum'])
check=None
for w in (1,3,9):
    values=[]
    for j in range(4):
        times={}
        for arm in (('open',trial) if j%2 else (trial,'open')):
            r=subprocess.run([work/arm,corpus,str(w),'1'],check=True,capture_output=True,text=True)
            assert not r.stderr,r.stderr
            row=r.stdout.strip().split(',')
            if check is None: check=row[2:]
            assert row[2:]==check
            out.writerow([arm,j,*row])
            sys.stdout.flush()
            times[arm]=float(row[1])
        if j: values.append(times[trial]/times['open'])
    print('workers',w,'median paired ratio',statistics.median(values),file=sys.stderr)
