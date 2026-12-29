"""Reapply review-only guards to scratch trees; measured overlays are untouched."""
from pathlib import Path
import difflib,hashlib,io,shutil,subprocess,sys,tarfile
w=Path(sys.argv[1])
arm=sys.argv[2]
tree=w/f'src-{arm}-compatible'
shutil.copytree(w/f'src-{arm}-tree',tree)
def edit(path,old,new,n=1):
    s=path.read_text()
    assert s.count(old)==n,(path,old,s.count(old))
    path.write_text(s.replace(old,new))
def digest(root):
    h=hashlib.sha256()
    for p in sorted((root/'src').rglob('*')):
        if p.is_file():h.update(str(p.relative_to(root)).encode()+b'\0'+hashlib.sha256(p.read_bytes()).digest())
    return h.hexdigest()
if arm.startswith('fj'):
    cfg='#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]'
    inv='#[cfg(not(all(feature = "front-ranks", target_arch = "x86_64")))]'
    b=tree/'src/block.rs'
    c=tree/'src/placed/contiguous.rs'
    for line in ("struct FirstUse<'a> {","impl SymSink for FirstUse<'_> {","pub(crate) fn read_in_words<'a>(","impl CompactSymbols<'_> {"):
        edit(b,line,cfg+'\n'+line)
    edit(b,'    pub(crate) fn push(&mut self, b: u8) {','    #[cfg(test)]\n    pub(crate) fn push(&mut self, b: u8) {')
    for line in ('let initial=!shelf.refused.load(Relaxed);','let (mut b,mut br)=if initial {'):
        edit(c,line,cfg+'\n        '+line)
    edit(c,'read(mem::take(&mut self.syms),&mut self.scan)?\n        };',
         '''read(mem::take(&mut self.syms),&mut self.scan)?
        };
        '''+inv+'''
        let (mut b,mut br)=read(mem::take(&mut self.syms),&mut self.scan)?;''')
print('guards',arm,digest(tree))
# #4163 at 12:06. Only test additions and the feature guard in open.rs.
pin='b1dc417de5fd1eb0350bc30f8fabdf68209d9e20'
old=w/'src-fr-tree'
def snapshot(t):return {str(f.relative_to(t)):f.read_bytes() for f in (t/'src').rglob('*') if f.is_file()}
a=snapshot(old)
with tarfile.open(fileobj=io.BytesIO(subprocess.check_output(['git','archive',pin,'src']))) as t:
    p={x.name:t.extractfile(x).read() for x in t if x.isfile()}
assert a.keys()==p.keys()
different=sorted(k for k in a if a[k]!=p[k])
assert different==['src/open.rs','src/placed/contiguous/budget/pooled_budget_tests.rs','src/runs/ranks.rs']
for k in different:
    patch=b''.join(difflib.diff_bytes(difflib.unified_diff,a[k].splitlines(True),p[k].splitlines(True),b'a/'+k.encode(),b'b/'+k.encode()))
    subprocess.run(['git','apply','--whitespace=nowarn','-'],input=patch,cwd=tree,check=True)
    print('applied',k,hashlib.sha256(patch).hexdigest())
if arm=='fr':assert snapshot(tree)==p
print('compat',arm,digest(tree))
