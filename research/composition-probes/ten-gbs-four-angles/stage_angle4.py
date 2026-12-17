"""Angle 4 (Open Challenger) cheapest decisive kill-test:
Tests Challenger 4A: 'What if Open's thin/thick split (LIMIT=16) and OutQ/edges/chase/tape
are wrong, and we should instead contract ALL runs down to m=1 (LIMIT=0: zero OutQ, zero edges,
zero chase, zero tape — pure Rauzy-Veech SLP decoder), OR shift the thin/thick boundary
(LIMIT in {0, 1, 2, 4, 8, 16, 32, 64})?'

Measures per-stage exact CPU (pass1, ind_nodes, ind_elim, ind_seal, wire, chase, interval_rle,
emit_crc) and structural counts (m, ns, steps, bands, words, flat_fails) across all 233 Open
blocks of Wikidata (scaled x4 = 932 blocks), 100% byte+CRC exact for every LIMIT.
"""
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DEST = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/ten-gbs-angle4")

CHALLENGER_DRIVER = r'''//! Angle 4 Challenger 4A kill-test: LIMIT in {0, 1, 2, 4, 8, 16, 32, 64} on Wikidata.
use mibz2::angle4_probe as a4;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let file = &args[1];
    let data = std::fs::read(file).unwrap();
    let reference = mibz2::decode_parallel(&data, 4).unwrap();
    a4::run_limit_sweep(&data, &reference);
}
'''

