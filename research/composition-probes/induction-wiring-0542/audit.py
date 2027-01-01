"""Audit driver code layouts and inputs. The flags are those of bench-v0541-c4-i9.json."""
import hashlib, json, platform, subprocess, sys
from pathlib import Path

root = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(root/'bench'))
from jcc_aligned import inspect_binary

work = Path(sys.argv[1])
def digest(p):
    with p.open('rb') as f:
        return hashlib.file_digest(f,'sha256').hexdigest()
def command(*args):
    return subprocess.check_output(args,text=True).strip()
def treehash(tree):
    return hashlib.sha256(''.join(
        f'{p.relative_to(tree)} {digest(p)}\n' for p in sorted((tree/'src').rglob('*')) if p.is_file()
    ).encode()).hexdigest()

audit = dict(uname=platform.platform(),rustc=command('rustc','-vV'),
             cpu=next(line for line in command('lscpu').splitlines() if line.startswith('Model name')),
             quota=Path('/sys/fs/cgroup/cpu.max').read_text().strip(),
             valgrind=command('valgrind','--version'),
             rustflags_J=json.loads((root/'bench/cooperative/bench-v0541-c4-i9.json').read_text())['jcc32'],
             patch=digest(Path('IW.patch')),drivers={},inputs={})
for arm in ('base','IW'):
    for layout in 'DJ':
        name=arm+'-'+layout
        tree=work/name
        # J's clock-free test tree may include boundary.py's test-only edits after compilation.
        d=inspect_binary(tree/'driver')
        d['release_src_hash']=treehash(work/(arm+'-D'))
        audit['drivers'][name]=d
    assert audit['drivers'][arm+'-D']['sha256']!=audit['drivers'][arm+'-J']['sha256']
for n in ('wiki','x4','h06','random','text','records','pattern','runs'):
    p=work/'data'/(n+'.bz2')
    d={'sha256':digest(p),'bytes':p.stat().st_size}
    if n!='x4':
        out=Path(str(p)+'.out')
        d.update(decoded_sha256=digest(out),decoded_bytes=out.stat().st_size)
    audit['inputs'][n]=d
print(json.dumps(audit,indent=2))
