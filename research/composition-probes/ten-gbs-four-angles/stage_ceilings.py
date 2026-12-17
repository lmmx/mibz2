"""Stage an isolated copy of the repo at /tmp/ten-gbs-ceilings and patch in
the Phase 1 whole-decoder oracle-ceiling hooks and examples/ceilings.rs.
Leaves the main repository's src/ completely untouched.
"""
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DEST = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/ten-gbs-ceilings")

ORACLE_MOD = r'''
/// Research only (ten-gbs-four-angles): whole-decoder oracle ceiling harness.
#[doc(hidden)]
pub mod ceiling_oracle {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};

    pub const MODE_BASE: u8 = 0;
    pub const MODE_RECORD: u8 = 1;
    pub const MODE_O1_FREE_ALL_OPEN: u8 = 2;
    pub const MODE_O1B_FREE_CONSTRUCT_KEEP_CHASE: u8 = 3;
    pub const MODE_O2A_FREE_CHASE_ONLY: u8 = 4;
    pub const MODE_O2B_PAIR_Q1: u8 = 5;
    pub const MODE_O2C_PAIR_Q2: u8 = 6;
    pub const MODE_O3A_WRITE_ORD: u8 = 7;
    pub const MODE_O3B_WRITE_NT: u8 = 8;

    pub static MODE: AtomicU8 = AtomicU8::new(MODE_BASE);
    pub static PREFAULT: AtomicU8 = AtomicU8::new(0);

    pub fn mode() -> u8 {
        MODE.load(Ordering::Relaxed)
    }

    pub struct RecBlock {
        pub n: usize,
        pub m: usize,
        pub root: u32,
        pub bits: u32,
        pub edited_len: usize,
        pub edges: Mutex<Vec<u32>>,
        pub slots: Vec<[u8; 16]>,
        pub widths: Vec<u8>,
        pub long: Vec<u8>,
        pub tape: Vec<u8>,
        pub segments: Vec<(u16, u16, u16)>,
        pub next_page: Vec<u16>,
        // Q1 pair-doubled
        pub q1_edges: Mutex<Vec<u32>>,
        pub q1_slots: Vec<[u8; 16]>,
        pub q1_widths: Vec<u8>,
        pub q1_bits: u32,
        // Q2 pair-doubled
        pub q2_edges: Mutex<Vec<u32>>,
        pub q2_slots: Vec<[u8; 16]>,
        pub q2_widths: Vec<u8>,
        pub q2_bits: u32,
    }

    static STORE_MUT: OnceLock<Mutex<HashMap<u64, Arc<RecBlock>>>> = OnceLock::new();
    static STORE_RO: OnceLock<HashMap<u64, Arc<RecBlock>>> = OnceLock::new();

    pub fn record_insert(bit: u64, rec: RecBlock) {
        let m = STORE_MUT.get_or_init(|| Mutex::new(HashMap::new()));
        m.lock().unwrap().insert(bit, Arc::new(rec));
    }

    pub fn freeze_store() -> (usize, usize, usize, usize, usize) {
        let m = STORE_MUT.get_or_init(|| Mutex::new(HashMap::new()));
        let map = std::mem::take(&mut *m.lock().unwrap());
        let len = map.len();
        let mut tot_bytes = 0usize;
        let mut tot_m = 0usize;
        let mut tot_q1 = 0usize;
        let mut tot_q2 = 0usize;
        for rec in map.values() {
            tot_bytes += rec.edited_len;
            tot_m += rec.m;
            tot_q1 += count_cycle_visits(&rec.q1_edges.lock().unwrap(), rec.root, rec.q1_bits);
            tot_q2 += count_cycle_visits(&rec.q2_edges.lock().unwrap(), rec.root, rec.q2_bits);
        }
        let _ = STORE_RO.set(map);
        (len, tot_bytes, tot_m, tot_q1, tot_q2)
    }

    fn count_cycle_visits(edges: &[u32], root: u32, bits: u32) -> usize {
        let mask = (1u32 << bits) - 1;
        let mut cur = root;
        let mut steps = 0usize;
        loop {
            cur = edges[cur as usize] & mask;
            steps += 1;
            if cur == root || steps > edges.len() {
                break;
            }
        }
        steps
    }

    pub fn get(bit: u64) -> Option<&'static Arc<RecBlock>> {
        STORE_RO.get()?.get(&bit)
    }

    /// Selective pair-doubling on wired edges (exact for chase_pages with N=96 anchors).
    /// Merges (c0, c1) when both are inline, len0 + len1 <= 16, next is not an anchor,
    /// and new code fits within stop = (u32::MAX >> bits).min(u16::MAX).
    pub fn pair_double(
        edges: &[u32],
        slots: &[[u8; 16]],
        widths: &[u8],
        root: u32,
        bits: u32,
        rounds: usize,
    ) -> (Vec<u32>, Vec<[u8; 16]>, Vec<u8>, u32) {
        const N_ANCH: usize = 96;
        let m = edges.len();
        let mask = (1u32 << bits) - 1;
        let stop = (u32::MAX >> bits).min(u16::MAX as u32) as usize;
        let mut is_anchor = vec![false; m];
        for i in 0..N_ANCH {
            let a = (root as usize + i * m / N_ANCH) % m;
            is_anchor[a] = true;
        }
        let mut cur_edges = edges.to_vec();
        let mut cur_slots = slots.to_vec();
        let mut cur_widths = widths.to_vec();
        let mut pair_map: HashMap<u32, u32> = HashMap::new();
        for _ in 0..rounds {
            let mut next_edges = cur_edges.clone();
            for j in 0..m {
                let e0 = cur_edges[j];
                let nxt = (e0 & mask) as usize;
                if nxt == j || is_anchor[nxt] {
                    continue;
                }
                let c0 = (e0 >> bits) as usize;
                let l0 = cur_widths[c0];
                if l0 == 0xFF || l0 == 0 {
                    continue;
                }
                let e1 = cur_edges[nxt];
                let c1 = (e1 >> bits) as usize;
                let l1 = cur_widths[c1];
                if l1 == 0xFF || l1 == 0 {
                    continue;
                }
                let tot = l0 as usize + l1 as usize;
                if tot > 16 {
                    continue;
                }
                let key = ((c0 as u32) << 16) | (c1 as u32);
                let new_code = if let Some(&existing) = pair_map.get(&key) {
                    existing
                } else {
                    if cur_widths.len() >= stop {
                        continue;
                    }
                    let mut arr = [0u8; 16];
                    arr[..l0 as usize].copy_from_slice(&cur_slots[c0][..l0 as usize]);
                    arr[l0 as usize..tot].copy_from_slice(&cur_slots[c1][..l1 as usize]);
                    let id = cur_widths.len() as u32;
                    cur_slots.push(arr);
                    cur_widths.push(tot as u8);
                    pair_map.insert(key, id);
                    id
                };
                let nxt2 = e1 & mask;
                next_edges[j] = (new_code << bits) | nxt2;
            }
            cur_edges = next_edges;
        }
        (cur_edges, cur_slots, cur_widths, bits)
    }

    pub fn write_floor_ord(dst: &mut [u8]) {
        static SRC: [u8; 65536] = [0x5Au8; 65536];
        let mut off = 0;
        let n = dst.len();
        while off + 65536 <= n {
            dst[off..off + 65536].copy_from_slice(&SRC);
            off += 65536;
        }
        if off < n {
            dst[off..].copy_from_slice(&SRC[..n - off]);
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn write_floor_nt_avx2(dst: &mut [u8]) {
        use std::arch::x86_64::*;
        let n = dst.len();
        let mut ptr = dst.as_mut_ptr();
        let end = ptr.add(n);
        let align_off = (32 - (ptr as usize & 31)) & 31;
        let head = align_off.min(n);
        for i in 0..head {
            *ptr.add(i) = 0x5A;
        }
        ptr = ptr.add(head);
        let v = _mm256_set1_epi8(0x5A);
        while ptr.add(128) <= end {
            _mm256_stream_si256(ptr as *mut __m256i, v);
            _mm256_stream_si256(ptr.add(32) as *mut __m256i, v);
            _mm256_stream_si256(ptr.add(64) as *mut __m256i, v);
            _mm256_stream_si256(ptr.add(96) as *mut __m256i, v);
            ptr = ptr.add(128);
        }
        while ptr.add(32) <= end {
            _mm256_stream_si256(ptr as *mut __m256i, v);
            ptr = ptr.add(32);
        }
        while ptr < end {
            *ptr = 0x5A;
            ptr = ptr.add(1);
        }
        _mm_sfence();
    }

    pub fn write_floor_nt(dst: &mut [u8]) {
        #[cfg(target_arch = "x86_64")]
        if crate::Kernels::detect().avx2 {
            // SAFETY: AVX2 detected; slice is valid writable memory.
            unsafe { write_floor_nt_avx2(dst) };
            return;
        }
        write_floor_ord(dst);
    }

    pub fn attempt(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
        crate::placed::contiguous::budget::attempt_budget(
            data,
            workers,
            crate::placed::contiguous::MAX_OUTPUT,
        )
    }

    pub fn attempt_into(data: &[u8], dst: &mut [u8], workers: usize) -> Option<usize> {
        crate::placed::contiguous::try_decode_into(data, dst, workers)
    }
}
'''

