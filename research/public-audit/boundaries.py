"""Independent boundary checks against pinned C source and CPython's installed library."""
import bz2,hashlib,os,subprocess,sys,tarfile,tomllib
from pathlib import Path
import mibz2
R=Path(__file__).resolve().parents[2]
pkg,=[p for p in tomllib.loads((R/'Cargo.lock').read_text())['package'] if p['name']=='bzip2-sys']
stem=pkg['name']+'-'+pkg['version']
p=next(Path(os.environ['CARGO_HOME']).glob('registry/cache/*/'+stem+'.crate'))
assert hashlib.sha256(p.read_bytes()).hexdigest()==pkg['checksum']
print('Cargo.lock',stem,pkg['checksum'])
with tarfile.open(p) as tar:
    for name,pairs in {
        'decompress.c':[(78,'groupNo >= nSelectors'),(99,'BZ_MAX_ALPHA_SIZE'),(251,'blockRandomised'),(288,'nGroups < 2'),(305,'BZ_MAX_SELECTORS'),(358,'100000')],
        'bzlib.c':[(194,'- 19'),(243,'state_in_len-4'),(276,'== 255'),(540,'blockRandomised'),(659,'k1) + 4'),(830,'!= s->storedBlockCRC'),(847,'!= s->storedCombinedCRC')],
        'bzip2.c':[(539,'trailing garbage after EOF ignored')]
    }.items():
        path='bzip2-1.0.8/'+name
        raw=tar.extractfile(stem+'/'+path).read()
        print(path,hashlib.sha256(raw).hexdigest())
        for i,expected in pairs:
            line=raw.decode(errors='replace').splitlines()[i-1].strip()
            assert expected in line,(i,line)
            print(i,expected)
z=bz2.compress(b'cat')
for extra in (b'',b'?',b'BZh9',bz2.compress(b'dog')):
    print('Suffix',extra[:5],len(extra))
    for what,fn in [('CPython',bz2.decompress),('wheel',lambda x:mibz2.decompress(x,threads=1))]:
        try:print(what,fn(z+extra))
        except (ValueError,OSError,EOFError) as e:print(what,type(e).__name__,str(e))
    for mod in (bz2,mibz2):
        d=mod.BZ2Decompressor()
        assert d.decompress(z+extra)==b'cat' and d.eof and d.unused_data==extra
    proc=subprocess.run(['bzip2','-dc'],input=z+extra,capture_output=True)
    print('CLI',proc.returncode,proc.stdout,proc.stderr.decode().strip().split('\n')[0])
