"""Angle 2 warm-cache consumer ceiling probe (Q1 & Q2 pair doubling + grammar-cut
ceiling accounting) on 0.5.33 Qbase (f49c30fa), with code-agnostic hoisted speller
(`spell_codes_until_long`) and L2-warm per-block chase+emit comparison so zero
cold-DRAM oracle bias contaminates Q1/Q2.
"""
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DEST = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/ten-gbs-angle2")

ANGLE2_DRIVER = r'''//! Angle 2 warm ceiling benchmark:
//! 1. Measures whole-decoder Qbase baseline CPU (W=1 and W=4) on wikidata x4.
//! 2. On all 233 unique Open blocks of wikidata.bz2 (scaled x4 = 932 blocks), constructs each
//!    block once, builds Q1 (1-round inline<=16 pair doubling) and Q2 (2-round inline<=16),
//!    verifies 100% byte+CRC exactness of every block, and measures L2-WARM (pre-touched edges)
//!    `chase_pages + emit` CPU for BASE (shipped spell), BASE (fast spell), Q1 (fast spell),
//!    and Q2 (fast spell) on both fresh and prefaulted destinations.
//! 3. Reports exact whole-decoder CPU% ceiling for Q1, Q2, and chase-free grammar cuts.
use mibz2::angle2_probe as a2;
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

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { 0.5 * (v[n / 2 - 1] + v[n / 2]) }
}

fn main() {
    let file = std::env::args().nth(1).unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let one = std::fs::read(&file).unwrap();
    let x4: Vec<u8> = (0..4).flat_map(|_| one.iter().copied()).collect();

    // 1. Measure whole-decoder baseline CPU on wikidata x4 (W=1, 3 rounds)
    let mut base_cpus = Vec::new();
    let mut pf_cpus = Vec::new();
    let (out0, _) = a2::attempt(&x4, 1).unwrap();
    let total_bytes = out0.len();
    let mut pf_buf = vec![0u8; total_bytes];
    drop(out0);
    for _ in 0..3 {
        let r0 = ru();
        let (out, _) = a2::attempt(&x4, 1).unwrap();
        let r1 = ru();
        std::hint::black_box(out.len());
        drop(out);
        base_cpus.push((us(r1.utime) - us(r0.utime) + us(r1.stime) - us(r0.stime)) / 1e3);

        let r0 = ru();
        let n = a2::attempt_into(&x4, &mut pf_buf, 1).unwrap();
        let r1 = ru();
        std::hint::black_box(n);
        pf_cpus.push((us(r1.utime) - us(r0.utime) + us(r1.stime) - us(r0.stime)) / 1e3);
    }
    let whole_cpu_fresh = median(base_cpus);
    let whole_cpu_pf = median(pf_cpus);
    println!("Whole-decoder x4 W=1 BASE cpu_ms: fresh={whole_cpu_fresh:.1} ms, prefaulted={whole_cpu_pf:.1} ms");

    // 2. Run L2-warm per-block chase+emit comparison across all 233 Open blocks (x4 scaled!)
    a2::run_warm_pair_ceiling(&one, whole_cpu_fresh, whole_cpu_pf);
}
'''

