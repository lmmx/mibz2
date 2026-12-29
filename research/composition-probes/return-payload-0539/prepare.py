import bz2, hashlib, json, sys
from pathlib import Path
w=Path(sys.argv[1])
spec=json.loads(Path('bench/wikidata.json').read_text())
data=(w/'wiki.bz2').read_bytes()
assert hashlib.sha256(data).hexdigest()==spec['corpus_sha256']
parts=[[],[]]
pos=0
for i,x in enumerate(spec['windows']):
    end=pos+x['stream_bytes']
    parts[i%2].append(data[pos:end])
    pos=end
assert pos==len(data)
for name,chunks in zip(('train','hold','wiki'),parts+[[data]]):
    buf=b''.join(chunks)
    if name!='wiki': (w/(name+'.bz2')).write_bytes(buf)
    dec=bz2.decompress(buf)
    (w/(name+'.ref')).write_bytes(dec)
    print(name,len(buf),hashlib.sha256(buf).hexdigest(),len(dec),hashlib.sha256(dec).hexdigest())