DRIVER = r'''//! Phase 1 whole-decoder oracle-ceiling screen on Wikidata x4 (research only).
use mibz2::ceiling_oracle as co;
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Tv { s: i64, us: i64 }
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Ru { utime: Tv, stime: Tv, rest: [i64; 14] }
extern "C" { fn getrusage(who: i32, r: *mut Ru) -> i32; }
fn ru() -> Ru {
    let mut r = Ru::default();
    unsafe { getrusage(0, &mut r) };
    r
}
fn us(t: Tv) -> f64 { t.s as f64 * 1e6 + t.us as f64 }

struct Sample {
    api_ms: f64,
    user_ms: f64,
    sys_ms: f64,
    cpu_ms: f64,
    minflt: i64,
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { 0.5 * (v[n / 2 - 1] + v[n / 2]) }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let file = &args[1];
    let repeat: usize = args[2].parse().unwrap();
    let workers: usize = args[3].parse().unwrap();
    let rounds: usize = args[4].parse().unwrap();

    let one = std::fs::read(file).unwrap();
    let data: Vec<u8> = (0..repeat).flat_map(|_| one.iter().copied()).collect();

    eprintln!("Computing reference via mibz2::decode_parallel...");
    let reference = mibz2::decode_parallel(&data, workers).unwrap();
    let ref_len = reference.len();
    let ref_crc = mibz2::crc::crc32(&reference, mibz2::Kernels::detect());
    eprintln!("Reference: {} bytes, crc={:#010x}", ref_len, ref_crc);

    // Record all Open blocks (untimed)
    eprintln!("Recording Open blocks + Q1/Q2 pair-doubled maps...");
    co::MODE.store(co::MODE_RECORD, std::sync::atomic::Ordering::Relaxed);
    let (rec_out, w_used) = co::attempt(&data, workers).expect("record attempt");
    assert_eq!(rec_out, reference, "record mismatch");
    drop(rec_out);
    let (n_rec, tot_bytes, tot_m, tot_q1, tot_q2) = co::freeze_store();
    eprintln!(
        "Recorded {} Open blocks (workers={}): base {:.2} B/visit ({} visits), Q1 {:.2} B/visit ({} visits, {:.1}% cut), Q2 {:.2} B/visit ({} visits, {:.1}% cut)",
        n_rec, w_used,
        tot_bytes as f64 / tot_m as f64, tot_m,
        tot_bytes as f64 / tot_q1 as f64, tot_q1, (1.0 - tot_q1 as f64 / tot_m as f64) * 100.0,
        tot_bytes as f64 / tot_q2 as f64, tot_q2, (1.0 - tot_q2 as f64 / tot_m as f64) * 100.0,
    );

    let arms: &[(&str, u8, u8, bool)] = &[
        ("BASE",                    co::MODE_BASE,                           0, true),
        ("O1_FREE_ALL_OPEN",        co::MODE_O1_FREE_ALL_OPEN,               0, true),
        ("O1B_FREE_CONSTRUCT_ONLY", co::MODE_O1B_FREE_CONSTRUCT_KEEP_CHASE,  0, true),
        ("O2A_FREE_CHASE_ONLY",     co::MODE_O2A_FREE_CHASE_ONLY,            0, true),
        ("O2B_PAIR_Q1",             co::MODE_O2B_PAIR_Q1,                    0, true),
        ("O2C_PAIR_Q2",             co::MODE_O2C_PAIR_Q2,                    0, true),
        ("O3A_WRITE_FLOOR_ORD",     co::MODE_O3A_WRITE_ORD,                  0, false),
        ("O3B_WRITE_FLOOR_NT",      co::MODE_O3B_WRITE_NT,                   0, false),
        ("O3C_PREFAULT_BASE",       co::MODE_BASE,                           1, true),
        ("O3D_PREFAULT_ORD",        co::MODE_O3A_WRITE_ORD,                  1, false),
        ("O3E_PREFAULT_NT",         co::MODE_O3B_WRITE_NT,                   1, false),
    ];

    let mut prefault_buf = vec![0u8; ref_len];

    // Verify exactness of every exact arm BEFORE timing
    for &(name, mode, pf, exact) in arms {
        co::MODE.store(mode, std::sync::atomic::Ordering::Relaxed);
        if pf == 0 {
            let (out, _) = co::attempt(&data, workers).expect(name);
            assert_eq!(out.len(), ref_len, "len mismatch on {name}");
            if exact {
                assert!(out == reference, "EXACT BYTE MISMATCH on {name}");
            }
            drop(out);
        } else {
            let n = co::attempt_into(&data, &mut prefault_buf, workers).expect(name);
            assert_eq!(n, ref_len, "len mismatch on {name}");
            if exact {
                assert!(prefault_buf == reference, "EXACT BYTE MISMATCH on {name}");
            }
        }
        eprintln!("verified {name:24} (exact={exact})");
    }
    drop(reference);

    let mut results: Vec<Vec<Sample>> = (0..arms.len()).map(|_| Vec::new()).collect();
    for r in 0..rounds {
        for k in 0..arms.len() {
            let idx = (k + r) % arms.len();
            let (name, mode, pf, _) = arms[idx];
            co::MODE.store(mode, std::sync::atomic::Ordering::Relaxed);
            if pf == 0 {
                let r0 = ru();
                let t0 = Instant::now();
                let (out, _) = co::attempt(&data, workers).expect(name);
                let api_ms = t0.elapsed().as_secs_f64() * 1e3;
                let r1 = ru();
                std::hint::black_box(out.len());
                drop(out);
                let user_ms = (us(r1.utime) - us(r0.utime)) / 1e3;
                let sys_ms = (us(r1.stime) - us(r0.stime)) / 1e3;
                let minflt = r1.rest[4] - r0.rest[4];
                results[idx].push(Sample { api_ms, user_ms, sys_ms, cpu_ms: user_ms + sys_ms, minflt });
            } else {
                let r0 = ru();
                let t0 = Instant::now();
                let n = co::attempt_into(&data, &mut prefault_buf, workers).expect(name);
                let api_ms = t0.elapsed().as_secs_f64() * 1e3;
                let r1 = ru();
                std::hint::black_box(n);
                let user_ms = (us(r1.utime) - us(r0.utime)) / 1e3;
                let sys_ms = (us(r1.stime) - us(r0.stime)) / 1e3;
                let minflt = r1.rest[4] - r0.rest[4];
                results[idx].push(Sample { api_ms, user_ms, sys_ms, cpu_ms: user_ms + sys_ms, minflt });
            }
        }
    }

    let base_cpu = median(results[0].iter().map(|s| s.cpu_ms).collect());
    let base_api = median(results[0].iter().map(|s| s.api_ms).collect());
    let base_pf_cpu = median(results[8].iter().map(|s| s.cpu_ms).collect());

    println!("\n=== Whole-Decoder Oracle Ceilings (wikidata x{repeat}, W={workers}, rounds={rounds}) ===");
    println!("{:<25} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9} {:>9}",
        "ARM", "api_ms", "cpu_ms", "user_ms", "sys_ms", "minflt", "dCPU%", "ratio");
    for (idx, &(name, _, pf, _)) in arms.iter().enumerate() {
        let v = &results[idx];
        let api = median(v.iter().map(|s| s.api_ms).collect());
        let cpu = median(v.iter().map(|s| s.cpu_ms).collect());
        let user = median(v.iter().map(|s| s.user_ms).collect());
        let sys = median(v.iter().map(|s| s.sys_ms).collect());
        let flt = median(v.iter().map(|s| s.minflt as f64).collect());
        let ref_c = if pf == 1 { base_pf_cpu } else { base_cpu };
        let dcpu = (cpu - ref_c) / ref_c * 100.0;
        let ratio = cpu / ref_c;
        println!("{:<25} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.0} {:>+8.2}% {:>8.4}x",
            name, api, cpu, user, sys, flt, dcpu, ratio);
    }
    println!("\nBASE api_ms={:.1} cpu_ms={:.1}  |  PREFAULT_BASE cpu_ms={:.1}", base_api, base_cpu, base_pf_cpu);
}
'''

