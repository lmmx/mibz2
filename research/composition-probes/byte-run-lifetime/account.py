"""Reconstruct the one-thread CPU account from the immutable i9 clock samples."""
import json, gzip, tarfile, hashlib, io, statistics, collections, sys
from pathlib import Path
blob=Path(sys.argv[1]).read_bytes()
assert hashlib.sha256(blob).hexdigest()=='d7f3b30861674324aad33cb296d0c9eaf9eb32ca60f84f00d017f104c820b032'
tar=tarfile.open(fileobj=io.BytesIO(blob))
def read(name):
    return tar.extractfile(next(m for m in tar if m.name.endswith('/'+name))).read()
def one(text):
    for line in text.splitlines():
        r=json.loads(line)
        if (r['mode'],r['release'],r['file'])==('one','v0.5.42','x1'):
            yield r
tot=collections.Counter()
duration=0
rows=[]
for r in one(gzip.decompress(read('samples.jsonl.gz'))):
    if r['pass']!='clock':continue
    assert not r['lost']
    for ev,call,tid,stage,kernel,period in r['cells']:
        assert ev=='cpu-clock'
        tot[stage,kernel]+=period/1e6
    duration+=sum(r['ms'])
    rows.append(r)
wall=statistics.median(ms for row in one(read('walls.jsonl')) for ms in row['ms'])
print('clock rounds',len(rows),'sampled ms',duration,'median clean wall',wall)
print('ms CPU',sum(tot.values())*wall/duration)
for stage in ('rle1','crc','other_overhead'):
    print(stage,'user, kernel ms',*[tot[stage,k]*wall/duration for k in [False,True]])
print(json.loads(read('counts.json'))['x1'])
