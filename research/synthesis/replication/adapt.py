"""Run in a fresh archive of the published inverse-design commit, including src."""
from pathlib import Path
import sys
s=Path('research/inverse-floor/order.rs').read_text()
view=Path('research/inverse-floor/view.rs').read_text()
s=s[s.index('const A:'):s.index('#[derive(Default)]\npub struct Table')]
# Keep the two method bodies verbatim with the original View. Supply
# is an adapter to the live fields of the actual kernel.
header='''#![forbid(unsafe_code)]
use super::{long_word,INLINE,LONG};
struct Supply<'a>{
    edges:&'a mut [u32],
    slots:&'a [[u8;INLINE]],
    lens:&'a [u8],
    spelling:&'a [u8],
    mark:u32,bits:u32,n:usize,
}
impl Supply<'_>{
    fn links(&mut self)->&mut [u32]{self.edges}
    fn view(&self)->View<'_>{
        View{edges:self.edges,slots:self.slots,lens:self.lens,spelling:self.spelling,
             bits:self.bits,mark:self.mark,n:self.n,before:None,extra:&[]}
    }
}
'''
header+=view[view.index('pub struct View'):view.index('impl Supply {')]
header+=view[view.index("impl View<'_>"):view.index('    // Deliver whole codes')]+'}\n'
s=header+s+'''
pub(super) fn run(
    edges:&mut [u32],spelling:&[u8],slots:&[[u8;INLINE]],lens:&[u8],
    n:usize,mark:u32,bits:u32,segments:&mut Segments,out:&mut Vec<u8>
)->bool{
    if n<65536{return false}
    let mut s=Supply{edges,slots,lens,spelling,n,mark,bits};
    let ok=segments.build(&mut s)&&segments.direct(&s.view(),out);
    #[cfg(audit)]
    if ok{
        eprintln!("tour {} {} {} {}",n,s.edges.len(),segments.advances,2*segments.ids.iter().map(Vec::capacity).sum::<usize>());
    }
    ok
}
'''
Path('src/open/tour.rs').write_text(s)
if 'seams' in sys.argv:
    import subprocess
    d=Path(__file__).resolve().parent
    subprocess.run([sys.executable,str(d.parent/'diagonal/grammar.py')],check=True)
p=Path('src/open.rs')
s=p.read_text()
def patch(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a))
    s=s.replace(a,b)
patch('pub struct Kernel {','pub struct Kernel {\n    segments: tour::Segments,')
if 'seams' in sys.argv:
    patch('if !lanes::projected(', 'if !tour::run(')
    patch('            &mut k.lanes,','            &mut k.segments,')
else:
    key='''        if use_lanes {
            lanes::walk('''
    patch(key,'''        if use_lanes && tour::run(
            &mut self.edges[..m],&self.spelling,&self.inline16,&self.lens,
            n,mark,bits,&mut self.segments,out) {
            #[cfg(audit)]eprintln!("admit {n}");
            return;
        }
'''+key)
p.write_text(s+'\nmod tour;\n')