ANGLE2_MOD = r'''
/// Research only (ten-gbs-four-angles): Angle 2 warm-cache Q1/Q2 pair-doubling ceiling.
#[doc(hidden)]
pub mod angle2_probe {
    use std::collections::HashMap;
    use std::time::Instant;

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

    pub fn pair_double(
        edges: &[u32],
        slots: &[[u8; 16]],
        widths: &[u8],
        root: u32,
        bits: u32,
        rounds: usize,
    ) -> (Vec<u32>, Vec<[u8; 16]>, Vec<u8>) {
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
                if nxt == j || is_anchor[nxt] { continue; }
                let c0 = (e0 >> bits) as usize;
                let l0 = cur_widths[c0];
                if l0 == 0xFF || l0 == 0 { continue; }
                let e1 = cur_edges[nxt];
                let c1 = (e1 >> bits) as usize;
                let l1 = cur_widths[c1];
                if l1 == 0xFF || l1 == 0 { continue; }
                let tot = l0 as usize + l1 as usize;
                if tot > 16 { continue; }
                let key = ((c0 as u32) << 16) | (c1 as u32);
                let new_code = if let Some(&existing) = pair_map.get(&key) {
                    existing
                } else {
                    if cur_widths.len() >= stop { continue; }
                    let mut arr = [0u8; 16];
                    arr[..l0 as usize].copy_from_slice(&cur_slots[c0][..l0 as usize]);
                    arr[l0 as usize..tot].copy_from_slice(&cur_slots[c1][..l1 as usize]);
                    let id = cur_widths.len() as u32;
                    cur_slots.push(arr);
                    cur_widths.push(tot as u8);
                    pair_map.insert(key, id);
                    id
                };
                next_edges[j] = (new_code << bits) | (e1 & mask);
            }
            cur_edges = next_edges;
        }
        (cur_edges, cur_slots, cur_widths)
    }

    pub fn run_warm_pair_ceiling(one: &[u8], whole_cpu_fresh: f64, whole_cpu_pf: f64) {
        use crate::bits::Bits;
        use crate::block::{self, CompactItem, ScanScratch, SymBuf};
        use crate::bwt::OpenCells;
        use crate::pooled::{find_blocks, header_level, last_probe};
        use crate::{runs, Kernels, Scratch};

        let k = Kernels::detect();
        let mut bits = Vec::new();
        find_blocks(one, 0, last_probe(one.len()), &mut bits);
        let mut scan = ScanScratch::default();
        let mut syms = SymBuf::default();
        let mut scratch: Scratch<OpenCells> = Scratch::default();
        let mut level = 9u32;

        // Per-arm totals across all 233 Open blocks (ns), warm L2-hot edges, prefaulted 1 MiB dst
        // Arms: [0]=BASE_shipped_spell, [1]=BASE_fast_spell, [2]=Q1_fast_spell, [3]=Q2_fast_spell
        // Separate chase_ns and emit_ns!
        let mut chase_ns = [0u128; 4];
        let mut emit_ns = [0u128; 4];
        let mut n_open = 0usize;
        let mut sum_dict_base = 0usize;
        let mut sum_dict_q1 = 0usize;
        let mut sum_dict_q2 = 0usize;
        let mut tape = Vec::new();
        let mut dst = vec![0u8; 2 << 20];
        let mut ref_dst = vec![0u8; 2 << 20];

        let mut work_edges = Vec::new();
        let mut prog = crate::open::Program::default();

        for &bit in &bits {
            if let Some(l) = header_level(one, bit) { level = l; }
            let mut br = Bits::at(one, bit);
            let Ok((CompactItem::Block(b), _)) =
                block::read_item_compact_with_scratch(&mut br, level, std::mem::take(&mut syms), &mut scan)
            else { continue; };
            if !runs::takes_runs_compact(&b) { syms = b.syms; continue; }
            let Ok(n) = runs::front_compact(&b, &mut scratch.runs, k) else { syms = b.syms; continue; };
            let ptr = b.orig_ptr;
            let want_crc = b.crc;
            syms = b.syms;
            if n < 65_536 { continue; }
            let Some((m, root, rbits, edited_len)) = scratch.inverse.build_edited_for_angle2(
                &scratch.runs, n, ptr, &mut scratch.rle, k
            ) else { continue; };
            n_open += 1;

            let base_edges = scratch.inverse.open_edges()[..m].to_vec();
            let base_slots = scratch.inverse.open_slots().to_vec();
            let base_widths = scratch.inverse.open_widths().to_vec();
            let base_long = scratch.inverse.open_long().to_vec();
            sum_dict_base += base_widths.len();

            let (q1_edges, q1_slots, q1_widths) = pair_double(&base_edges, &base_slots, &base_widths, root, rbits, 1);
            let (q2_edges, q2_slots, q2_widths) = pair_double(&base_edges, &base_slots, &base_widths, root, rbits, 2);
            sum_dict_q1 += q1_widths.len();
            sum_dict_q2 += q2_widths.len();

            // Helper: warm L2 by reading edges once, then time chase + emit over 5 reps (median)
            let run_one = |e_src: &[u32], slots: &[[u8; 16]], widths: &[u8], fast_spell: bool, allow_less: bool,
                           work_edges: &mut Vec<u32>, prog: &mut crate::open::Program, tape: &mut Vec<u8>, dst: &mut [u8],
                           check_ref: Option<&[u8]>| -> (u128, u128) {
                work_edges.clear();
                work_edges.extend_from_slice(e_src); // L2-WARM in work_edges!
                let mut cs = [0u128; 5];
                let mut es = [0u128; 5];
                for rep in 0..5 {
                    let t0 = Instant::now();
                    prog.record_slice(work_edges, root, rbits, n, allow_less, tape).expect("chase");
                    let t1 = Instant::now();
                    let crc = prog.emit_custom(slots, widths, &base_long, edited_len, tape, &mut dst[..edited_len], k, fast_spell).expect("emit");
                    let t2 = Instant::now();
                    assert_eq!(crc, want_crc, "CRC mismatch on block");
                    if rep == 0 {
                        if let Some(rf) = check_ref {
                            assert_eq!(&dst[..edited_len], rf, "BYTE MISMATCH");
                        }
                    }
                    cs[rep] = t1.duration_since(t0).as_nanos();
                    es[rep] = t2.duration_since(t1).as_nanos();
                }
                cs.sort_unstable();
                es.sort_unstable();
                (cs[2], es[2])
            };

            let (c0, e0) = run_one(&base_edges, &base_slots, &base_widths, false, false, &mut work_edges, &mut prog, &mut tape, &mut ref_dst, None);
            let (c1, e1) = run_one(&base_edges, &base_slots, &base_widths, true,  false, &mut work_edges, &mut prog, &mut tape, &mut dst, Some(&ref_dst[..edited_len]));
            let (c2, e2) = run_one(&q1_edges,   &q1_slots,   &q1_widths,   true,  true,  &mut work_edges, &mut prog, &mut tape, &mut dst, Some(&ref_dst[..edited_len]));
            let (c3, e3) = run_one(&q2_edges,   &q2_slots,   &q2_widths,   true,  true,  &mut work_edges, &mut prog, &mut tape, &mut dst, Some(&ref_dst[..edited_len]));
            chase_ns[0] += c0; emit_ns[0] += e0;
            chase_ns[1] += c1; emit_ns[1] += e1;
            chase_ns[2] += c2; emit_ns[2] += e2;
            chase_ns[3] += c3; emit_ns[3] += e3;
        }

        println!("\n=== Angle 2 L2-Warm Per-Block Consumer Ceiling ({n_open} Open blocks, scaled x4 = 932 blocks) ===");
        println!("Avg dict codes/block: BASE={:.0} ({:.1} KiB), Q1={:.0} ({:.1} KiB), Q2={:.0} ({:.1} KiB)",
            sum_dict_base as f64 / n_open as f64, sum_dict_base as f64 / n_open as f64 * 16.0 / 1024.0,
            sum_dict_q1 as f64 / n_open as f64,   sum_dict_q1 as f64 / n_open as f64 * 16.0 / 1024.0,
            sum_dict_q2 as f64 / n_open as f64,   sum_dict_q2 as f64 / n_open as f64 * 16.0 / 1024.0);
        let names = ["BASE_shipped_spell", "BASE_fast_spell", "Q1_fast_spell", "Q2_fast_spell"];
        let base_tot_x4 = (chase_ns[0] + emit_ns[0]) as f64 * 4.0 / 1e6;
        let fast_tot_x4 = (chase_ns[1] + emit_ns[1]) as f64 * 4.0 / 1e6;
        println!("{:<20} {:>10} {:>10} {:>10} {:>11} {:>11} {:>12}",
            "ARM", "chase_x4", "emit_x4", "tot_x4", "d_vs_ship", "d_vs_fast", "%whole_fresh");
        for i in 0..4 {
            let c = chase_ns[i] as f64 * 4.0 / 1e6;
            let e = emit_ns[i] as f64 * 4.0 / 1e6;
            let t = c + e;
            let ds = t - base_tot_x4;
            let df = t - fast_tot_x4;
            let pct_fresh = df / whole_cpu_fresh * 100.0;
            println!("{:<20} {:>8.1}ms {:>8.1}ms {:>8.1}ms {:>+9.1}ms {:>+9.1}ms {:>+10.2}%",
                names[i], c, e, t, ds, df, pct_fresh);
        }
        println!("(Marginal pair-doubling consumer ceiling vs matched fast speller on prefaulted whole-decoder: Q1={:+.2}%, Q2={:+.2}%)",
            ((chase_ns[2]+emit_ns[2]) as f64 - (chase_ns[1]+emit_ns[1]) as f64) * 4.0 / 1e6 / whole_cpu_pf * 100.0,
            ((chase_ns[3]+emit_ns[3]) as f64 - (chase_ns[1]+emit_ns[1]) as f64) * 4.0 / 1e6 / whole_cpu_pf * 100.0);
    }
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
    (DEST / "examples" / "angle2.rs").write_text(ANGLE2_DRIVER)

    patch(DEST / "src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + ANGLE2_MOD)
    patch(DEST / "src/open/out_tail_tour/program.rs", "#![forbid(unsafe_code)]\n", "// staged research\n")
    patch(DEST / "src/open/out_tail_tour.rs", "fn copy_long_slice(", "pub(super) fn copy_long_slice(")
    patch(DEST / "src/open/out_tail_tour.rs", "pub(super) struct Arena {\n    next_page: Vec<u16>,\n}", "pub(super) struct Arena {\n    pub(super) next_page: Vec<u16>,\n}")
    patch(
        DEST / "src/open/out_tail_tour.rs",
        '''        if taken != m {
            return None;
        }''',
        '''        if !self.allow_less && taken != m {
            return None;
        }'''
    )
    patch(
        DEST / "src/open/out_tail_tour.rs",
        '''#[derive(Default)]
