C='/tmp/claude-0/s/453378708451/scratchpad/check/exact/arms/'
for a in ('fp','fpb','fpl'):
    p=C+a+'/src/placed/contiguous.rs'; s=open(p).read()
    def sub(x,y,c=1):
        global s
        assert s.count(x)==c,(a,x,s.count(x)); s=s.replace(x,y)
    sub("    pub static R: AtomicUsize","    pub static SHORT: AtomicUsize = AtomicUsize::new(0);\n    pub static STOP: AtomicUsize = AtomicUsize::new(0);\n    pub static R: AtomicUsize")
    sub("        tape.clear();\n","        tape.clear();\n        if (xst::b() as usize) < xst::SHORT.load(Relaxed) { lent.warm = 0; self.frames.dead(&mut lent.used); return false; }\n")
    sub("                (self.frames.low, both)\n","                xst::c(22); (self.frames.low, both)\n")
    open(p,'w').write(s)
    p=C+a+'/src/open/interval_rle.rs'; s=open(p).read()
    sub("    let saved_codes = o.lens.len();\n","    let saved_codes = o.lens.len();\n    let stop = match crate::placed::contiguous::xst::STOP.load(std::sync::atomic::Ordering::Relaxed) { 0 => stop, k if FIRST => stop.min(saved_codes + k - 1), _ => stop };\n".replace("FIRST","!reuse_hits || k == 1 || k == 40" if a=='fpl' else "true"))
    open(p,'w').write(s)
p=C+'../run/src/main.rs'; s=open(p).read()
s=s.replace("xst::SLAB.store($slab, Relaxed);","xst::SLAB.store($slab, Relaxed); xst::SHORT.store($sh, Relaxed); xst::STOP.store($st, Relaxed);").replace("$slab:expr)","$slab:expr, $sh:expr, $st:expr)")
s=s.replace("x!(fp, on, slab); x!(fpb, on, slab); x!(fpl, on, slab);","let sh = if on == 1 && it % 4 != 0 { 128 } else { 0 }; let st = if mode == \"foul\" && it % 2 == 1 { [1, 2, 9, 40, 200][(r() % 5) as usize] } else { 0 }; x!(fp, on, slab, sh, 0); x!(fpb, on, slab, sh, st); x!(fpl, on, slab, sh, st);")
open(p,'w').write(s)
