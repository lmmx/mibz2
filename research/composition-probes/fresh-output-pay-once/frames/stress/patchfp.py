# makes stressfp, the frame pool with hooks: python3 -I patchfp.py (after copying fp there)
W='/tmp/claude-0/s/453378708451/scratchpad/wave3/safety/stressfp/'
old=open('/tmp/claude-0/s/453378708451/scratchpad/wave3/safety/patch.py').read()
i=old.index("new='''")+7; new=old[i:old.index("'''\n",i)]
new=new.replace("impl Shelf","")
p=W+'src/placed/contiguous.rs'; s=open(p).read()
def sub(x,y,c=1):
    global s
    assert s.count(x)==c,(x,s.count(x)); s=s.replace(x,y)
a=s.index("/// Fill an empty `own` from the shelf"); b=s.index("#[cfg_attr(\n    not(all(feature = \"front-ranks\", target_arch = \"x86_64\")),\n    allow(dead_code)\n)]\nimpl<'f> Shelf<'f>")
s=s[:a]+new+s[b:]
sub("give(&self.symbols, &mut syms.bytes);","give(&self.symbols, &mut syms.bytes, 0);")
sub("give(&self.strips, strips);","give(&self.strips, strips, 2);")
sub("give(&self.words, &mut lent.words);","give_words(&self.words, &mut lent.words);")
sub("give(&shelf.words, &mut self.lent.words);","give_words(&shelf.words, &mut self.lent.words);")
sub("borrow(&self.words, words);","borrow_words(&self.words, words);")
s=s.replace("fn borrow<T: Copy>","""// the words' length is what is read of it: contents fouled, the length kept
fn give_words(shelf: &Mutex<Vec<Vec<u8>>>, own: &mut Vec<u8>) {
    if own.capacity() != 0 {
        let mut v = mem::take(own);
        if st::ON.load(Relaxed) != 0 { let b = st::rnd() as u8; v.fill(b); }
        shelf.lock().unwrap_or_else(|e| e.into_inner()).push(v);
    }
}
fn borrow_words(shelf: &Mutex<Vec<Vec<u8>>>, own: &mut Vec<u8>) {
    st::boom();
    if own.is_empty() { if let Some(v) = shelf.lock().unwrap_or_else(|e| e.into_inner()).pop() { *own = v; } }
}

fn borrow<T: Copy>""",1)
sub("give(&shelf.symbols, &mut self.syms.bytes);","st::CT[4].fetch_add(1, Relaxed);\n        give(&shelf.symbols, &mut self.syms.bytes, 0);")
sub("give(&shelf.strips, &mut self.ranks.strips);","give(&shelf.strips, &mut self.ranks.strips, 2);")
sub("give(&shelf.queues, &mut self.scratch.rle);","give(&shelf.queues, &mut self.scratch.rle, 1);")
sub("give(&shelf.links, self.scratch.inverse.links());","give(&shelf.links, self.scratch.inverse.links(), 3);")
sub("                    if n >= 65_536 {\n                        let program","                    if n >= 65_536 && !st::force(6) {\n                        let program")
sub("shelf.refused.store(true, Relaxed);","shelf.refused.store(true, Relaxed);\n                            st::CT[5].fetch_add(1, Relaxed);")
sub("fn slab(workers: usize, blocks: usize) -> Slab {\n","fn slab(workers: usize, blocks: usize) -> Slab {\n    let n = st::SLAB.load(Relaxed);\n    if n != usize::MAX { return Slab::new(n); }\n")
sub("    pub static SEED:","    pub static SLAB: AtomicUsize = AtomicUsize::new(usize::MAX);\n    pub static SEED:")
open(p,'w').write(s)
p=W+'src/placed/contiguous/frames.rs'; s=open(p).read()
hook='''
/// the bytes of a frame nobody may read before writing, and any order among the dead
fn foul(v: &mut [&mut Frame]) {
    use super::st;
    if st::ON.load(std::sync::atomic::Ordering::Relaxed) == 0 { return; }
    for f in v.iter_mut() {
        let r = st::rnd();
        if r % 3 == 0 { f.fill(r as u8) } else { for c in f.chunks_exact_mut(8) { c.copy_from_slice(&st::rnd().to_le_bytes()) } }
    }
    for i in (1..v.len()).rev() { v.swap(i, st::rnd() as usize % (i + 1)) }
}
/// frames held by two at once would show here
fn mark(v: &[&mut Frame], out: bool) {
    use super::st;
    if st::ON.load(std::sync::atomic::Ordering::Relaxed) == 0 { return; }
    for f in v { st::lent(f.as_ptr() as usize, out) }
}
'''
sub("struct Stock<'f> {",hook+"\nstruct Stock<'f> {")
sub("        debug_assert!(used.is_empty());\n        let mut s = self.stock();","        debug_assert!(used.is_empty());\n        use super::st;\n        st::boom();\n        mark(done, false);\n        foul(done);\n        if st::force(7) { self.stock().used.append(done); return false; }\n        let mut s = self.stock();")
sub("        spare.extend(s.used.drain(..short));\n        true","        spare.extend(s.used.drain(..short));\n        drop(s);\n        st::CT[6].fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n        mark(used, true);\n        st::boom();\n        true")
sub("            self.stock().used.append(done);","            mark(done, false);\n            foul(done);\n            self.stock().used.append(done);")
sub("            self.stock().used.extend(used.drain(n..).rev());","            mark(&used[n..], false);\n            foul(&mut used[n..]);\n            self.stock().used.extend(used.drain(n..).rev());")
sub("            used.extend(spare.drain(..more));","            mark(&spare[..more], true);\n            used.extend(spare.drain(..more));")
open(p,'w').write(s)
p=W+'src/placed/contiguous.rs'; s=open(p).read()
sub("    pub fn boom()","""    /// addresses lent out now
    pub static OUT: std::sync::Mutex<std::collections::BTreeSet<usize>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
    pub fn lent(a: usize, out: bool) {
        let mut g = OUT.lock().unwrap_or_else(|e| e.into_inner());
        if out { if !g.insert(a) { CT[7].fetch_add(1, Relaxed); } } else { g.remove(&a); }
    }
    pub fn boom()""")
