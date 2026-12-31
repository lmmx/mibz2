"""From repository root: screen.py stockD testD stockJ testJ > samples.jsonl"""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

layouts = {'D':sys.argv[1:3], 'J':sys.argv[3:5]}
assert len(sys.argv)==5
expected = {
    'wikidata':'a8830caee5c511a6', 'wikidata-x4':'0bb184f44d120804',
    'wikidata-h06':'8016454411cca984', 'text':'fc777964fd9417b8',
    'records':'077c6c54f38afda7', 'random':'bb2c86aa2b3fdab2',
    'runs':'2327458fba6bc7db', 'pattern':'ef99ff17b498f7af',
    'onebyte':'1aa4610b00f53f56', 'wikidata-distinct':None,
}


def load():
    return [int(v) for v in Path('/proc/stat').read_text().splitlines()[0].split()[1:9]]


for pair in range(8):
    for i,name in enumerate(expected):
        if name=='wikidata-distinct' and pair>=4:
            continue
        file = Path('corpora')/(name+'.bz2')
        if not pair:
            print(name,hashlib.sha256(file.read_bytes()).hexdigest(),file=sys.stderr)
        for threads in ([10] if name=='wikidata-distinct' else [10,2]):
            for layout in ('DJ' if (pair+i)%2==0 else 'JD'):
                arms = layouts[layout]
                for j in ([0,1] if (pair+i+(layout=='J'))%2==0 else [1,0]):
                    before = load()
                    out = subprocess.check_output([arms[j],'child','mibz2',str(threads),file],
                                                  text=True,timeout=180)
                    delta = [x-y for x,y in zip(load(),before)]
                    sample = json.loads(out)
                    if expected[name] is None:
                        expected[name]=sample['hash']
                        assert sample['out']==2671200000
                    assert sample['hash']==expected[name] and not sample['err'],sample
                    print(json.dumps(dict(pair=pair, name=name, t=threads, layout=layout,
                                          arm=j, stolen=delta[-1], ticks=sum(delta),
                                          **{k:sample[k] for k in ('wall','cpu','last_byte_s','rss_kb','hash','out','runq_s','threads_busy')})),
                          flush=True)
    print('finished',pair,file=sys.stderr)