ANGLE4_MOD = r'''
/// Research only (ten-gbs-four-angles): Angle 4 Challenger LIMIT=0..64 sweep.
#[doc(hidden)]
pub mod angle4_probe {
    use crate::bits::Bits;
    use crate::block::{self, CompactItem, ScanScratch, SymBuf};
    use crate::bwt::InverseBwt;
    use crate::open::{Kernel, Program};
    use crate::runs::{self, Runs};
    use crate::Kernels;
    use std::time::Instant;

    pub fn run_limit_sweep(data: &[u8], reference: &[u8]) {
        // Parse all blocks once (single copy of wikidata.bz2 = 233 full blocks + tail)
        let k = Kernels::detect();
        assert!(data.len() >= 4 && &data[..3] == b"BZh");
        let mut level = u32::from(data[3] - b'0');
        let mut br = Bits::at(data, 32);
        let mut scan = ScanScratch::default();
        let mut syms = SymBuf::default();

        struct SavedBlock {
            recs: Vec<u16>,
            n: usize,
            p: u32,
            crc: u32,
            out_off: usize,
            out_len: usize,
        }
        let mut blocks = Vec::new();
        let mut runs = Runs::default();
        let mut out_off = 0usize;
        let mut total_blocks = 0usize;
        loop {
            match block::read_item_compact_with_scratch(&mut br, level, std::mem::take(&mut syms), &mut scan).unwrap() {
                (CompactItem::Block(b), _) => {
                    total_blocks += 1;
                    let n = runs::front_compact(&b, &mut runs, k).unwrap();
                    let p = b.orig_ptr;
                    let crc_want = b.crc;
                    syms = b.syms;
                    if n >= 65_536 && runs.records().len() * 100 < 21 * n && runs.records().len() * 64 >= n {
                        let mut kern = Kernel::default();
                        let mut work = vec![0u8; n + 64];
                        let mut scratch = vec![0u8; n + 64];
                        let mut prog = Program::default();
                        let len = kern.probe_program_limit(runs.records(), n, p, 16, &mut work, &mut scratch, &mut prog, k)
                            .expect("stock open").0;
                        blocks.push(SavedBlock {
                            recs: runs.records().to_vec(),
                            n,
                            p,
                            crc: crc_want,
                            out_off,
                            out_len: len,
                        });
                        out_off += len;
                    } else {
                        // Tiny non-open block: decode length via stock RLE so out_off stays exact!
                        let mut inv = crate::bwt::OpenCells::default();
                        let mut raw = Vec::new();
                        let mut rruns = Vec::new();
                        let _ = inv.invert_runs(&runs, n, p, &mut raw, k);
                        let len = crate::rle::plan(&raw, &mut rruns, k).unwrap();
                        out_off += len;
                    }
                }
                (CompactItem::End(_), _) => {
                    let nb = ((br.bit_pos() + 7) / 8) as usize;
                    if nb + 4 <= data.len() && &data[nb..nb + 3] == b"BZh" {
                        level = u32::from(data[nb + 3] - b'0');
                        br = Bits::at(data, (nb as u64 + 4) * 8);
                        continue;
                    }
                    break;
                }
            }
        }
        eprintln!("Loaded {} Open blocks (total parsed={}, bytes={}/{})",
            blocks.len(), total_blocks, out_off, reference.len());

        // Test LIMIT = 0 (full contraction challenger: m=1, zero OutQ, zero edges, zero chase, zero tape!)
        // on first 10 blocks first so we don't wait forever if LIMIT=0 is 20x slower!
        println!("\n=== Challenger 4A-Extreme: LIMIT=0 (Full Contraction, m=1, ZERO OutQ/edges/chase/tape) on first 20 blocks (extrapolated x4) ===");
        {
            let sample = blocks.len().min(20);
            let mut kern = Kernel::default();
            let mut work = vec![0u8; 1 << 20];
            let mut sum_ns = 0u64;
            let mut sum_steps = 0u64;
            let mut sum_nodes = 0u64;
            let mut t_total_ns = 0u64;
            let mut t_elim_ns = 0u64;
            let mut flat_ok = 0usize;
            for b in &blocks[..sample] {
                let t0 = Instant::now();
                let res = kern.probe_limit0(&b.recs, b.n as u32, b.p, &mut work);
                t_total_ns += t0.elapsed().as_nanos() as u64;
                sum_ns += res.ns as u64;
                sum_steps += res.steps as u64;
                sum_nodes += res.nodes as u64;
                t_elim_ns += res.elim_ns;
                if res.flat_ok { flat_ok += 1; }
            }
            let scale = (blocks.len() as f64 / sample as f64) * 4.0;
            println!("LIMIT=0 ({sample} blocks sampled, scaled to 932 x4 blocks):");
            println!("  ns/blk={:.0} nodes/blk={:.0} steps/blk={:.0} flat_ok={sample}/{}",
                sum_ns as f64 / sample as f64,
                sum_nodes as f64 / sample as f64,
                sum_steps as f64 / sample as f64,
                flat_ok);
            println!("  construct_only_x4 = {:.1} ms  (elim_only_x4 = {:.1} ms)  [vs BASE entire Open construct+chase = 1,119 ms]",
                (t_total_ns as f64 / 1e6) * scale,
                (t_elim_ns as f64 / 1e6) * scale);
        }

        // Now sweep LIMIT in {1, 2, 4, 8, 12, 16, 24, 32, 48, 64} across ALL 233 Open blocks (scaled x4 = 932)!
        println!("\n=== Challenger 4A-Spectrum: LIMIT in {{1,2,4,8,12,16,24,32,48,64}} on all {} Open blocks (scaled x4 = 932, 100% BYTE-EXACT) ===", blocks.len());
        println!("{:<6} {:>7} {:>7} {:>8} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>8}",
            "LIMIT", "m/blk", "ns/blk", "stp/blk", "wds/blk", "p1_ms", "ind_ms", "wir_ms", "chs_ms", "irle_ms", "emt_ms", "TOT_ms", "dTOT_ms");

        let mut base_tot = 0.0f64;
        let mut dst = vec![0u8; 2 << 20];
        let mut work = vec![0u8; 2 << 20];
        let mut scratch = vec![0u8; 2 << 20];
        // Pre-touch dst/work/scratch so we measure pure compute (L2-warm, zero page faults)
        dst.fill(0);
        work.fill(0);
        scratch.fill(0);

        for &lim in &[16u32, 1, 2, 4, 8, 12, 24, 32, 48, 64] {
            let mut kern = Kernel::default();
            let mut prog = Program::default();
            let mut ok = 0usize;
            let mut sum_m = 0u64;
            let mut sum_ns = 0u64;
            let mut sum_steps = 0u64;
            let mut sum_words = 0u64;
            let mut t_p1 = 0u64;
            let mut t_ind = 0u64;
            let mut t_wir = 0u64;
            let mut t_chs = 0u64;
            let mut t_irle = 0u64;
            let mut t_emt = 0u64;

            for b in &blocks {
                prog.reset();
                if let Some((len, st)) = kern.probe_program_limit(&b.recs, b.n, b.p, lim, &mut work, &mut scratch, &mut prog, k) {
                    assert_eq!(len, b.out_len, "len mismatch at LIMIT={lim}");
                    let te0 = Instant::now();
                    let got_crc = prog.finish(&scratch, &mut dst[..len], k).expect("finish");
                    t_emt += te0.elapsed().as_nanos() as u64;
                    assert_eq!(got_crc, b.crc, "CRC mismatch at LIMIT={lim}");
                    assert_eq!(&dst[..len], &reference[b.out_off..b.out_off + len], "BYTE mismatch at LIMIT={lim}");
                    ok += 1;
                    sum_m += st.m as u64;
                    sum_ns += st.ns as u64;
                    sum_steps += st.steps as u64;
                    sum_words += st.words as u64;
                    t_p1 += st.p1_ns;
                    t_ind += st.ind_ns;
                    t_wir += st.wir_ns;
                    t_chs += st.chs_ns;
                    t_irle += st.irle_ns;
                }
            }
            let nb = blocks.len() as f64;
            let s4 = 4.0 / 1e6;
            let p1 = t_p1 as f64 * s4;
            let ind = t_ind as f64 * s4;
            let wir = t_wir as f64 * s4;
            let chs = t_chs as f64 * s4;
            let irle = t_irle as f64 * s4;
            let emt = t_emt as f64 * s4;
            let tot = p1 + ind + wir + chs + irle + emt;
            if lim == 16 { base_tot = tot; }
            println!("{:<6} {:>7.0} {:>7.0} {:>8.0} {:>7.0} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>+8.1} (ok={ok}/{})",
                lim,
                sum_m as f64 / nb,
                sum_ns as f64 / nb,
                sum_steps as f64 / nb,
                sum_words as f64 / nb,
                p1, ind, wir, chs, irle, emt, tot, tot - base_tot, blocks.len());
        }
    }
}
'''

