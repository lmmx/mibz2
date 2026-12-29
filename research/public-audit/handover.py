"""Replay the 2026-12-15 C6 handover comparison, independent of the scorer.

Final batch bundles already include all three batches. Do not count the
interim snapshots as additional trials. Run where the pinned evidence commit
is present. The decoder itself is not built or timed by this script.
"""
import csv,hashlib,io,json,math,statistics,subprocess,tarfile
from pathlib import Path
from collections import defaultdict
I=Path(__file__).resolve().parent/'inventory'
sha='e9c79a00e281b4e285669cf3a2bdac055ed39603'
expected=dict(wikidata='a8830caee5c511a6',text='fc777964fd9417b8',runs='2327458fba6bc7db',pattern='ef99ff17b498f7af')
def ci(xs):
    assert len(xs)==24
    z=list(map(math.log,xs))
    m=statistics.fmean(z)
    d=2.069*statistics.stdev(z)/math.sqrt(len(z))
    return tuple(f'{math.exp(v):.4f}' for v in [m,m-d,m+d])
trials=defaultdict(dict)
for r in csv.DictReader((I/'bundles.tsv').open(),delimiter='\t'):
    if r['id'] not in ['B214','B217','B220','B223']:continue
    raw=subprocess.check_output(['git','show',sha+':'+r['bundle']])
    assert hashlib.sha256(raw).hexdigest()==r['sha256']
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:
        files={m.name.split('/')[-1]:t.extractfile(m).read() for m in t if m.isfile()}
    pins=json.loads(files['roles.json'])
    assert pins==dict(baseline='89435dc27bfd004a79a9740e9a4b1abf148b7b07',candidate='0bcf0b196ddc83678f5d6b85af3fe4761e4cb4f4')
    print(r['id'],r['bundle'],pins)
    for b in range(3):
        name=f'batch-{b:04}'
        body=files[name+'.json']
        assert hashlib.sha256(body).hexdigest() in files[name+'.sha256'].decode()
        for x in json.loads(body)['samples']:
            c=Path(x['file']).stem
            assert x['hash']==expected[c] and not x['err'] and x['termination']=='success'
            key=(r['id'],c,x['threads'])
            arm=x['arm'].partition('@')[0]
            assert (x['round'],arm) not in trials[key]
            trials[key][x['round'],arm]=x
assert len(trials)==16
with (I/'handover.tsv').open('w') as f:
    w=csv.writer(f,delimiter='\t',lineterminator='\n')
    w.writerow(['bundle','corpus','threads','pairs','quantity','numerator','denominator','ratio','ci95_low','ci95_high'])
    for key,g in sorted(trials.items()):
        assert len(g)==72
        for q,num,den in [('wall','cand','base'),('rss_kb','cand','base'),('cpu','cand','base'),('wall','mibz2','cand')]:
            ratio=ci([g[n,num][q]/g[n,den][q] for n in range(24)])
            w.writerow([*key,24,q,num,den,*ratio])
            if q=='wall' and num=='cand':print(*key,*ratio)
print(sum(map(len,trials.values())),'trials. Geometric mean and paired log t-interval. All output fingerprints match.')
