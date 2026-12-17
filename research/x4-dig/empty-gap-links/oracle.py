"""oracle.py DIR: free-answer oracles (research only). With DIG_ORACLE set to `wire`, `chase`
or `both`, the first call on a block runs the real stage and caches its output; later calls copy
the cached output instead of running the stage (the copy is charged). Output stays checkable:
the driver compares every arm's output with `mibz2::decode`. Unset, the tree is v0.5.33."""
import sys
from pathlib import Path
d = Path(sys.argv[1])
def sub(path, old, new, count=1):
    p = d / path; s = p.read_text()
    assert s.count(old) == count, (path, old[:70], s.count(old))
    p.write_text(s.replace(old, new))
MOD = r'''
#[doc(hidden)]
pub mod oracle {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    pub fn mode() -> u8 {
        static M: OnceLock<u8> = OnceLock::new();
        *M.get_or_init(|| match std::env::var("DIG_ORACLE").as_deref() {
            Ok("wire") => 1, Ok("chase") => 2, Ok("both") => 3, Ok("iet") => 4, _ => 0 })
    }
    pub struct Wire { pub edges: Vec<u32>, pub extra: Vec<u32>, pub pred: Option<u32>,
        pub(crate) aa_bands: Vec<crate::open::interval_rle::AaBand>, pub aa_starts: [u32; 257] }
    pub struct Chase { pub segments: Vec<(u16, u16, u16)>, pub next_page: Vec<u16>, pub pages: Vec<u8> }
    pub fn wires() -> &'static Mutex<HashMap<u64, std::sync::Arc<Wire>>> { static C: OnceLock<Mutex<HashMap<u64, std::sync::Arc<Wire>>>> = OnceLock::new(); C.get_or_init(Default::default) }
    pub fn chases() -> &'static Mutex<HashMap<u64, std::sync::Arc<Chase>>> { static C: OnceLock<Mutex<HashMap<u64, std::sync::Arc<Chase>>>> = OnceLock::new(); C.get_or_init(Default::default) }
    pub struct Iet { pub arena: Vec<u32>, pub tape: Vec<u8>, pub nodes: u32, pub open_nodes: usize, pub steps: usize, pub spirals: bool, pub ret_start: [u32; 257] }
    pub fn iets() -> &'static Mutex<HashMap<u64, std::sync::Arc<Iet>>> { static C: OnceLock<Mutex<HashMap<u64, std::sync::Arc<Iet>>>> = OnceLock::new(); C.get_or_init(Default::default) }
    pub fn key(parts: &[u64]) -> u64 { let mut h = 0xcbf29ce484222325u64; for &p in parts { h ^= p; h = h.wrapping_mul(0x100000001b3).rotate_left(17); } h }
}
'''
p = d / "src/lib.rs"; p.write_text(p.read_text() + MOD)
# make interval_rle and AaBand visible to the oracle
# wire oracle in finish_with
old = "        if QUEUE && !wide && m >= 65_536 && xor {\n            self.predecessor = Some(wire_xor_edges::<CHUNK, STRIDE>("
new = """        let __om = crate::oracle::mode() & 1 != 0;
        let __key = if __om { crate::oracle::key(&[n as u64, p as u64, records.len() as u64, m as u64, self.rle_meta.enabled as u64, self.rle_meta.valid as u64, xor as u64, wide as u64, QUEUE as u64, bits as u64, records.iter().step_by(97).fold(0u64, |h, &r| h.wrapping_mul(31).wrapping_add(r as u64))]) } else { 0 };
        let __hit = if __om { crate::oracle::wires().lock().unwrap().get(&__key).cloned() } else { None };
        if let Some(w) = __hit {
            self.edges[..m as usize].copy_from_slice(&w.edges);
            self.extra.copy_from_slice(&w.extra);
            self.predecessor = w.pred;
            self.rle_meta.aa_bands.clear();
            self.rle_meta.aa_bands.extend_from_slice(&w.aa_bands);
            self.rle_meta.aa_band_starts = w.aa_starts;
        } else if QUEUE && !wide && m >= 65_536 && xor {
            self.predecessor = Some(wire_xor_edges::<CHUNK, STRIDE>("""
