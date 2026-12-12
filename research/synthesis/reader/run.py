import sys,os,hashlib,csv,random,subprocess
from pathlib import Path
from collections import Counter
w,data=map(Path,sys.argv[1:])
corpus=data/'wiki.bz2'
ref=data/'gold'
assert hashlib.sha256(corpus.read_bytes()).hexdigest()=='82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915'
assert hashlib.sha256(ref.read_bytes()).hexdigest()=='3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf'
arms='open tour flat edit joined'.split()
routes=['w3','seq','d10']
head='arm route ms ticks hwm bytes blocks fold workers lazy window'.split()
def execute(arm,route,test=False,verify=False):
    argv=[w/(arm+('_test' if test else '')),'S',route,corpus]
    if verify: argv.append(ref)
    p=subprocess.run(argv,timeout=180,capture_output=True,text=True)
    if p.returncode:
        print(arm,route,p.returncode,p.stdout[-500:],p.stderr[-1500:],file=sys.stderr)
        p.check_returncode()
    v=p.stdout.strip().split('\t')
    assert v[0:2]==['S',route] and v[5:8]==['838800784','1724','2207528678264994632']
    counts=Counter()
    if not test:assert not p.stderr
    for line in p.stderr.splitlines():
        name,*fields=line.split()
        assert name in ['admit','tour','seams','width'],line
        counts[name]+=1
        if name=='tour':
            counts['visits']+=int(fields[1])
            counts['capacity']=max(int(fields[3]),counts['capacity'])
        elif name=='width':counts['failed']+=int(fields[-1])
    return [arm,*v[1:11]],counts
with open('check.csv','w') as g:
    writer=csv.writer(g,lineterminator='\n')
    extra='tour visits capacity seams width failed'.split()
    writer.writerow(head+extra)
    states={}
    for route in routes:
        for arm in arms:
            r,_=execute(arm,route,verify=True)
            state=r[8:11]
            assert state==states.setdefault(route,state)
            c=Counter()
            if arm!='open':
                v,c=execute(arm,route,test=True,verify=True)
                assert v[5:11]==r[5:11] and c['failed']==0
                print(route,arm,state,c,flush=True)
                assert c['tour']==932 and c['visits']==106270324
                if arm in ('edit','joined'):assert c['seams']==932
                if arm in ('flat','joined'):assert c['width']==932
            writer.writerow(r+[c[k] for k in extra])
            g.flush()
rng=random.Random(123721)
with open('times.csv','w') as f:
    writer=csv.writer(f,lineterminator='\n')
    writer.writerow(['round','pos']+head)
    for route in routes:
        label=arms.copy()
        rng.shuffle(label)
        rows=[[label[(i+j)%5] for j in [0,1,4,2,3]] for i in range(5)]
        rows.extend([r[::-1] for r in rows])
        rng.shuffle(rows)
        assert all(z==2 for z in Counter((i,a) for r in rows for i,a in enumerate(r)).values())
        pairs=Counter((a,b) for r in rows for a,b in zip(r,r[1:]))
        assert len(pairs)==20 and all(z==2 for z in pairs.values())
        for trial,seq in enumerate(rows):
            for i,arm in enumerate(seq):
                r,_=execute(arm,route)
                assert r[8:11]==states[route]
                writer.writerow([trial+1,i]+r)
                f.flush()
            print('finished',route,trial+1,flush=True)
