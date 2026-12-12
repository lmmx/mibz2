from pathlib import Path
import csv, hashlib, random, subprocess, sys
from collections import Counter
w, old, detail, data = map(Path,sys.argv[1:5])
wiki=data/'wiki.bz2'
gold=data/'gold'
assert hashlib.sha256(wiki.read_bytes()).hexdigest()=='82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915'
assert hashlib.sha256(gold.read_bytes()).hexdigest()=='3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf'
def execute(arm, route, verify=False):
    path = {'open':old/'open','tour':old/'tour','letter':w/'letter','audit':detail/'audit'}[arm]
    cmd=[path,'S',route,wiki]
    if verify:cmd.append(gold)
    p=subprocess.run(cmd,capture_output=True,text=True,timeout=200)
    if p.returncode:print(p.stdout[-500:],p.stderr[-500:],file=sys.stderr)
    p.check_returncode()
    v=p.stdout.strip().split('\t')
    assert v[:2]==['S',route] and v[5:8]==['838800784','1724','2207528678264994632']
    if arm!='audit': assert not p.stderr
    jobs=[]
    for line in p.stderr.splitlines():
        k,amount,words=line.split()
        assert k=='job'
        jobs.append((int(amount),int(words)))
    return [arm,*v[1:11]],jobs
def writer(out):
    return csv.writer(out,lineterminator='\n')
def go():
    rng=random.Random(322665)
    arms=['open','tour','letter']
    head='arm route ms ticks hwm bytes blocks fold workers lazy window'.split()
    routes=['w3','d10']
    states={}
    with open('verified.csv','w') as f:
        a=writer(f)
        a.writerow(head+['jobs','ticket_bytes','job_symbols','max_ticket'])
        for route in routes:
            for arm in arms+['audit']:
                r,jobs=execute(arm,route,True)
                if arm=='audit':
                    with open('tickets_'+route+'.csv','w') as g:
                        b=writer(g)
                        b.writerow(['bytes','words','count'])
                        b.writerows([*key,n] for key,n in sorted(Counter(jobs).items()))
                assert r[8:]==states.setdefault(route,r[8:])
                a.writerow(r+[len(jobs),sum(x for x,_ in jobs),sum(y for _,y in jobs),max([x for x,_ in jobs]+[0])])
                f.flush()
                print(route,arm,len(jobs),flush=True)
    with open('prices.csv','w') as f:
        a=writer(f)
        a.writerow(['trial','pos']+head)
        for route in routes:
            orders=[]
            for rep in range(4):
                order=rng.sample(arms,len(arms))
                orders.append(order)
                orders.append(order[::-1])
            rng.shuffle(orders)
            for j,order in enumerate(orders):
                for k,arm in enumerate(order):
                    r,_=execute(arm,route)
                    assert r[8:]==states[route]
                    a.writerow([j,k]+r)
                    f.flush()
                print(route,j,flush=True)
if __name__=='__main__':go()
