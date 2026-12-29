"""Inspect the exact release metadata and actual files present in a scratch directory."""
import json, sys, hashlib, tarfile, tomllib, zipfile
from pathlib import Path
A=Path(__file__).resolve().parent
root=A.parents[1]
p=json.loads(Path(sys.argv[1]).read_text())
c,=[x for x in map(json.loads,Path(sys.argv[2]).read_text().splitlines()) if x['vers']=='0.5.39']
folder=Path(sys.argv[3])
ver='0.5.39'
assert p['info']['version']==ver
print('https://pypi.org/pypi/mibz2/0.5.39/json')
print('Requires-Python',p['info']['requires_python'],'Requires-Dist',p['info']['requires_dist'])
for obj in p['urls']:
    name=obj['filename']
    file=folder/name
    if file.is_file():
        assert hashlib.sha256(file.read_bytes()).hexdigest()==obj['digests']['sha256']
        if name.endswith('.whl'):
            with zipfile.ZipFile(file) as z:
                for py in ['mibz2/__init__.py','mibz2/_mibz2.pyi','mibz2/py.typed']:
                    assert z.read(py)==(root/'python'/py).read_bytes()
    print(name, obj['digests']['sha256'], 'checked locally' if file.is_file() else 'metadata only', 'yanked',obj['yanked'])
print('https://index.crates.io/mi/bz/mibz2')
crate=(folder/'mibz2.crate')
assert hashlib.sha256(crate.read_bytes()).hexdigest()==c['cksum']
print(c['vers'],c['cksum'],'rust-version',c.get('rust_version'),'yanked',c['yanked'])
print('normal dependencies',[(x['name'],x['optional']) for x in c['deps'] if x['kind']=='normal'],'(name, optional)')
print('default features',c['features']['default'])
assert c['features']['default']==tomllib.loads((root/'Cargo.toml').read_text())['features']['default']
with tarfile.open(crate) as tar:
    vcs=json.load(tar.extractfile('mibz2-0.5.39/.cargo_vcs_info.json'))
    assert vcs['git']['sha1']=='5678c94bf682455c91e78ab06d4fd605a5ea2119'
    print(vcs)
for pack,sub in ((crate,'src/'),(folder/'mibz2-0.5.39.tar.gz','src/')):
    with tarfile.open(pack) as tar:
        rs={nm.split('/',1)[1]:tar.extractfile(nm).read() for nm in tar.getnames() if nm.startswith('mibz2-'+ver+'/'+sub) and nm.endswith('.rs')}
        assert rs=={str(f.relative_to(root)):f.read_bytes() for f in (root/sub).rglob('*.rs')}
        print(pack.name,len(rs),'Rust files under src byte-identical to entry tree')