# frames that move from `tape`'s `new` part to it, or back, without passing the stock
sub("            tape.extend(lent.spare.drain(from..));","            frames::mark(&lent.spare[from..], true);\n            tape.extend(lent.spare.drain(from..));")
sub("        lent.spare.extend(tape.drain(lent.warm.max(n)..));","        st::CT[12].fetch_add(1, Relaxed);\n        frames::mark(&tape[lent.warm.max(n)..], false);\n        lent.spare.extend(tape.drain(lent.warm.max(n)..));")
open(p,'w').write(s)
p=W+'src/placed/contiguous/frames.rs'; s=open(p).read(); s=s.replace("\nfn mark(","\npub(super) fn mark("); open(p,'w').write(s)
p=W+'src/open.rs'; s=open(p).read()
sub("        shelf.build(&mut self.open.edges);\n","        use crate::placed::contiguous::st;\n        if st::force(0) { return None; }\n        shelf.build(&mut self.open.edges);\n        st::boom();\n")
sub("        shelf.seated(&mut ranks.strips);\n","        shelf.seated(&mut ranks.strips);\n        if st::force(1) { return None; }\n")
sub("        let (stats, root, bits) = built?;\n        // (a refused","        let (stats, root, bits) = built?;\n        if st::force(2) || st::force(4) { return None; }\n        // (a refused")
sub("            shelf.taped(lent, tape, plan.framed());\n","            shelf.taped(lent, tape, plan.framed());\n            st::boom();\n            if st::force(3) { return None; }\n")
open(p,'w').write(s)
m=open('/tmp/claude-0/s/453378708451/scratchpad/wave3/safety/run/src/main.rs').read()
for x,y in (("let set = |v: [u32; 7]|","st::OUT.lock().unwrap_or_else(|e| e.into_inner()).clear();\n            st::SLAB.store(if mode == \"plain\" || it % 3 == 0 { usize::MAX } else { [0, 300, 700, 900, 1500, 2500, 5000][(r() % 7) as usize] }, Relaxed);\n            st::FORCE[7].store(if it % 5 == 4 { 200 } else { 0 }, Relaxed);\n            let set = |v: [u32; 7]|"),
 ("twice {};","twice {}; framed lends {} taped {} HELD BY TWO {};"),
 ("st::CT[5].load(Relaxed), c(","st::CT[5].load(Relaxed), st::CT[6].load(Relaxed), st::CT[12].load(Relaxed), st::CT[7].load(Relaxed), c("),
 ("let d = d.as_ref()","let before = st::CT[7].load(Relaxed);\n            let d = d.as_ref()"),
 ("            if g != want {","            if mode != \"panic\" && st::CT[7].load(Relaxed) != before { bad += 1; println!(\"TWO HOLDERS {name} w {w} it {it}\"); }\n            if g != want {")):
    assert m.count(x)==1,x; m=m.replace(x,y)
open('/tmp/claude-0/s/453378708451/scratchpad/wave3/safety/runfp/src/main.rs','w').write(m)