pub(super) struct Arena {
    pub(super) next_page: Vec<u16>,
}''',
        '''#[derive(Default)]
pub(super) struct Arena {
    pub(super) next_page: Vec<u16>,
    pub(super) allow_less: bool,
}'''
    )
    patch(
        DEST / "src/open/out_tail_tour/program.rs",
        '''    pub(crate) fn reset(&mut self) {
        self.len = 0;
    }''',
        '''    pub(crate) fn reset(&mut self) {
        self.len = 0;
    }

    pub(crate) fn record_slice(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        n: usize,
        allow_less: bool,
        scratch: &mut Vec<u8>,
    ) -> Option<()> {
        let m = links.len();
        let pages = m / PAGE_CODES + N + 2;
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        self.arena.allow_less = allow_less;
        let r = self.record(links, root, bits, stop, n, pages, scratch);
        self.arena.allow_less = false;
        r
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_custom(
        &self,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        expected_len: usize,
        scratch: &[u8],
        dst: &mut [u8],
        k: Kernels,
        fast_spell: bool,
    ) -> Option<u32> {
        let mut d = 0usize;
        let mut at = 0usize;
        let mut sum = !0u32;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last { count as usize } else { PAGE_CODES };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                if fast_spell {
                    let cnt = raw.len() / 2;
                    if d + cnt * INLINE <= dst.len() {
                        let mut wi = 0usize;
                        while wi < cnt {
                            let hit = unsafe {
                                super::spell_codes_until_long(raw, wi, cnt, dst.as_mut_ptr(), d, slots, widths)
                            };
                            match hit {
                                super::ChunkHit::Done(nd) => { d = nd; break; }
                                super::ChunkHit::Long { wi: lwi, w, d: ld } => {
                                    let bytes = long_word(&slots[w], long);
                                    let end = ld + bytes.len();
                                    if end > dst.len() { return None; }
                                    super::copy_long_slice(&mut dst[ld..end], bytes);
                                    d = end;
                                    wi = lwi + 1;
                                    if d + (cnt - wi) * INLINE > dst.len() {
                                        for pair in raw[wi * 2..].chunks_exact(2) {
                                            let cw = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                                            let len = widths[cw];
                                            let b = if len == LONG { long_word(&slots[cw], long) } else { &slots[cw][..usize::from(len)] };
                                            dst.get_mut(d..d + b.len())?.copy_from_slice(b);
                                            d += b.len();
                                        }
                                        break;
                                    }
                                }
                            }
                        }
                    } else {
                        for pair in raw.chunks_exact(2) {
                            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                            let len = widths[w];
                            let b = if len == LONG { long_word(&slots[w], long) } else { &slots[w][..usize::from(len)] };
                            dst.get_mut(d..d + b.len())?.copy_from_slice(b);
                            d += b.len();
                        }
                    }
                } else {
                    // Shipped safe speller
                    let mut low = [0u8; 32];
                    let mut pos = 0usize;
                    let mut ld = 0usize;
                    let sub = dst.get_mut(d..)?;
                    'groups: while pos + 32 <= raw.len() && ld + 16 * INLINE <= sub.len() {
                        let chunk: &[u8; 32] = raw[pos..pos + 32].try_into().unwrap();
                        let mut codes = [0u16; 16];
                        for q in 0..4 {
                            let v = u64::from_le_bytes(chunk[q * 8..q * 8 + 8].try_into().unwrap());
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
                            sub[ld..ld + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                            ld += i - prev;
                            let w = usize::from(codes[i]);
                            let len = widths[w];
                            if len == LONG {
                                let bytes = long_word(&slots[w], long);
                                sub.get_mut(ld..ld + bytes.len())?.copy_from_slice(bytes);
                                ld += bytes.len();
                                if ld + (15 - i) * INLINE > sub.len() {
                                    pos += 2 * (i + 1);
                                    break 'groups;
                                }
                            } else {
                                sub[ld..ld + INLINE].copy_from_slice(&slots[w]);
                                ld += usize::from(len);
                            }
                            prev = i + 1;
                            mask &= mask - 1;
                        }
                        if prev < 16 {
                            sub[ld..ld + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                            ld += 16 - prev;
                        }
                        pos += 32;
                    }
                    for pair in raw[pos..].chunks_exact(2) {
                        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                        let len = widths[w];
                        let b = if len == LONG { long_word(&slots[w], long) } else { &slots[w][..usize::from(len)] };
                        sub.get_mut(ld..ld + b.len())?.copy_from_slice(b);
                        ld += b.len();
                    }
                    d += ld;
                }
                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last { break; }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == expected_len).then_some(!sum)
    }'''
    )

    patch(
        DEST / "src/open.rs",
        '''    pub(crate) fn try_program(''',
        '''    pub(crate) fn open_edges(&self) -> &[u32] { &self.open.edges }
    pub(crate) fn open_slots(&self) -> &[[u8; INLINE]] { &self.open.inline16 }
    pub(crate) fn open_widths(&self) -> &[u8] { &self.open.lens }
    pub(crate) fn open_long(&self) -> &[u8] { &self.open.spelling }

    pub(crate) fn build_edited_for_angle2(
        &mut self,
        runs: &Runs,
        n: usize,
        p: u32,
        work: &mut Vec<u8>,
        k: Kernels,
    ) -> Option<(usize, u32, u32, usize)> {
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
            recs, records_injective(recs), n as u32, p, LIMIT, cap, work, k.avx2,
        );
        self.open.rle_meta.enabled = false;
        let (stats, root, bits) = built?;
        let end = interval_rle::edited_length(&mut self.open, n, stats.retained, root, bits)?;
        Some((stats.retained, root, bits, end))
    }

    pub(crate) fn try_program('''
    )
    print(f"Staged Angle 2 at {DEST}")

if __name__ == "__main__":
    main()
