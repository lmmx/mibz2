import re
W='/tmp/claude-0/s/453378708451/scratchpad/wave3/safety/stress/'
p=W+'src/placed/contiguous.rs'; s=open(p).read()
a=s.index("/// Fill an empty `own` from the shelf"); b=s.index("#[cfg_attr(\n    not(all(feature = \"front-ranks\", target_arch = \"x86_64\")),\n    allow(dead_code)\n)]\nimpl Shelf")
new='''
pub mod st {
    //! stress hooks: not for the library
    use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
    pub static ON: AtomicU32 = AtomicU32::new(0);
    pub static SEED: AtomicU64 = AtomicU64::new(1);
    pub static FORCE: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
    pub static HIT: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];
    /// most on the shelf by kind; blocks planned; second readings; bytes made by kind
    pub static CT: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];
    pub fn rnd() -> u64 {
        let mut z = SEED.fetch_add(0x9e3779b97f4a7c15, Relaxed);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn force(i: usize) -> bool {
        let p = FORCE[i].load(Relaxed);
        let y = p != 0 && rnd() % 1024 < u64::from(p);
        if y { HIT[i].fetch_add(1, Relaxed); }
        y
    }
    pub fn boom() { if force(5) { panic!("forced") } }
    /// garbage in the whole capacity, then any length
    pub fn foul<T: Copy>(v: &mut Vec<T>) {
        let r = rnd();
        if r % 4 == 0 {
            // another allocation, of any capacity
            let c = 1 + (rnd() as usize) % (2 * v.capacity());
            *v = Vec::with_capacity(c);
        }
        let c = v.capacity();
        let pat = [0u8, 0xFF, 0xA5, 0x01, 0x80, 0x7F][(rnd() % 6) as usize];
        // SAFETY: T is u8 or u32, any bits are a value, and the write is of the capacity
        unsafe {
            std::ptr::write_bytes(v.as_mut_ptr(), pat, c);
            if rnd() % 2 == 0 {
                let w = v.as_mut_ptr().cast::<u8>();
                for i in 0..c * std::mem::size_of::<T>() / 8 { w.add(8 * i).cast::<u64>().write_unaligned(r.wrapping_mul(2 * i as u64 + 1)) }
            }
            v.set_len(match rnd() % 4 { 0 => 0, 1 => c, 2 => c.min(1 + rnd() as usize % 4096), _ => rnd() as usize % (c + 1) });
        }
    }
}

fn borrow<T: Copy>(shelf: &Mutex<Vec<Vec<T>>>, own: &mut Vec<T>) {
    st::boom();
    if own.capacity() == 0 {
        let mut g = shelf.lock().unwrap_or_else(|e| e.into_inner());
        let n = g.len();
        if st::ON.load(Relaxed) == 0 {
            if let Some(v) = g.pop() { *own = v; }
        } else if n > 0 && st::rnd() % 8 != 0 {
            *own = g.swap_remove(st::rnd() as usize % n);
        } else if st::rnd() % 2 == 0 {
            *own = Vec::with_capacity(1 + st::rnd() as usize % 200_000);
            st::foul(own);
        }
    }
    st::boom();
}

fn give<T: Copy>(shelf: &Mutex<Vec<Vec<T>>>, own: &mut Vec<T>, k: usize) {
    if own.capacity() != 0 {
        let mut v = mem::take(own);
        if st::ON.load(Relaxed) != 0 { st::foul(&mut v); }
        let mut g = shelf.lock().unwrap_or_else(|e| e.into_inner());
        g.push(v);
        st::CT[k].fetch_max(g.len(), Relaxed);
        st::CT[8 + k].fetch_max(g.iter().map(|v| v.capacity()).sum::<usize>() * std::mem::size_of::<T>(), Relaxed);
    }
}

'''
s=s[:a]+new+s[b:]
def sub(x,y,c=1):
    global s
    assert s.count(x)==c,(x,s.count(x)); s=s.replace(x,y)
sub("give(&self.symbols, &mut syms.bytes);","give(&self.symbols, &mut syms.bytes, 0);")
sub("give(&self.strips, strips);","give(&self.strips, strips, 2);")
sub("give(&self.queues, queues);","give(&self.queues, queues, 1);")
sub("give(&shelf.symbols, &mut self.syms.bytes);","st::CT[4].fetch_add(1, Relaxed);\n        give(&shelf.symbols, &mut self.syms.bytes, 0);")
sub("give(&shelf.strips, &mut self.ranks.strips);","give(&shelf.strips, &mut self.ranks.strips, 2);")
sub("give(&shelf.queues, &mut self.scratch.rle);","give(&shelf.queues, &mut self.scratch.rle, 1);")
sub("give(&shelf.links, self.scratch.inverse.links());","give(&shelf.links, self.scratch.inverse.links(), 3);")
sub("                    if n >= 65_536 {\n                        let program","                    if n >= 65_536 && !st::force(6) {\n                        let program")
sub("shelf.refused.store(true, Relaxed);","shelf.refused.store(true, Relaxed);\n                            st::CT[5].fetch_add(1, Relaxed);")
open(p,'w').write(s)
p=W+'src/open.rs'; s=open(p).read()
sub("        shelf.build(&mut self.open.edges);\n","        use crate::placed::contiguous::st;\n        if st::force(0) { return None; }\n        shelf.build(&mut self.open.edges);\n        st::boom();\n")
sub("        shelf.seated(&mut ranks.strips);\n","        shelf.seated(&mut ranks.strips);\n        if st::force(1) { return None; }\n")
sub("        shelf.wired(work);\n","        if st::force(2) { return None; }\n        shelf.wired(work);\n        st::boom();\n        if st::force(3) { return None; }\n")
sub("        let (stats, root, bits) = built?;\n        let captured","        let (stats, root, bits) = built?;\n        if crate::placed::contiguous::st::force(4) { return None; }\n        let captured")
open(p,'w').write(s)
