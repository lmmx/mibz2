"""Retrieve just the locked public CC0 byte ranges. Never fetch the entire dump."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT=Path(__file__).resolve().parent
spec=json.loads((ROOT/'../../../bench/wikidata-distinct.json').read_text())
size=spec['dump_bytes']
prefix=spec['prefix_bytes']
ranges=[('e01',2**30,8<<20)]+[(f'f{j:02}',(2*j+1)*size//24,1<<20)for j in range(12)]
folder=Path(sys.argv[1]).resolve()
folder.mkdir(parents=True,exist_ok=True)
manifest=ROOT/'unseen.sha256'
expected={line.split()[-1]:line.split()[0]for line in manifest.read_text().splitlines()}if manifest.exists()else{}
last=prefix
for name,offset,width in ranges:
    assert offset>=last
    path=folder/(name+'.bin')
    h=folder/(name+'.headers')
    end=offset+width-1
    if not path.exists():
        subprocess.run(['curl','--fail','--silent','--show-error','--retry','2',
                        '--max-time','60','--max-filesize',str(width),
                        '--range',f'{offset}-{end}',
                        '-A','mibz2 benchmark (https://github.com/lmmx/mibz2)',
                        '--dump-header',str(h),'--output',str(path),spec['url']],check=True)
        assert f'content-range: bytes {offset}-{end}/{size}'in h.read_text().lower()
    assert path.stat().st_size==width
    digest=hashlib.sha256(path.read_bytes()).hexdigest()
    if expected:assert expected[path.name]==digest
    print(digest,offset,width,path.name,flush=True)
    last=end+1
