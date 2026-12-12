"""Derive just the previously tested tour and fused acquisition from their original scripts."""
from pathlib import Path
import sys, subprocess
d=Path(__file__).resolve().parent
def apply(f):
    subprocess.run([sys.executable,str(d.parent/f)],check=True)
p=Path('src/open.rs')
t=Path('src/open/tour.rs')
source=p.read_text()
apply('subtract/adapt.py')
tour=t.read_text()
p.write_text(source)
apply('backwards/adapt.py')
apply('backwards/fuse.py')
t.write_text(tour)
s=p.read_text()
def patch(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a))
    s=s.replace(a,b)
patch('pub struct Kernel {','pub struct Kernel {\n    joined:join::Dictionary,')
patch('n,mark,bits,&mut self.segments,out) {','n,mark,bits,&mut self.segments,out,false) {')
p.write_text(s+'\nmod join;\n')
Path('src/open/join.rs').write_text((d/'ord.rs').read_text())
p=Path('src/open/back.rs')
s=p.read_text()
i=s.index('    fn wire(')
s=s[:i]+s[s.index('\n}\n\nimpl Kernel {',i):]
i=s.index('        if self.lens.len() >')
s=s[:i]+'''        if self.lens.len()>2048 || bits>18 || m<512*96 ||
            !lanes::fits(false,self.lens.len(),m as u32,bits) {return None;}
        if self.edges.len()<m {self.edges.resize(m,0);}
        self.joined.init(&self.inline16,&self.lens);
        let mark=self.joined.install(&self.bands,&tape.words[..m],&mut self.edges[..m],f,bits);
        if !tour::run(&mut self.edges[..m],&self.spelling,&self.joined.slots,&self.joined.lens,
                n,mark,bits,&mut self.segments,out,true) {
            #[cfg(audit)] eprintln!("serial {}",n);
            emit(&self.edges[..m],&[],&self.spelling,&self.joined.slots,&self.joined.lens,n,mark,bits,out);
        }
'''+s[s.index('        Some(Some(stats))',i):]
patch('        #[cfg(audit)]\n        eprintln!("fused {n} {} {}",pre.first.runs,pre.strips.capacity());','')
p.write_text(s)
