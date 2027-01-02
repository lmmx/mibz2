import re
C='/tmp/claude-0/s/453378708451/scratchpad/check/exact/arms/'
XST='''
#[doc(hidden)]
pub mod xst {
    pub use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    pub static ON: AtomicUsize = AtomicUsize::new(0);
    pub static SLAB: AtomicUsize = AtomicUsize::new(usize::MAX);
    pub static R: AtomicUsize = AtomicUsize::new(1);
    #[allow(clippy::declare_interior_mutable_const)]
    const Z: AtomicUsize = AtomicUsize::new(0);
    pub static CT: [AtomicUsize; 32] = [Z; 32];
    pub fn c(i: usize) { CT[i].fetch_add(1, Relaxed); }
    pub fn b() -> u8 { (R.fetch_add(0x9e3779b97f4a7c15, Relaxed) >> 29) as u8 }
    pub fn foul<T: Copy>(v: &mut [T]) {
        if ON.load(Relaxed) == 0 { return; }
        let n = std::mem::size_of_val(v); let p = v.as_mut_ptr() as *mut u8;
        let r = b();
        if r & 1 == 0 { unsafe { p.write_bytes(r, n) } } else { for i in 0..n / 4 { let x = (i as u32).wrapping_mul(0x9e3779b1) >> (r & 15); unsafe { (p as *mut u32).add(i).write_unaligned(x) } } }
    }
}
'''
def run(a):
    p=C+a+'/src/placed/contiguous.rs'; s=open(p).read()
    def sub(x,y,c=1):
        nonlocal s
        assert s.count(x)==c,(a,x,s.count(x)); s=s.replace(x,y)
    s=s.replace('pub(crate) mod frames;',XST+'pub(crate) mod frames;')
    sub('fn give<T>(','fn give<T: Copy>(')
    sub('let v = mem::take(own);','let mut v = mem::take(own); xst::foul(&mut v[..]);')
    sub('fn slab(workers: usize, blocks: usize) -> Slab {\n','fn slab(workers: usize, blocks: usize) -> Slab {\n    let n = xst::SLAB.load(Relaxed); if n != usize::MAX { return Slab::new(n); }\n')
    sub('let (mut b, mut br) = read(mem::take(&mut self.syms))?;','let (mut b, mut br) = read(mem::take(&mut self.syms))?; xst::c(0);')
    sub('                if let Some(n) =\n                    runs::ranks::try_front_in(','                xst::c(1);\n                if let Some(n) =\n                    runs::ranks::try_front_in(')
    sub('                    if n >= 65_536 {\n                        let program','                    xst::c(if n >= 65_536 { 3 } else { 4 });\n                    if n >= 65_536 {\n                        let program')
    sub('                        if away {','                        xst::c(5);\n                        if away { xst::c(6);')
    sub('                (self.frames.low, both)\n            })','                (self.frames.low, both)\n            }).or_else(|| { xst::c(2); None })')
    sub('return prog.finish_in(','xst::c(20); return prog.finish_in(')
    sub('return prog.finish(','xst::c(21); return prog.finish(')
    open(p,'w').write(s)
    p=C+a+'/src/placed/contiguous/frames.rs'; s=open(p).read()
    s=s.replace('use std::sync::Mutex;','use std::sync::Mutex;\nuse super::xst;\nfn ff(v: &mut [&mut Frame]) { for f in v { xst::foul(&mut f[..]) } }\n',1)
    sub('        let mut s = self.stock();\n        s.used.append(done);','        ff(done);\n        let mut s = self.stock();\n        s.used.append(done);')
    sub('            self.stock().used.append(done);','            ff(done); self.stock().used.append(done);')
    sub('            self.stock().used.extend(used.drain(n..).rev());','            ff(&mut used[n..]); self.stock().used.extend(used.drain(n..).rev());')
    open(p,'w').write(s)
    p=C+a+'/src/open.rs'; s=open(p).read()
    sub("let (stats, root, bits) = built?;\n","if built.is_none() { crate::placed::contiguous::xst::c(9); }\n        let (stats, root, bits) = built?;\n",2)
    if a=='fp':
        sub("let ns = self.open.seat_strips(ranks)?;","let ns = self.open.seat_strips(ranks); if ns.is_none() { crate::placed::contiguous::xst::c(8); } let ns = ns?;")
        sub("            shelf.taped(lent, tape, plan.framed());","            crate::placed::contiguous::xst::c(if captured.is_some() { 7 } else { 12 });\n            shelf.taped(lent, tape, plan.framed());")
        sub("            plan.capture(&mut self.open, n, stats.retained, root, bits, scratch)\n        };","            crate::placed::contiguous::xst::c(11); let c = plan.capture(&mut self.open, n, stats.retained, root, bits, scratch); if c.is_some() { crate::placed::contiguous::xst::c(13); } c\n        };")
    else:
        sub("let end = Program::edit::<true, _>(&mut self.open, n, m, root, bits, Some(queues))?;","let end = Program::edit::<true, _>(&mut self.open, n, m, root, bits, Some(queues)); if end.is_none() { crate::placed::contiguous::xst::c(10); } let end = end?;")
        sub("            shelf.taped(lent, tape, plan.framed());","            crate::placed::contiguous::xst::c(if captured.is_some() { 7 } else { 12 });\n            shelf.taped(lent, tape, plan.framed());")
        sub("            plan.tape_back(&mut self.open, n, m, root, bits, end, scratch)","            crate::placed::contiguous::xst::c(11); let c = plan.tape_back(&mut self.open, n, m, root, bits, end, scratch); if c.is_some() { crate::placed::contiguous::xst::c(13); } c")
    open(p,'w').write(s)
    if a=='fpl':
        p=C+a+'/src/open/sq_layout.rs'; s=open(p).read()
        sub("        o.rle_meta.layout = layout;\n        return retry;","        o.rle_meta.layout = layout;\n        crate::placed::contiguous::xst::c(16); if retry.is_some() { crate::placed::contiguous::xst::c(17); }\n        return retry;")
        open(p,'w').write(s)
        p=C+a+'/src/open/out_tail_tour/program.rs'; s=open(p).read()
        sub("        if self.sq_ready {\n","        if self.sq_ready {\n            crate::placed::contiguous::xst::c(15);\n")
        open(p,'w').write(s)
for a in ('fp','fpb','fpl'): run(a)
