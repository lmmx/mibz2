"""Apply to a private archive of the original reader."""
from pathlib import Path
import subprocess, sys
d=Path(__file__).resolve().parent
subprocess.run([sys.executable,str(d.parent/'replication/adapt.py')],check=True)
if 'control' in sys.argv:sys.exit()
def patch(a,b,n=1):
    global s
    assert s.count(a)==n,(a,s.count(a))
    s=s.replace(a,b)
p=Path('src/open/tour.rs')
s=p.read_text()
a=s[s.index("    pub fn direct("):s.index("\n}\n\npub(super) fn run(")]
a=a.replace("fn direct(","fn backwards(").replace("for ids in self.get() {","for &j in self.order[..self.count].iter().rev() {").replace("for &id in ids {","for &id in self.ids[j].iter().rev() {")
b=s[s.index("    pub fn build("):s.index("    pub fn direct(")]
b=b.replace("fn build(","fn sparse(").replace("s: &mut Supply)","s: &mut Supply,m:usize,p:[usize;A])")
b=b.replace("let m = t.edges.len();","")
b=b[:b.index("        let mark = t.mark")] + b[b.index("        let links ="):]
b=b.replace("let j = (((x + m - mark) % m) * A).div_ceil(m);","let j = p.iter().position(|&a|a==x).unwrap();")
s+="\nimpl Segments {\n"+b+a+"\n}\n"+"""
pub(super) fn sparse(edges:&mut [u32],spelling:&[u8],slots:&[[u8;INLINE]],lens:&[u8],
    n:usize,bits:u32,m:usize,p:[usize;A],segments:&mut Segments,out:&mut Vec<u8>
)->bool{
    let mut s=Supply{edges,slots,lens,spelling,n,mark:p[0] as u32,bits};
    segments.sparse(&mut s,m,p)&&segments.backwards(&s.view(),out)
}
"""
p.write_text(s)
a=(d.parent/'backwards/back.rs').read_text()
a=a[a.index('impl Kernel {'):a.index('    // Outer None')]+'}\n'
Path('src/open/pages.rs').write_text((d/'acquire.rs').read_text()+a+(d/'link.rs').read_text())
p=Path('src/open.rs')
s=p.read_text()
patch('pub struct Kernel {','pub struct Kernel {\n    page_order:Vec<u32>,')
key='    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {'
patch(key,'''    fn early(&self)->bool{true}
'''+key+'''
        if r.pages.ready{
            r.pages.invert(&mut self.open,n,p,out);
            return true;
        }''')
p.write_text(s+'\npub(crate) mod pages;\n')
p=Path('src/bwt.rs')
s=p.read_text()
q=s.index('    fn reads_runs(&self)')
p.write_text(s[:q]+'    fn early(&self)->bool{false}\n'+s[q:])
p=Path('src/lib.rs')
s=p.read_text()
patch('let n = runs::front(b, &mut s.runs, k)?;', 's.runs.pages.ask=s.inverse.early();\n        let n = runs::front(b, &mut s.runs, k)?;',3)
patch('Some(runs::front(b, &mut s.runs, k)?)','s.runs.pages.ask=s.inverse.early();\n            Some(runs::front(b, &mut s.runs, k)?)')
p.write_text(s)
p=Path('src/runs.rs')
s=p.read_text()
patch('pub struct Runs {','pub struct Runs {\n    pub(crate) pages: Box<crate::open::pages::Pages>,')
patch('            runs: Vec::new(),','            runs: Vec::new(),\n            pages:Box::default(),')
patch('self.trusted = false;','self.trusted = false; self.pages.ready=false;',2)
patch('r.trusted = false;','r.trusted = false; r.pages.ready=false; r.pages.ask=false;')
key='    // ---- Pass 2: literals via'
patch(key,'''    f.pages.ready=false;
    if std::mem::take(&mut f.pages.ask) {
        if let Some(n)=f.pages.acquire(b,syms,&f.lit,&f.one,end){
            f.runs.clear();
            return Some(n);
        }
    }
'''+key)
p.write_text(s)
