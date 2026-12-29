"""Compare the diagnostic run to the historical cost map and real wheel reads to libbz2."""
import bz2, csv, hashlib, importlib.metadata, sys
from pathlib import Path
import mibz2
A=Path(__file__).resolve().parent
ref=A.parent/'cost-map/results'
def tsv(p):
    with open(p) as f:return list(csv.DictReader(f,delimiter='\t'))
def sha(b):return hashlib.sha256(b).hexdigest()
src=Path(sys.argv[1])
data=src.read_bytes()
assert sha(data)=='82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915'
s=tsv(ref/'block-costs.tsv')
opened=[r for r in s if r['is_open']=='1']
observed=tsv(sys.argv[2])
assert len(observed)==len(opened)==233 and len(s)==431
assert all(i==int(r['seq']) for i,r in enumerate(observed))
print('Compressed',len(data),sha(data),'blocks',len(s),'open',len(opened))
for live,old in [('n','n'),('records','mtf_runs'),('m_kernel','m'),('m','tour_len'),('strips','strips'),('bands','bands')]:
    bad=[(p['block'],r[live],p[old]) for p,r in zip(opened,observed) if p[old]!=r[live]]
    print(live,old,'diffs',len(bad),bad[:3])
print('RLE1',sum(int(r['rle1_extra_bytes'])-int(r['rle1_runs']) for r in opened),'extra bytes over n on marked rows')
assert all(int(r['out_bytes'])==int(r['n'])+int(r['rle1_extra_bytes'])-int(r['rle1_runs']) for r in opened)
for field in ('n','out_bytes','huff_syms','m','tour_len','spelled_len','mtf_runs','strips','bands'):
    print(field,'all/open',sum(int(r[field]) for r in s),sum(int(r[field]) for r in opened))
assert importlib.metadata.version('mibz2')=='0.5.39' and 'site-packages' in Path(mibz2.__file__).parts
raw=bz2.decompress(data)
print('Decoded by CPython bz2',len(raw),sha(raw))
assert sum(int(r['out_bytes']) for r in s)==len(raw)==209700196
for t in (1,4,10):
    assert mibz2.decompress(data,threads=t)==raw
    print('wheel decompress threads',t,'byte-identical')
    with mibz2.open(src,'rb',threads=t) as reader:
        i=0
        while b:=reader.read(77777):
            assert memoryview(raw)[i:i+len(b)]==b
            i+=len(b)
        assert reader.raw.verified and i==len(raw)
        print('wheel open rb threads',t,'byte-identical and verified')

