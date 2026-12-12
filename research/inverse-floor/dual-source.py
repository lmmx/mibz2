"""Append timing hooks to a disposable copy and derive the same induction."""
from pathlib import Path
src=Path('target/dual/src/open.rs')
r=Path('research/inverse-floor')
s=src.read_text()
if not (r/'reverse.rs').exists():
    raise SystemExit(0)
# Extract the exact induction, with its dictionary preparation. The first
# 3*ns words are the same packed strips produced by either first pass.
start=s.index('        let First {',s.index('    fn finish_with<'))
end=s.index('        stats.bands = self.bands.len();',start)
extra='''
impl Kernel {
    #[allow(unused_mut,unused_variables)]
    fn price_induction<const INDUCE:bool>(&mut self,f:&First,ns:usize,n:u32){
        '''+s[start:end]+'''
        let _=cursors;
    }
}
'''
s=s[:end]+'''        self.price[0] = price_start.elapsed().as_nanos();
        let wire_start=std::time::Instant::now();
'''+s[end:]
s=s[:start]+'''        let price_start=std::time::Instant::now();
'''+s[start:]
s=s.replace('pub struct Kernel {','pub struct Kernel {\n    price:[u128;2],',1)
z=s.index('        (stats, mark, bits)',start)
s=s[:z]+'''        self.price[1] = wire_start.elapsed().as_nanos();
'''+s[z:]
src.write_text(s+extra)
with Path('target/dual/src/lib.rs').open('a') as f:
    f.write('\npub use open::Rename;\n')
# Instantiate T over permanent names, allowing for address holes.
s=(r/'order.rs').read_text().split('#[derive(Default)]\npub struct Table')[0]
s=s.replace('use crate::{erase, splices::Sheet};','')
s=s.replace('pub fn build(&mut self, s: &mut Supply) -> bool {','pub fn build(&mut self, s:&mut Supply, m:usize, p:[usize;A])->bool {')
s=s.replace('let m = t.edges.len();','let space = t.edges.len() - A;')
i=s.index('        let mark = t.mark')
j=s.index('        let links = s.links();',i)
s=s[:i]+'''        assert_eq!(p[0],t.mark as usize);
'''+s[j:]
s=s.replace('(sentinel << bits) | p[i] as u32','(sentinel << bits) | (space+i) as u32')
s=s.replace('let j = (((x + m - mark) % m) * A).div_ceil(m);','let j = x - space;')
s=s.replace('assert!(j < A && p[j] == x);','assert!(j < A);')
s=s.replace('self.order[n] = i;', 'self.order[A-1-n] = i;')
s=s.replace('for &id in ids {','for &id in ids.iter().rev() {')
Path('target/dual/tour.rs').write_text(s)
