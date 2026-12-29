"""Per-process warmed direct whole file calls. Paired balanced rotations, validate all bytes."""
import hashlib, random, subprocess, sys
from pathlib import Path
w, name, workers, arms = Path(sys.argv[1]), sys.argv[2], int(sys.argv[3]), sys.argv[4:]
assert len(set(arms)) == len(arms)
paths = {'wikidata':'corpora/wikidata.bz2','h06':'target/cfe-join/in/h06.bz2'}
raw = w/'raw'/name
data = Path(paths[name])
def sha(p):
    return hashlib.file_digest(p.open('rb'),'sha256').hexdigest()
pins = next(line.split() for line in (w/'results/corpora.txt').read_text().splitlines() if line.startswith(name+' '))
assert sha(data) == pins[2] and sha(raw)==pins[4]
children={}
try:
    for a in arms:
        exe=w/'bin'/('vm-'+a)
        print(a,sha(exe),file=sys.stderr,flush=True)
        p=subprocess.Popen([exe,data,raw], stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
        children[a]=p
        assert p.stdout.readline().strip()=='ready'
    print('set\tworkers\tround\tposition\tarm\tns',flush=True)
    rng=random.Random(0xCFE)
    base=list(arms)
    rng.shuffle(base)
    for i in range(-1, 4*len(base)):
        k=(i//2)%len(base)
        order=base[k:]+base[:k]
        if i%2: order.reverse()
        for j,a in enumerate(order):
            p=children[a]
            print(workers,file=p.stdin,flush=True)
            ns=int(p.stdout.readline())
            print(name,workers,i,j,a,ns,sep='\t',flush=True)
finally:
    for p in children.values():
        p.stdin.close()
    codes=[p.wait() for p in children.values()]
    assert not any(codes), codes
