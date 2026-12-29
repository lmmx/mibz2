"""Add per-stage laps to a throwaway worktree."""

from pathlib import Path
import sys
wt=Path(sys.argv[1])
def rep(f,o,n,c=1):
    p=wt/f;t=p.read_text();assert t.count(o)==c,(f,o[:70],t.count(o));p.write_text(t.replace(o,n))
(wt/'src/laps.rs').write_text('''//! research only
#![allow(static_mut_refs, missing_docs)]
pub const N: usize = 14;
pub static mut ACC: [u64; N] = [0; N];
pub static mut CNT: [u64; 8] = [0; 8];
pub static mut ROWS: Vec<([u64; N], [u64; 8])> = Vec::new();
static mut LAST: u64 = 0;
#[inline(always)]
pub fn now() -> u64 { unsafe { core::arch::x86_64::_mm_lfence(); core::arch::x86_64::_rdtsc() } }
#[inline(never)]
pub fn lap(i: usize) { let t = now(); unsafe { ACC[i] += t - LAST; LAST = t; } }
#[inline(never)]
pub fn start() { unsafe { ACC = [0; N]; CNT = [0; 8]; LAST = now(); } }
pub fn cnt(i: usize, v: u64) { unsafe { CNT[i] = v; } }
pub fn done() { unsafe { ROWS.push((ACC, CNT)); } }
''')
t=(wt/'src/lib.rs').read_text(); i=t.index('\npub mod bits;')
(wt/'src/lib.rs').write_text(t[:i]+'\n#[doc(hidden)]\n#[allow(unsafe_code)]\npub mod laps;'+t[i:])
c='src/placed/contiguous.rs'
rep(c,'        let mut br = Bits::at(item_window(data, bit), bit);\n        let (CompactItem','        crate::laps::start();\n        let mut br = Bits::at(item_window(data, bit), bit);\n        let (CompactItem')
rep(c,'        let s = &mut self.scratch;\n','        crate::laps::lap(0);\n        crate::laps::cnt(0, b.syms.bytes.len() as u64);\n        let s = &mut self.scratch;\n')
rep(c,'            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n','            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n            crate::laps::lap(1);\n            crate::laps::cnt(1, s.runs.records().len() as u64);\n')
rep(c,'                    if buf.finish(dst, k)? != stored {\n                        return None;\n                    }\n','                    crate::laps::lap(12);\n                    if buf.finish(dst, k)? != stored {\n                        return None;\n                    }\n                    crate::laps::lap(10);\n                    crate::laps::cnt(7, dst.len() as u64);\n                    crate::laps::done();\n')
o='src/open.rs'
rep(o,'''        self.open.rle_meta.enabled = true;
        let built = self.open.construct_capped::<true, true>(
            recs,
            records_injective(recs),
''','''        self.open.rle_meta.enabled = true;
        crate::laps::lap(11);
        let inj = records_injective(recs);
        crate::laps::lap(2);
        let built = self.open.construct_capped::<true, true>(
            recs,
            inj,
''')
rep(o,'''        let (stats, root, bits) = built?;
        let captured = plan''','''        let (stats, root, bits) = built?;
        crate::laps::lap(7);
        crate::laps::cnt(2, stats.retained as u64);
        crate::laps::cnt(3, stats.thick as u64);
        crate::laps::cnt(4, stats.steps as u64);
        crate::laps::cnt(5, stats.bands as u64);
        crate::laps::cnt(6, self.open.lens.len() as u64);
        let captured = plan''')
rep(o,'''        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }
        #[cfg(feature = "trace")]''','''        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }
        crate::laps::lap(3);
        #[cfg(feature = "trace")]''')
rep(o,'        stats.bands = self.bands.len();\n','        stats.bands = self.bands.len();\n        crate::laps::lap(6);\n')
f='src/open/endpoint/out_scratch_flat.rs'
t=(wt/f).read_text(); j=t.index('fn induced_out_scratch_flat_with<L'); h,b=t[:j],t[j:]
a='        let (mut remaining, mut steps) = (n, 0);\n'; k=b.index(a); b=b[:k]+'        crate::laps::lap(4);\n'+b[k:]
a='        let live_nodes_words = L::STRIDE * e.nodes as usize;\n'; k=b.index(a); b=b[:k]+'        crate::laps::lap(5);\n'+b[k:]
(wt/f).write_text(h+b)
g='src/open/out_tail_tour/program.rs'
rep(g,'        if end == 0 || end > 2 * n ||','        crate::laps::lap(8);\n        if end == 0 || end > 2 * n ||')
rep(g,'        // Reuse the previous job','        crate::laps::lap(9);\n        // Reuse the previous job')
(wt/'examples/laps.rs').write_text('''#![allow(static_mut_refs)]
fn main(){let a:Vec<String>=std::env::args().collect();let d=std::fs::read(&a[1]).unwrap();let reps:usize=a[2].parse().unwrap();
let cap:usize=a[3].parse().unwrap();let mut out=vec![1u8;cap];
let mut best:Vec<([u64;14],[u64;8])>=vec![];
for r in 0..=reps{unsafe{mibz2::laps::ROWS.clear();}
let t=std::time::Instant::now();let n=mibz2::placed::contiguous::try_decode_into(&d,&mut out,1).expect("route");
eprintln!("rep {r} {n} {:.1} ms",t.elapsed().as_secs_f64()*1e3);
if r==0{continue}
let rows=unsafe{&mibz2::laps::ROWS};
if best.is_empty(){best=rows.clone();}else{for(b,x)in best.iter_mut().zip(rows){for i in 0..14{b.0[i]=b.0[i].min(x.0[i]);}}}}
for(a,c)in &best{let s:Vec<String>=a.iter().chain(c.iter()).map(|x|x.to_string()).collect();println!("{}",s.join("\\t"));}}
''')
