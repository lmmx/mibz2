"""Large probes, deterministic multi-member block layout. Also emit independent exact bytes."""
import bz2, hashlib, json, random, subprocess as sp, sys
from pathlib import Path
out=Path(sys.argv[1]).resolve()
out.mkdir(exist_ok=True,parents=True)
def git(*args):
    return sp.check_output(['git',*args])
def text():
    rev='88178376434fea67bcdb08db1eecc4f73f2ed1f6'
    ids=[]
    for d in ['src','tests','examples']:
        ids.extend(f.split()[2] for f in git('ls-tree','--full-tree',rev,d+'/').splitlines() if f.startswith(b'1006'))
    ids.append(git('rev-parse',rev+':README.md').strip())
    blobs=sp.check_output(['git','cat-file','--batch'],input=b'\n'.join(ids)+b'\n')
    raw=bytearray()
    for oid in ids:
        h,blobs=blobs.split(b'\n',1)
        assert h.split()[0]==oid
        n=int(h.split()[-1])
        raw.extend(blobs[:n])
        blobs=blobs[n+1:]
    assert len(raw)==7937675
    return bytes(raw)
def emit(name,packed):
    raw=bz2.decompress(packed)
    for suffix,data in [('.bz2',packed),('.raw',raw)]:
        (out/(name+suffix)).write_bytes(data)
        print(name+suffix,len(data),hashlib.sha256(data).hexdigest(),flush=True)
wiki=(Path(__file__).resolve().parents[3]/'corpora/wikidata.bz2').read_bytes()
assert hashlib.sha256(wiki).hexdigest()=='82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915'
emit('wiki',wiki)
members=[]
while wiki:
    d=bz2.BZ2Decompressor()
    d.decompress(wiki)
    members.append(wiki[:len(wiki)-len(d.unused_data)])
    wiki=d.unused_data
assert len(members)==12
emit('reverse',b''.join(reversed(members)))
emit('half',b''.join(members[::2]))
emit('text',bz2.compress(text())*4)
rng=random.Random(42)
emit('random',bz2.compress(rng.randbytes(4<<20))*6)
# 4 identical bytes become five, 20 become five. No adjacent equal runs.
for n in (4,20,255):
    src=bytes((2*b+i%2) for i,b in enumerate(rng.randbytes((3<<20)//n).translate(bytes(x%128 for x in range(256)))))
    raw=b''.join(bytes([c])*n for c in src)
    emit('r'+str(n),bz2.compress(raw)*10)
emit('giant',bz2.compress(b'x'*(48<<20)))
