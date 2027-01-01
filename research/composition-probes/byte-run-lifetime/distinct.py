"""Independent blocks of a second dump. Verify full prefix chunks before cutting."""
import bz2,hashlib,subprocess as sp,json,sys
from pathlib import Path
here=Path(__file__).resolve().parent
out=Path(sys.argv[1]).resolve()/'data'
base=here.parents[2]
spec=json.loads((base/'bench/wikidata-distinct.json').read_bytes())
pin='21f17ee6f953542e4b5af5fb3642739f47c90245'
for chunk in spec['chunks'][6:8]:
    name=chunk['name']
    raw=sp.check_output(['git','show',pin+':'+spec['chunks_dir']+'/'+name+'.bin'])
    assert hashlib.sha256(raw).hexdigest()==chunk['sha256']
    path=out/(name+'.bin')
    path.write_bytes(raw[:12<<20])
    sp.run([base/'target/release/examples/windows',out,path],check=True)
    packed=(out/(name+'.blocks.bz2')).read_bytes()
    for suffix,data in [('.bz2',packed),('.raw',bz2.decompress(packed))]:
        (out/(name+suffix)).write_bytes(data)
        print(name+suffix,len(data),hashlib.sha256(data).hexdigest(),flush=True)
