"""Create a diagnostic adapter on an archived crate."""
from shared import Path, d, replace
p=Path('src/open.rs')
s=p.read_text()
s=replace(s,'pub struct Kernel {','''pub struct Kernel {
    probing: bool,
    edits: Option<Vec<outq::Edit>>,''')
k='        self.spelling.clear();\n        if INDUCE && n >= 65_536 {'
s=replace(s,k,'''        if self.probing && CHUNK==outq::CHUNK && STRIDE==outq::STRIDE {
            self.edits=outq::projection(out,&self.spill,heads,n,p,&first,&write,&thin,&mut self.edges,ns);
        }
'''+k)
p.write_text(s+'\n'+(d/'apply.rs').read_text())
p=Path('src/open/outq.rs')
p.write_text(p.read_text()+'\n'+(d/'transport.rs').read_text())
