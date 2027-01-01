"""Rebuild the ordinary and difficult inputs from git. Keep the real bzip2 blocks."""
from pathlib import Path
import hashlib, json, subprocess, sys, tempfile
root = Path(__file__).resolve().parents[3]
out = Path(sys.argv[1]).resolve()
out.mkdir(exist_ok=True, parents=True)
data = '21f17ee6f953542e4b5af5fb3642739f47c90245'
def read(path):
    return subprocess.check_output(['git','show',data+':'+path],cwd=root)
def save(name,b,sha=None):
    got = hashlib.sha256(b).hexdigest()
    assert sha is None or got == sha
    (out/(name+'.bz2')).write_bytes(b)
    print(name, len(b), got)
spec = json.loads((root/'bench/wikidata.json').read_text())
with tempfile.TemporaryDirectory() as d:
    work = Path(d)
    paths = []
    for w in spec['windows']:
        b = read(spec['windows_dir']+'/'+w['name']+'.bin')
        assert hashlib.sha256(b).hexdigest() == w['sha256']
        path = work/(w['name']+'.bin')
        path.write_bytes(b)
        paths.append(path)
    paths.append(work/'h06.bin')
    paths[-1].write_bytes(read('prefix/wikidata-20261214/c06.bin')[:12<<20])
    subprocess.run([root/'target/release/examples/windows',work,*paths],check=True)
    def blocks(p):
        return (work/(p.stem+'.blocks.bz2')).read_bytes()
    wiki = b''.join(map(blocks,paths[:-1]))
    save('wiki',wiki,spec['corpus_sha256'])
    save('x4',wiki*4,'0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e')
    save('h06',blocks(paths[-1]),'0b33ed223416946cc086ec44be91cea7acc9a8afa1aa119670ea6d884bc7ee69')
for name in ['text','runs','pattern','records','random']:
    sub = 'pooled-division' if name in ('random','records') else 'composition-probes/forward-slot4-parity-rescue-i9'
    save(name, (root/'research'/sub/'corpora'/(name+'.bz2')).read_bytes())