sub("src/open.rs", old, new)
old = "                stream[a] = end;\n            });\n        }\n"
new = """                stream[a] = end;
            });
        }
        if __om && !crate::oracle::wires().lock().unwrap().contains_key(&__key) {
            let w = crate::oracle::Wire { edges: self.edges[..m as usize].to_vec(), extra: self.extra.clone(), pred: self.predecessor,
                aa_bands: self.rle_meta.aa_bands.clone(), aa_starts: self.rle_meta.aa_band_starts };
            crate::oracle::wires().lock().unwrap().insert(__key, std::sync::Arc::new(w));
        }
"""
sub("src/open.rs", old, new)
# chase oracle in Program::record (called from capture); key from capture's arguments
sub("src/open/out_tail_tour/program.rs", "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;",
    "        let __key = crate::oracle::key(&[n as u64, m as u64, root as u64, bits as u64, o.lens.len() as u64, o.spelling.len() as u64, end as u64]);\n        self.record_or(__key, &mut o.edges[..m], root, bits, stop, n, pages, scratch)?;")
old = "    #[allow(clippy::too_many_arguments)]\n    fn record(\n"
new = """    #[allow(clippy::too_many_arguments)]
    fn record_or(&mut self, key: u64, links: &mut [u32], root: u32, bits: u32, stop: u32, n: usize, max_pages: usize, scratch: &mut Vec<u8>) -> Option<()> {
        if crate::oracle::mode() & 2 == 0 {
            return self.record(links, root, bits, stop, n, max_pages, scratch);
        }
        let hit = crate::oracle::chases().lock().unwrap().get(&key).cloned();
        if let Some(c) = hit {
            let bytes = max_pages.checked_mul(U16_PAGE_BYTES)?;
            if scratch.len() < bytes { scratch.reserve_exact(bytes - scratch.len()); scratch.resize(bytes, 0); }
            let top = scratch.len();
            scratch[top - c.pages.len()..].copy_from_slice(&c.pages);
            self.segments.clear();
            self.segments.extend_from_slice(&c.segments);
            self.arena.next_page.clear();
            self.arena.next_page.extend_from_slice(&c.next_page);
            return Some(());
        }
        self.record(links, root, bits, stop, n, max_pages, scratch)?;
        let used = self.arena.next_page.len().max(1) * U16_PAGE_BYTES;
        let top = scratch.len();
        let c = crate::oracle::Chase { segments: self.segments.clone(), next_page: self.arena.next_page.clone(), pages: scratch[top - used.min(top)..].to_vec() };
        crate::oracle::chases().lock().unwrap().insert(key, std::sync::Arc::new(c));
        Some(())
    }

    #[allow(clippy::too_many_arguments)]
    fn record(
"""
sub("src/open/out_tail_tour/program.rs", old, new)
sub("src/open/out_tail_tour/program.rs", "#![forbid(unsafe_code)]\n", "")
f = "src/open/endpoint/out_scratch_flat.rs"
old = """        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, flat_atom(s.byte));"""
new = """        let __om = crate::oracle::mode() & 4 != 0;
        let __key = if __om { crate::oracle::key(&[n as u64, ns as u64, stats.retained as u64, collect_meta as u64, L::STRIDE as u64, strips_raw.iter().step_by(31).fold(0u64, |h, &r| h.wrapping_mul(31).wrapping_add(r as u64))]) } else { 0 };
        let __hit = if __om { crate::oracle::iets().lock().unwrap().get(&__key).cloned() } else { None };
        if let Some(c) = __hit {
            e.a[..c.arena.len()].copy_from_slice(&c.arena);
            e.tape.v[..c.tape.len()].copy_from_slice(&c.tape);
            e.tape.stop = c.tape.len();
            e.nodes = c.nodes;
            stats.open_nodes = c.open_nodes;
            stats.steps = c.steps;
            stats.spirals = c.spirals;
            if collect_meta { rle_meta.ret_start = c.ret_start; }
        } else {
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, flat_atom(s.byte));"""
sub(f, old, new)
old = """        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
"""
new = """        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        if __om {
            let c = crate::oracle::Iet { arena: e.a[..L::STRIDE * e.nodes as usize].to_vec(), tape: e.tape.v[..e.tape.stop].to_vec(), nodes: e.nodes,
                open_nodes: stats.open_nodes, steps: stats.steps, spirals: stats.spirals, ret_start: rle_meta.ret_start };
            crate::oracle::iets().lock().unwrap().insert(__key, std::sync::Arc::new(c));
        }
        }
"""
sub(f, old, new)
print("oracle", d)
