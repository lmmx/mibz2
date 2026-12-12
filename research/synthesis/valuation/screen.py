from pathlib import Path
import csv,hashlib,os,random,subprocess,sys
from collections import Counter
w,data=map(Path,sys.argv[1:3])
corpus=data/'wiki.bz2'
ref=data/'gold'
assert hashlib.sha256(corpus.read_bytes()).hexdigest()=='82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915'
assert hashlib.sha256(ref.read_bytes()).hexdigest()=='3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf'
arms='open tour edit zero order8 early'.split()
routes='w3 seq d10'.split()
head='arm route ms ticks hwm bytes blocks fold workers lazy window'.split()
def run(a,r,check=False):
    prog='later' if a in ['zero','order8'] else a
    argv=[w/prog,'S',r,corpus]+([ref] if check else [])
    env=os.environ.copy()
    env['MIBZ_PROGRAM']=str(w/('order8.bin' if a=='order8' else 'raw.bin'))
    p=subprocess.run(argv,env=env,capture_output=True,text=True,timeout=240)
    if p.returncode:
        print(a,r,p.stderr[-1500:],file=sys.stderr)
        p.check_returncode()
    row=p.stdout.strip().split('\t')
    assert not p.stderr and row[:2]==['S',r]
    assert row[5:8]==['838800784','1724','2207528678264994632']
    return [a,*row[1:11]]
states={}
with open('check.csv','w') as f:
    table=csv.writer(f,lineterminator='\n')
    table.writerow(head)
    for route in routes:
        for arm in arms:
            row=run(arm,route,True)
            assert states.setdefault(route,row[8:])==row[8:]
            table.writerow(row);f.flush()
        print('checked',route,flush=True)
rng=random.Random(710254)
with open('times.csv','w') as f:
    table=csv.writer(f,lineterminator='\n')
    table.writerow(['trial','pos']+head)
    for route in routes:
        tests=[]
        for _ in range(2):
            v=arms.copy();rng.shuffle(v)
            tests.extend([[v[(a+b)%6] for a in (0,1,5,2,4,3)] for b in range(6)])
        rng.shuffle(tests)
        assert all(a==2 for a in Counter((j,a) for test in tests for j,a in enumerate(test)).values())
        links=Counter((a,b) for test in tests for a,b in zip(test,test[1:]))
        assert len(links)==30 and set(links.values())=={2}
        for trial,test in enumerate(tests,1):
            for pos,arm in enumerate(test):
                row=run(arm,route)
                assert row[8:]==states[route]
                table.writerow([trial,pos]+row);f.flush()
            print(route,trial,flush=True)