def patch(path: Path, old: str, new: str):
    txt = path.read_text()
    c = txt.count(old)
    if c != 1:
        raise RuntimeError(f"{path}: expected 1 occurrence, got {c} for:\n{old[:160]}")
    path.write_text(txt.replace(old, new, 1))

def main():
    if DEST.exists():
        shutil.rmtree(DEST)
    DEST.mkdir(parents=True)
    for item in ["Cargo.toml", "Cargo.lock", "src", "examples", "tests", "benches", "rust-toolchain.toml"]:
        src = ROOT / item
        dst = DEST / item
        if src.is_dir():
            shutil.copytree(src, dst)
        elif src.exists():
            shutil.copy2(src, dst)
    (DEST / "examples" / "ceilings.rs").write_text(DRIVER)

    # 1. Expose ceiling_oracle module in src/lib.rs
    patch(DEST / "src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + ORACLE_MOD)

    # 2. Allow Program to support zero-copy oracle reference and record/replay
    patch(
        DEST / "src/open/out_tail_tour/program.rs",
        '''#[derive(Default)]
pub(crate) struct Program {
    pub(crate) len: usize,
    arena: Arena,
    // Each descriptor is a segment in final order. The page links already
    // exist. Keeping the first, last and tail count avoids a page rescan.
    segments: Vec<(u16, u16, u16)>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
}''',
        '''#[derive(Default)]
pub(crate) struct Program {
    pub(crate) len: usize,
    pub(crate) oracle_ref: Option<std::sync::Arc<crate::ceiling_oracle::RecBlock>>,
    arena: Arena,
    // Each descriptor is a segment in final order. The page links already
    // exist. Keeping the first, last and tail count avoids a page rescan.
    segments: Vec<(u16, u16, u16)>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
}'''
    )

    patch(
        DEST / "src/open/out_tail_tour/program.rs",
        '''    pub(crate) fn reset(&mut self) {
        self.len = 0;
    }''',
        '''    pub(crate) fn reset(&mut self) {
        self.len = 0;
        self.oracle_ref = None;
    }

    pub(crate) fn set_oracle_all(&mut self, rec: std::sync::Arc<crate::ceiling_oracle::RecBlock>) -> usize {
        self.len = rec.edited_len;
        self.oracle_ref = Some(rec);
        self.len
    }

    pub(crate) fn chase_from_oracle(
        &mut self,
        rec: &std::sync::Arc<crate::ceiling_oracle::RecBlock>,
        scratch: &mut Vec<u8>,
        qmode: u8,
    ) -> Option<usize> {
        let (mtx, bits) = match qmode {
            1 => (&rec.q1_edges, rec.q1_bits),
            2 => (&rec.q2_edges, rec.q2_bits),
            _ => (&rec.edges, rec.bits),
        };
        let mut guard = mtx.lock().unwrap();
        let m = guard.len();
        let pages = m / PAGE_CODES + N + 2;
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        self.record(&mut guard[..m], rec.root, bits, stop, rec.n, pages, scratch)?;
        drop(guard);
        self.oracle_ref = Some(std::sync::Arc::clone(rec));
        self.len = rec.edited_len;
        Some(self.len)
    }'''
    )

    patch(
        DEST / "src/open/out_tail_tour/program.rs",
        '''        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        // Reuse the previous job's vector allocations in this decoder.
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.len = end;''',
        '''        let cmode = crate::ceiling_oracle::mode();
        if cmode == crate::ceiling_oracle::MODE_RECORD {
            let saved_edges = o.edges[..m].to_vec();
            let saved_slots = o.inline16.clone();
            let saved_widths = o.lens.clone();
            let saved_long = o.spelling.clone();
            self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
            let (q1_edges, q1_slots, q1_widths, q1_bits) =
                crate::ceiling_oracle::pair_double(&saved_edges, &saved_slots, &saved_widths, root, bits, 1);
            let (q2_edges, q2_slots, q2_widths, q2_bits) =
                crate::ceiling_oracle::pair_double(&saved_edges, &saved_slots, &saved_widths, root, bits, 2);
            self.oracle_ref = Some(std::sync::Arc::new(crate::ceiling_oracle::RecBlock {
                n, m, root, bits, edited_len: end,
                edges: std::sync::Mutex::new(saved_edges),
                slots: saved_slots, widths: saved_widths, long: saved_long,
                tape: scratch.clone(), segments: self.segments.clone(), next_page: self.arena.next_page.clone(),
                q1_edges: std::sync::Mutex::new(q1_edges), q1_slots, q1_widths, q1_bits,
                q2_edges: std::sync::Mutex::new(q2_edges), q2_slots, q2_widths, q2_bits,
            }));
            std::mem::swap(&mut self.slots, &mut o.inline16);
            std::mem::swap(&mut self.widths, &mut o.lens);
            std::mem::swap(&mut self.long, &mut o.spelling);
            self.len = end;
        } else {
            self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
            // Reuse the previous job's vector allocations in this decoder.
            std::mem::swap(&mut self.slots, &mut o.inline16);
            std::mem::swap(&mut self.widths, &mut o.lens);
            std::mem::swap(&mut self.long, &mut o.spelling);
            self.len = end;
        }'''
    )

    # Make Program::finish handle oracle modes cleanly
    patch(
        DEST / "src/open/out_tail_tour/program.rs",
        '''    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() {
            return None;
        }
        self.emit(scratch, dst, kernels)
    }''',
        '''    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() {
            return None;
        }
        let cmode = crate::ceiling_oracle::mode();
        if cmode == crate::ceiling_oracle::MODE_O3A_WRITE_ORD {
            crate::ceiling_oracle::write_floor_ord(dst);
            return Some(0);
        }
        if cmode == crate::ceiling_oracle::MODE_O3B_WRITE_NT {
            crate::ceiling_oracle::write_floor_nt(dst);
            return Some(0);
        }
        if let Some(rec) = &self.oracle_ref {
            if cmode == crate::ceiling_oracle::MODE_O1_FREE_ALL_OPEN
                || cmode == crate::ceiling_oracle::MODE_O2A_FREE_CHASE_ONLY
            {
                return emit_with(&rec.segments, &rec.next_page, &rec.slots, &rec.widths, &rec.long, rec.edited_len, &rec.tape, dst, kernels);
            }
            if cmode == crate::ceiling_oracle::MODE_O1B_FREE_CONSTRUCT_KEEP_CHASE {
                return emit_with(&self.segments, &self.arena.next_page, &rec.slots, &rec.widths, &rec.long, rec.edited_len, scratch, dst, kernels);
            }
            if cmode == crate::ceiling_oracle::MODE_O2B_PAIR_Q1 {
                return emit_with(&self.segments, &self.arena.next_page, &rec.q1_slots, &rec.q1_widths, &rec.long, rec.edited_len, scratch, dst, kernels);
            }
            if cmode == crate::ceiling_oracle::MODE_O2C_PAIR_Q2 {
                return emit_with(&self.segments, &self.arena.next_page, &rec.q2_slots, &rec.q2_widths, &rec.long, rec.edited_len, scratch, dst, kernels);
            }
        }
        self.emit(scratch, dst, kernels)
    }'''
    )

    # Add free function emit_with mirroring Program::emit/spell identically
    patch(
        DEST / "src/open/out_tail_tour/program.rs",
        '''#[cfg(test)]
mod checks;''',
        '''#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn emit_with(
    segments: &[(u16, u16, u16)],
    next_page: &[u16],
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    expected_len: usize,
    scratch: &[u8],
    dst: &mut [u8],
    k: Kernels,
) -> Option<u32> {
    let mut d = 0;
    let mut at = 0;
    let mut sum = !0;
    for &(first, last, count) in segments {
        let mut p = first;
        loop {
            let words = if p == last { count as usize } else { PAGE_CODES };
            let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
            let raw = scratch.get(start..start + words * 2)?;
            d += spell_with(slots, widths, long, raw, dst.get_mut(d..)?)?;
            if d - at >= TILE {
                sum = crc::update_with(sum, &dst[at..d], k);
                at = d;
            }
            if p == last { break; }
            p = next_page[usize::from(p)];
        }
    }
    sum = crc::update_with(sum, &dst[at..d], k);
    (d == expected_len).then_some(!sum)
}

#[inline(never)]
fn spell_with(
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    page: &[u8],
    dst: &mut [u8],
) -> Option<usize> {
    let mut low = [0u8; 32];
    let mut d = 0usize;
    let mut pos = 0usize;
    'groups: while pos + 32 <= page.len() && d + 16 * INLINE <= dst.len() {
        let raw: &[u8; 32] = page[pos..pos + 32].try_into().unwrap();
        let mut codes = [0u16; 16];
        for q in 0..4 {
            let v = u64::from_le_bytes(raw[q * 8..q * 8 + 8].try_into().unwrap());
            codes[q * 4] = v as u16;
            codes[q * 4 + 1] = (v >> 16) as u16;
            codes[q * 4 + 2] = (v >> 32) as u16;
            codes[q * 4 + 3] = (v >> 48) as u16;
        }
        let mut mask = 0u32;
        for i in 0..16 {
            low[i] = codes[i] as u8;
            mask |= u32::from(codes[i] >= 256) << i;
        }
        let mut prev = 0;
        while mask != 0 {
            let i = mask.trailing_zeros() as usize;
            dst[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
            d += i - prev;
            let w = usize::from(codes[i]);
            let len = widths[w];
            if len == LONG {
                let bytes = long_word(&slots[w], long);
                dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
                d += bytes.len();
                if d + (15 - i) * INLINE > dst.len() {
                    pos += 2 * (i + 1);
                    break 'groups;
                }
            } else {
                dst[d..d + INLINE].copy_from_slice(&slots[w]);
                d += usize::from(len);
            }
            prev = i + 1;
            mask &= mask - 1;
        }
        if prev < 16 {
            dst[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
            d += 16 - prev;
        }
        pos += 32;
    }
    for pair in page[pos..].chunks_exact(2) {
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        let len = widths[w];
        let bytes = if len == LONG {
            long_word(&slots[w], long)
        } else {
            &slots[w][..usize::from(len)]
        };
        dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
        d += bytes.len();
    }
    Some(d)
}

#[cfg(test)]
mod checks;'''
    )

    # 3. Expose next_page as pub(super) in out_tail_tour.rs and allow taken <= m for Q1/Q2 doubled maps
    patch(
        DEST / "src/open/out_tail_tour.rs",
        "pub(super) struct Arena {\n    next_page: Vec<u16>,\n}",
        "pub(super) struct Arena {\n    pub(super) next_page: Vec<u16>,\n}",
    )
    patch(
        DEST / "src/open/out_tail_tour.rs",
        '''        if taken != m {
            return None;
        }''',
        '''        let cmode = crate::ceiling_oracle::mode();
        let doubled = cmode == crate::ceiling_oracle::MODE_O2B_PAIR_Q1
            || cmode == crate::ceiling_oracle::MODE_O2C_PAIR_Q2;
        if !doubled && taken != m {
            return None;
        }'''
    )

    # 4. Patch try_program in src/open.rs to support O2A/O2B/O2C/O1/O1B cleanly
    patch(
        DEST / "src/open.rs",
        '''    pub(crate) fn try_program(
        &mut self,
        runs: &Runs,
        n: usize,
        p: u32,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<usize> {''',
        '''    pub(crate) fn try_program_at(
        &mut self,
        bit: u64,
        runs: &Runs,
        n: usize,
        p: u32,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<usize> {
        let cmode = crate::ceiling_oracle::mode();
        if cmode == crate::ceiling_oracle::MODE_O1_FREE_ALL_OPEN {
            if let Some(rec) = crate::ceiling_oracle::get(bit) {
                return Some(plan.set_oracle_all(std::sync::Arc::clone(rec)));
            }
        }
        if cmode == crate::ceiling_oracle::MODE_O1B_FREE_CONSTRUCT_KEEP_CHASE {
            if let Some(rec) = crate::ceiling_oracle::get(bit) {
                return plan.chase_from_oracle(rec, scratch, 0);
            }
        }
        let recs = runs.records();
        let cap = Self::cap(recs.len(), n, p)?;
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {
            return None;
        }
        self.open.rle_meta.enabled = true;
        let built = self.open.construct_capped::<true, true>(
            recs,
            records_injective(recs),
            n as u32,
            p,
            LIMIT,
            cap,
            work,
            k.avx2,
        );
        self.open.rle_meta.enabled = false;
        let (stats, root, bits) = built?;
        if cmode == crate::ceiling_oracle::MODE_O2A_FREE_CHASE_ONLY {
            let _ = interval_rle::edited_length(&mut self.open, n, stats.retained, root, bits)?;
            if let Some(rec) = crate::ceiling_oracle::get(bit) {
                return Some(plan.set_oracle_all(std::sync::Arc::clone(rec)));
            }
        }
        if cmode == crate::ceiling_oracle::MODE_O2B_PAIR_Q1 || cmode == crate::ceiling_oracle::MODE_O2C_PAIR_Q2 {
            let _ = interval_rle::edited_length(&mut self.open, n, stats.retained, root, bits)?;
            if let Some(rec) = crate::ceiling_oracle::get(bit) {
                let qm = if cmode == crate::ceiling_oracle::MODE_O2B_PAIR_Q1 { 1 } else { 2 };
                return plan.chase_from_oracle(rec, scratch, qm);
            }
        }
        let len = plan.capture(&mut self.open, n, stats.retained, root, bits, scratch)?;
        if cmode == crate::ceiling_oracle::MODE_RECORD {
            if let Some(rec) = plan.oracle_ref.take() {
                let r = std::sync::Arc::try_unwrap(rec).ok().unwrap();
                crate::ceiling_oracle::record_insert(bit, r);
            }
        }
        Some(len)
    }

    pub(crate) fn try_program(
        &mut self,
        runs: &Runs,
        n: usize,
        p: u32,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<usize> {'''
    )

    # 5. Patch src/placed/contiguous.rs to call try_program_at(bit, ...) and skip CRC check on floor-only arms
    patch(
        DEST / "src/placed/contiguous.rs",
        '''                if let Some(len) =
                    s.inverse
                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)''',
        '''                if let Some(len) =
                    s.inverse
                        .try_program_at(bit, &s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)'''
    )
    patch(
        DEST / "src/placed/contiguous.rs",
        '''                Work::Finish(buf, dst, stored) => {
                    if buf.finish(dst, k)? != stored {
                        return None;
                    }
                    self.state.lock().unwrap().free.push(buf);
                }''',
        '''                Work::Finish(buf, dst, stored) => {
                    let got = buf.finish(dst, k)?;
                    let cmode = crate::ceiling_oracle::mode();
                    let is_floor = cmode == crate::ceiling_oracle::MODE_O3A_WRITE_ORD
                        || cmode == crate::ceiling_oracle::MODE_O3B_WRITE_NT;
                    if !is_floor && got != stored {
                        return None;
                    }
                    self.state.lock().unwrap().free.push(buf);
                }'''
    )

    print(f"Staged successfully at {DEST}")

if __name__ == "__main__":
    main()