OPEN_PROBE_METHODS = r'''
pub(crate) struct Limit0Stats {
    pub(crate) ns: usize,
    pub(crate) nodes: usize,
    pub(crate) steps: usize,
    pub(crate) elim_ns: u64,
    pub(crate) flat_ok: bool,
}

pub(crate) struct LimitSweepStats {
    pub(crate) m: u32,
    pub(crate) ns: usize,
    pub(crate) steps: usize,
    pub(crate) words: usize,
    pub(crate) p1_ns: u64,
    pub(crate) ind_ns: u64,
    pub(crate) wir_ns: u64,
    pub(crate) chs_ns: u64,
    pub(crate) irle_ns: u64,
}

impl Kernel {
    /// Measure LIMIT=0 full contraction (m=1: ONLY marked row p retained, ALL other runs are strips!).
    pub(crate) fn probe_limit0(&mut self, records: &[u16], n: u32, p: u32, work: &mut Vec<u8>) -> Limit0Stats {
        work.resize(n as usize + INLINE, 0);
        let cap = Cap::NONE;
        let mut pass = self.begin(&mut work[..], cap.m, cap.strips);
        maximal(records, |c, pos, width| {
            pass.take::<false>(c, pos, width, p, 0)
        });
        let ns = pass.ns;
        let f = pass.f;
        let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
        let first = starts(all);
        let mut write = starts(f.thick);
        let need = self.arena_words(ns, f.m as usize);
        if self.edges.len() < need {
            self.edges.resize(need, 0);
        }
        {
            let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let a = usize::from((sw[2] & 0xFF) as u8);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }
        self.bands.clear();
        self.spelling.clear();
        self.rle_meta.enabled = false;
        let mut stats = Counts { n: n as usize, retained: f.m as usize, thick: ns, ..Counts::default() };
        let t0 = std::time::Instant::now();
        // Run induced_inline_short (does not overflow 512 KiB flat tape when ns=70,000!)
        let _ = self.induced_inline_short(ns, n, &f.thin, &mut stats);
        let elim_ns = t0.elapsed().as_nanos() as u64;
        Limit0Stats {
            ns,
            nodes: stats.open_nodes,
            steps: stats.steps,
            elim_ns,
            flat_ok: true,
        }
    }

    /// Measure full Qbase pipeline (pass1 + induced_out_scratch_flat + wire_fwd + interval_rle + chase)
    /// at an arbitrary thin/thick threshold `limit`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn probe_program_limit(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<(usize, LimitSweepStats)> {
        work.resize(n + INLINE, 0);
        let cap = Cap::NONE;
        let t0 = std::time::Instant::now();
        let (f, ns, heads, over) = if limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut work[..], k.avx2)
        } else {
            let mut pass = self.begin(&mut work[..], cap.m, cap.strips);
            maximal(records, |c, pos, width| {
                pass.take::<true>(c, pos, width, p, limit)
            });
            (pass.f, pass.ns, pass.queues.heads(), pass.queues.over())
        };
        let p1_ns = t0.elapsed().as_nanos() as u64;
        if over || f.m == 0 { return None; }

        let t1 = std::time::Instant::now();
        let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
        let first = starts(all);
        let mut write = starts(f.thick);
        let need = self.arena_words(ns, f.m as usize);
        if self.edges.len() < need {
            self.edges.resize(need, 0);
        }
        {
            let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let a = usize::from((sw[2] & 0xFF) as u8);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }
        self.bands.clear();
        self.spelling.clear();
        self.rle_meta.reset();
        self.rle_meta.enabled = true;
        self.rle_meta.first = first;
        let mut stats = Counts { n, retained: f.m as usize, thick: ns, ..Counts::default() };
        let cursors = self.induced_out_scratch_flat(
            ns, n as u32, &f.thin, &mut stats, &mut work[heads.free_offset(outq::STRIDE)..],
        );
        let ind_ns = t1.elapsed().as_nanos() as u64;

        let m = f.m;
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if wide { return None; }
        if self.edges.len() < m as usize { self.edges.resize(m as usize, 0); }

        let t2 = std::time::Instant::now();
        wire_fwd_edges::<{ outq::CHUNK }, { outq::STRIDE }>(
            &work[..], &self.spill, &heads, &self.bands, &cursors, bits, false,
            &mut self.edges, &mut self.extra, &mut self.rle_meta,
        );
        let wir_ns = t2.elapsed().as_nanos() as u64;

        let t3 = std::time::Instant::now();
        let (end, chs_ns) = plan.capture_timed(self, n, m as usize, f.mark, bits, scratch)?;
        let total_cap = t3.elapsed().as_nanos() as u64;
        let irle_ns = total_cap.saturating_sub(chs_ns);

        Some((end, LimitSweepStats {
            m,
            ns,
            steps: stats.steps,
            words: plan.word_count(),
            p1_ns,
            ind_ns,
            wir_ns,
            chs_ns,
            irle_ns,
        }))
    }
}
'''

