"""Patch a fresh archive. Select default kernel or seam test."""
import sys
from pathlib import Path
d=Path(__file__).resolve().parent
diag=d.parent/'diagonal'
source=Path('src/open.rs')
if 'seams' in sys.argv:
    import subprocess
    subprocess.run([sys.executable,str(diag/'grammar.py')], check=True)
s=source.read_text()
def sub(a,b):
    global s
    assert s.count(a)==1,a
    s=s.replace(a,b)
sub('pub struct Kernel {', 'pub struct Kernel {\n    store: order::Store,')
if 'seams' in sys.argv:
    sub('if !lanes::projected(', 'if order::project(')
    sub('''            &mut k.lanes,
            out,
        ) {''','''            &mut k.store,
            out,
        ).is_none() {''')
else:
    key='''        if use_lanes {
            lanes::walk('''
    sub(key,'''        if use_lanes && order::project(
              &mut self.edges[..m], &self.spelling,&self.inline16,&self.lens,
              n,mark,bits,&mut self.store,out).is_some() {
            #[cfg(audit)]eprintln!("admit {n}");
            return;
        }
'''+key)
source.write_text(s+'\nmod order;\n')
(source.with_suffix('')/'order.rs').write_bytes((d/'order.rs').read_bytes())