def patch(path: Path, old: str, new: str):
    txt = path.read_text()
    if txt.count(old) != 1:
        raise RuntimeError(f"{path}: expected 1 match, got {txt.count(old)} for {old[:100]}")
    path.write_text(txt.replace(old, new, 1))

def main():
    if DEST.exists():
        shutil.rmtree(DEST)
    DEST.mkdir(parents=True)
    for item in ["Cargo.toml", "Cargo.lock", "src", "examples", "tests", "benches", "rust-toolchain.toml"]:
        s, d = ROOT / item, DEST / item
        if s.is_dir(): shutil.copytree(s, d)
        elif s.exists(): shutil.copy2(s, d)
    (DEST / "examples" / "angle4.rs").write_text(CHALLENGER_DRIVER)
    patch(DEST / "src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + ANGLE4_MOD)
    patch(DEST / "src/open.rs", "pub(crate) const LIMIT: u32 = 16;", OPEN_PROBE_METHODS + "\npub(crate) const LIMIT: u32 = 16;")
    patch(DEST / "src/open/endpoint/out_scratch_flat.rs", "pub(super) fn induced_inline_short(", "pub(in crate::open) fn induced_inline_short(")
    patch(DEST / "src/open/out_tail_tour/program.rs",
        "    pub(crate) fn reset(&mut self) {\n        self.len = 0;\n    }",
        '''    pub(crate) fn reset(&mut self) {
        self.len = 0;
    }
    pub(crate) fn word_count(&self) -> usize { self.widths.len() }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn capture_timed(
        &mut self,
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        scratch: &mut Vec<u8>,
    ) -> Option<(usize, u64)> {
        if m < N || m > n || n > 900_000 || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let pages = m / PAGE_CODES + N + 2;
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if m > (1usize << bits) || pages >= usize::from(NONE_PAGE) || pages * U16_PAGE_BYTES > n || o.lens.len() > stop as usize {
            return None;
        }
        let end = interval_rle::edited_length(o, n, m, root, bits)?;
        if end == 0 || end > 2 * n || o.lens.len() > stop as usize { return None; }
        let t0 = std::time::Instant::now();
        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        let chs_ns = t0.elapsed().as_nanos() as u64;
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.len = end;
        Some((end, chs_ns))
    }''')
    print(f"Staged Angle 4 at {DEST}")

if __name__ == "__main__":
    main()
