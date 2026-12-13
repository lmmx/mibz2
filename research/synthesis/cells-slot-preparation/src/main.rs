use cells_slot_preparation::cells_mirror::{
    eager_budget, lazy_budget, MirrorKernel, Refusal, BPAD, BSLOT, BYTES, GAP, PAD, SLOT,
};
use cells_slot_preparation::lever_a::{
    front_lever_a, front_scalar_lever_a, slots_lazy_lever_a, slots_lever_a, RunsLeverA,
};
use cells_slot_preparation::runs_mirror::{front_baseline, RunsMirror};
use cells_slot_preparation::{column_to_symbols, lf_walk_oracle};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, Symbols, BLOCK_MAGIC};
use mibz2::bwt::{Cells, LazyCells, OpenCells};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{combine, decode_block, Kernels, Scratch};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        self.acc = (self.acc << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.bytes.push((self.acc >> self.bits) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.bytes.push((self.acc << (8 - self.bits)) as u8);
        }
        self.bytes
    }
}

fn extract_wikidata(windows_dir: &Path, out_bz2: &Path) {
    let mut out_all = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_decoded = 0usize;
    for wi in 0..12 {
        let wpath = windows_dir.join(format!("w{wi:02}.bin"));
        let data = std::fs::read(&wpath).unwrap_or_else(|e| panic!("read {wpath:?}: {e}"));
        let first = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut br = Bits::at(&data, b);
                ((br.bits(24) as u64) << 24) | br.bits(24) as u64 == BLOCK_MAGIC
            })
            .expect("block magic");
        let mut bit = first;
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    want.clear();
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut want)
                        .unwrap_or_else(|k| panic!("w{wi:02} bit {bit}: {k}"));
                    total_decoded += want.len();
                    blocks.push((bit, end, crc));
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((k, _)) => panic!("w{wi:02} bit {bit}: {k}"),
            }
        }
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(combine(blocks.iter().map(|b| b.2)) as u64, 32);
        let stream = w.finish();
        total_blocks += blocks.len();
        out_all.extend_from_slice(&stream);
    }
    if let Some(parent) = out_bz2.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(out_bz2, &out_all).unwrap();
    eprintln!(
        "extracted {} blocks, {} corpus bytes, {} decoded bytes -> {}",
        total_blocks,
        out_all.len(),
        total_decoded,
        out_bz2.display()
    );
}

fn load_symbol_blocks(path: &Path) -> Vec<Symbols> {
    let data = std::fs::read(path).expect("read bz2 file");
    let mut sc = Scanner::new(SliceSource(&data));
    let mut out = Vec::new();
    while let Event::Block { symbols, .. } = sc.next(Vec::new()).unwrap() {
        out.push(symbols);
    }
    out
}

fn run_census(bz2_path: &Path, tsv_out: Option<&Path>) {
    let blocks = load_symbol_blocks(bz2_path);
    let k = Kernels::detect();
    let mut r = Runs::default();
    let mut k_eager = MirrorKernel::default();
    let mut k_lazy = MirrorKernel::default();

    // Production route counters
    let mut prod_cells: Scratch<Cells> = Scratch::default();
    let mut prod_lazy: Scratch<LazyCells> = Scratch::default();
    let mut prod_open: Scratch<OpenCells> = Scratch::default();
    let mut tmp_out = Vec::new();

    let mut tsv = String::from(
        "blk\tn\tsyms\ttakes_runs\trecs\truns_pre\tletters\textra_recs\tmulti_rec_runs\tmax_run\tp\tprim_recs\tprim_extra\teager_ok\tlazy_ok\teager_alloc\tlazy_alloc\tlazy_bend\n",
    );

    let mut n_total_blocks = 0usize;
    let mut n_large = 0usize;
    let mut n_runts = 0usize;
    let mut n_takes_runs = 0usize;
    let mut n_eager_ok = 0usize;
    let mut n_eager_large = 0usize;
    let mut n_lazy_ok = 0usize;
    let mut n_lazy_large = 0usize;

    let mut sum_eager_n = 0usize;
    let mut sum_eager_recs = 0usize;
    let mut sum_eager_runs_pre = 0usize;
    let mut sum_eager_letters = 0usize;
    let mut sum_eager_extra_recs = 0usize;
    let mut sum_eager_multi_runs = 0usize;

    let mut sum_lazy_n = 0usize;
    let mut sum_lazy_recs = 0usize;
    let mut sum_lazy_runs_pre = 0usize;
    let mut sum_lazy_letters = 0usize;
    let mut sum_lazy_extra_recs = 0usize;
    let mut sum_lazy_multi_runs = 0usize;

    // Buffer growth / zeroing simulation across all 431 blocks
    let mut eager_buf_hwm = 0usize;
    let mut eager_buf_grows = 0usize;
    let mut eager_buf_zero_bytes = 0usize;
    let mut eager_out_stream_len = 0usize;
    let mut eager_out_stream_resizes = 0usize;
    let mut eager_out_stream_zero_bytes = 0usize;
    let mut eager_out_steady_len = 0usize;
    let mut eager_out_steady_resizes = 0usize;
    let mut eager_out_steady_zero_bytes = 0usize;

    let mut lazy_buf_hwm = 0usize;
    let mut lazy_buf_grows = 0usize;
    let mut lazy_buf_zero_bytes = 0usize;
    let mut lazy_out_stream_len = 0usize;
    let mut lazy_out_stream_resizes = 0usize;
    let mut lazy_out_stream_zero_bytes = 0usize;
    let mut lazy_out_steady_len = 0usize;
    let mut lazy_out_steady_resizes = 0usize;
    let mut lazy_out_steady_zero_bytes = 0usize;

    let mut eager_out_dummy = Vec::new();
    let mut lazy_out_dummy = Vec::new();

    for (idx, b) in blocks.iter().enumerate() {
        n_total_blocks += 1;
        tmp_out.clear();
        decode_block(b, k, &mut prod_cells, &mut tmp_out).unwrap();
        tmp_out.clear();
        decode_block(b, k, &mut prod_lazy, &mut tmp_out).unwrap();
        tmp_out.clear();
        decode_block(b, k, &mut prod_open, &mut tmp_out).unwrap();

        let tr = runs::takes_runs(b);
        if tr {
            n_takes_runs += 1;
        }
        let n = runs::front(b, &mut r, k).unwrap();
        if n >= 65536 {
            n_large += 1;
        } else {
            n_runts += 1;
        }
        let recs = r.records();
        // Count merged runs, multi-record runs, max run, primary-run split
        let mut runs_pre = 0usize;
        let mut multi_rec_runs = 0usize;
        let mut max_run = 0u32;
        let mut prim_recs = 0usize;
        let mut prim_extra = 0usize;
        let mut row = 0u32;
        let mut i = 0usize;
        while i < recs.len() {
            let c = recs[i] >> 8;
            let start_i = i;
            let start_row = row;
            let mut lam = 0u32;
            while i < recs.len() && (recs[i] >> 8) == c {
                lam += (recs[i] & 0xFF) as u32;
                i += 1;
            }
            let rcnt = i - start_i;
            runs_pre += 1;
            if rcnt > 1 {
                multi_rec_runs += 1;
            }
            if lam > max_run {
                max_run = lam;
            }
            if b.orig_ptr >= start_row && b.orig_ptr < start_row + lam {
                prim_recs = rcnt;
                let off = b.orig_ptr - start_row;
                prim_extra = usize::from(off > 0) + usize::from(lam - off > 1);
            }
            row += lam;
        }
        let letters = runs_pre + prim_extra;
        let extra_recs = recs.len() - runs_pre;

        // Check eager & lazy admission on exact shipped gates (only when takes_runs is true!)
        let eager_res = if tr {
            k_eager.slots_baseline(
                n,
                recs,
                b.orig_ptr,
                eager_budget(n),
                false,
                &mut eager_out_dummy,
            )
        } else {
            Err(Refusal::Density)
        };
        let lazy_res = if tr {
            k_lazy.slots_lazy_baseline(
                n,
                recs,
                b.orig_ptr,
                lazy_budget(n),
                false,
                &mut lazy_out_dummy,
            )
        } else {
            Err(Refusal::Density)
        };

        let e_budget = eager_budget(n);
        let e_alloc = PAD
            + letters * SLOT
            + GAP
            + BYTES as usize
            + 256
            + 16
            + 16 * e_budget
            + 32
            + GAP
            + 16 * e_budget
            + 16
            + GAP;
        let e_need_out = BPAD + letters * BSLOT + GAP;

        let l_budget = lazy_budget(n);
        let l_alloc = PAD
            + letters * SLOT
            + GAP
            + BYTES as usize
            + 256
            + 16
            + 16 * l_budget
            + 32
            + GAP
            + 16 * l_budget
            + 16
            + GAP;
        let l_bend = BPAD + 4 * letters + letters + GAP + letters * BSLOT;
        let l_need_out = l_bend + GAP;

        if eager_res.is_ok() {
            n_eager_ok += 1;
            if n >= 65536 {
                n_eager_large += 1;
            }
            sum_eager_n += n;
            sum_eager_recs += recs.len();
            sum_eager_runs_pre += runs_pre;
            sum_eager_letters += letters;
            sum_eager_extra_recs += extra_recs;
            sum_eager_multi_runs += multi_rec_runs;

            if eager_buf_hwm < e_alloc {
                eager_buf_grows += 1;
                eager_buf_zero_bytes += e_alloc;
                eager_buf_hwm = e_alloc;
            }
            if eager_out_stream_len < e_need_out {
                eager_out_stream_resizes += 1;
                eager_out_stream_zero_bytes += e_need_out - eager_out_stream_len;
            }
            if n >= 65536 {
                if eager_out_steady_len < e_need_out {
                    eager_out_steady_resizes += 1;
                    eager_out_steady_zero_bytes += e_need_out - eager_out_steady_len;
                }
                eager_out_steady_len = n;
            }
        }
        // In stream-order decode_block, EVERY block truncates s.ll to n!
        eager_out_stream_len = n;

        if lazy_res.is_ok() {
            n_lazy_ok += 1;
            if n >= 65536 {
                n_lazy_large += 1;
            }
            sum_lazy_n += n;
            sum_lazy_recs += recs.len();
            sum_lazy_runs_pre += runs_pre;
            sum_lazy_letters += letters;
            sum_lazy_extra_recs += extra_recs;
            sum_lazy_multi_runs += multi_rec_runs;

            if lazy_buf_hwm < l_alloc {
                lazy_buf_grows += 1;
                lazy_buf_zero_bytes += l_alloc;
                lazy_buf_hwm = l_alloc;
            }
            if lazy_out_stream_len < l_need_out {
                lazy_out_stream_resizes += 1;
                lazy_out_stream_zero_bytes += l_need_out - lazy_out_stream_len;
            }
            if n >= 65536 {
                if lazy_out_steady_len < l_need_out {
                    lazy_out_steady_resizes += 1;
                    lazy_out_steady_zero_bytes += l_need_out - lazy_out_steady_len;
                }
                lazy_out_steady_len = n;
            }
        }
        lazy_out_stream_len = n;

        tsv.push_str(&format!(
            "{idx}\t{n}\t{}\t{}\t{}\t{runs_pre}\t{letters}\t{extra_recs}\t{multi_rec_runs}\t{max_run}\t{}\t{prim_recs}\t{prim_extra}\t{}\t{}\t{e_alloc}\t{l_alloc}\t{l_bend}\n",
            b.syms.len(),
            usize::from(tr),
            recs.len(),
            b.orig_ptr,
            usize::from(eager_res.is_ok()),
            usize::from(lazy_res.is_ok()),
        ));
    }

    if let Some(p) = tsv_out {
        if let Some(par) = p.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(p, tsv).unwrap();
    }

    println!("=== WIKIDATA 431-BLOCK ROUTE & RECORD CENSUS ===");
    println!(
        "Total blocks: {} (large>=64K: {}, runts: {}, takes_runs: {})",
        n_total_blocks, n_large, n_runts, n_takes_runs
    );
    println!(
        "Production mibz2::Cells counts:     {:?}",
        prod_cells.cells_counts()
    );
    println!(
        "Production mibz2::LazyCells counts: {:?}",
        prod_lazy.cells_counts()
    );
    println!(
        "Mirror eager slots admitted: {} (large: {}), lazy slots admitted: {} (large: {})",
        n_eager_ok, n_eager_large, n_lazy_ok, n_lazy_large
    );
    println!();
    println!(
        "--- EAGER ADMITTED ({} blocks, n={}) ---",
        n_eager_ok, sum_eager_n
    );
    println!(
        "  recs={}  runs_pre={}  letters={}  extra_recs={} ({:.2}% of recs, {:.2}% of letters)  multi_rec_runs={} ({:.2}% of runs)",
        sum_eager_recs,
        sum_eager_runs_pre,
        sum_eager_letters,
        sum_eager_extra_recs,
        100.0 * sum_eager_extra_recs as f64 / sum_eager_recs as f64,
        100.0 * sum_eager_extra_recs as f64 / sum_eager_letters as f64,
        sum_eager_multi_runs,
        100.0 * sum_eager_multi_runs as f64 / sum_eager_runs_pre as f64,
    );
    println!(
        "  self.buf: grows={}, hwm={} B, zero_bytes={} B ({:.2} B/letter)",
        eager_buf_grows,
        eager_buf_hwm,
        eager_buf_zero_bytes,
        eager_buf_zero_bytes as f64 / sum_eager_letters as f64,
    );
    println!(
        "  out.resize (stream decode_block w/ runts): resizes={}/{}, zero_bytes={} B ({:.2} B/letter)",
        eager_out_stream_resizes,
        n_eager_ok,
        eager_out_stream_zero_bytes,
        eager_out_stream_zero_bytes as f64 / sum_eager_letters as f64,
    );
    println!(
        "  out.resize (steady decode_owned large):    resizes={}/{}, zero_bytes={} B ({:.2} B/letter)",
        eager_out_steady_resizes,
        n_eager_large,
        eager_out_steady_zero_bytes,
        eager_out_steady_zero_bytes as f64 / sum_eager_letters as f64,
    );
    println!();
    println!(
        "--- LAZY ADMITTED ({} blocks, n={}) ---",
        n_lazy_ok, sum_lazy_n
    );
    println!(
        "  recs={}  runs_pre={}  letters={}  extra_recs={} ({:.2}% of recs, {:.2}% of letters)  multi_rec_runs={} ({:.2}% of runs)",
        sum_lazy_recs,
        sum_lazy_runs_pre,
        sum_lazy_letters,
        sum_lazy_extra_recs,
        100.0 * sum_lazy_extra_recs as f64 / sum_lazy_recs as f64,
        100.0 * sum_lazy_extra_recs as f64 / sum_lazy_letters as f64,
        sum_lazy_multi_runs,
        100.0 * sum_lazy_multi_runs as f64 / sum_lazy_runs_pre as f64,
    );
    println!(
        "  self.buf: grows={}, hwm={} B, zero_bytes={} B ({:.2} B/letter)",
        lazy_buf_grows,
        lazy_buf_hwm,
        lazy_buf_zero_bytes,
        lazy_buf_zero_bytes as f64 / sum_lazy_letters as f64,
    );
    println!(
        "  out.resize (stream decode_block w/ runts): resizes={}/{}, zero_bytes={} B ({:.2} B/letter)",
        lazy_out_stream_resizes,
        n_lazy_ok,
        lazy_out_stream_zero_bytes,
        lazy_out_stream_zero_bytes as f64 / sum_lazy_letters as f64,
    );
    println!(
        "  out.resize (steady decode_owned large):    resizes={}/{}, zero_bytes={} B ({:.2} B/letter)",
        lazy_out_steady_resizes,
        n_lazy_large,
        lazy_out_steady_zero_bytes,
        lazy_out_steady_zero_bytes as f64 / sum_lazy_letters as f64,
    );
}

fn verify_baseline(bz2_path: &Path) {
    let blocks = load_symbol_blocks(bz2_path);
    let k = Kernels::detect();
    let mut prod_runs = Runs::default();
    let mut mir_runs = RunsMirror::default();
    let mut k_eager = MirrorKernel::default();
    let mut k_lazy = MirrorKernel::default();
    let mut out_e = Vec::new();
    let mut out_l = Vec::new();
    let mut prod_c: Scratch<Cells> = Scratch::default();
    let mut prod_lz: Scratch<LazyCells> = Scratch::default();
    let mut want_c = Vec::new();
    let mut want_lz = Vec::new();
    let mut eager_ok = 0usize;
    let mut lazy_ok = 0usize;

    for (idx, b) in blocks.iter().enumerate() {
        let n_prod = runs::front(b, &mut prod_runs, k).unwrap();
        let n_mir = front_baseline(b, &mut mir_runs, k).unwrap();
        assert_eq!(n_prod, n_mir, "block {idx}: front len mismatch");
        assert_eq!(
            prod_runs.records(),
            mir_runs.runs.as_slice(),
            "block {idx}: front records mismatch"
        );
        if !runs::takes_runs(b) {
            continue;
        }
        want_c.clear();
        decode_block(b, k, &mut prod_c, &mut want_c).unwrap();
        want_lz.clear();
        decode_block(b, k, &mut prod_lz, &mut want_lz).unwrap();
        assert_eq!(want_c, want_lz);

        let recs = &mir_runs.runs;
        if k_eager
            .slots_baseline(
                n_mir,
                recs,
                b.orig_ptr,
                eager_budget(n_mir),
                false,
                &mut out_e,
            )
            .is_ok()
        {
            if let Ok((w, len, _)) = k_eager.induce_cells(eager_budget(n_mir), &mut out_e) {
                k_eager.write_owned(w, len, n_mir, &mut out_e);
                let mut unrle = Vec::new();
                mibz2::rle::unrle(&out_e, &mut unrle, k).unwrap();
                assert_eq!(unrle, want_c, "block {idx}: eager output mismatch");
                eager_ok += 1;
            }
        }
        if k_lazy
            .slots_lazy_baseline(
                n_mir,
                recs,
                b.orig_ptr,
                lazy_budget(n_mir),
                false,
                &mut out_l,
            )
            .is_ok()
        {
            if let Ok((w, len, _)) = k_lazy.induce_lazy(lazy_budget(n_mir), &mut out_l) {
                k_lazy.write_owned(w, len, n_mir, &mut out_l);
                let mut unrle = Vec::new();
                mibz2::rle::unrle(&out_l, &mut unrle, k).unwrap();
                assert_eq!(unrle, want_lz, "block {idx}: lazy output mismatch");
                lazy_ok += 1;
            }
        }
    }
    assert_eq!(eager_ok, prod_c.cells_counts().admitted);
    assert_eq!(lazy_ok, prod_lz.cells_counts().admitted);
    println!(
        "VERIFIED BASELINE: {}/{} blocks front-exact; eager {}/{} exact; lazy {}/{} exact",
        blocks.len(),
        blocks.len(),
        eager_ok,
        prod_c.cells_counts().admitted,
        lazy_ok,
        prod_lz.cells_counts().admitted
    );
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
enum Regime {
    Stream,
    Steady,
    Cold,
}

#[inline(never)]
fn run_profile_loop(
    blocks: &[Symbols],
    admitted_mask: &[bool],
    lazy: bool,
    regime: Regime,
    full_decode: bool,
    stride: usize,
) -> (usize, usize, usize, u64) {
    let k = Kernels::detect();
    let mut r = RunsMirror::default();
    let mut kern = MirrorKernel::default();
    let mut out = Vec::new();
    let mut n_blocks = 0usize;
    let mut total_recs = 0usize;
    let mut total_letters = 0usize;
    let mut checksum = 0u64;

    let mut adm_idx = 0usize;
    for (idx, b) in blocks.iter().enumerate() {
        let is_adm = admitted_mask[idx];
        if !is_adm {
            // In stream regime, non-admitted blocks (including runts!) truncate s.ll to their n
            // when they finish; simulate that exact `out.len()` boundary without charging their front.
            if matches!(regime, Regime::Stream) && b.syms.len() < 4096 {
                out.truncate(45.min(out.len()));
            }
            continue;
        }
        let take_this = adm_idx.is_multiple_of(stride);
        adm_idx += 1;
        if !take_this {
            continue;
        }

        let n = front_baseline(b, &mut r, k).unwrap();
        if matches!(regime, Regime::Cold) {
            out.clear();
        }
        let res = if lazy {
            kern.slots_lazy_baseline(n, &r.runs, b.orig_ptr, lazy_budget(n), false, &mut out)
        } else {
            kern.slots_baseline(n, &r.runs, b.orig_ptr, eager_budget(n), false, &mut out)
        };
        assert!(res.is_ok());
        if full_decode {
            let ind = if lazy {
                kern.induce_lazy(lazy_budget(n), &mut out)
            } else {
                kern.induce_cells(eager_budget(n), &mut out)
            };
            if let Ok((w, len, _cells)) = ind {
                kern.write_owned(w, len, n, &mut out);
                checksum = checksum.wrapping_add(out[0] as u64);
            } else {
                out.truncate(n.min(out.len()));
            }
        } else {
            if out.len() > n {
                out.truncate(n);
            }
            checksum = checksum.wrapping_add(kern.letters as u64);
        }
        n_blocks += 1;
        total_recs += r.runs.len();
        total_letters += kern.letters;
    }
    (n_blocks, total_recs, total_letters, black_box(checksum))
}

#[inline(never)]
fn run_profile_loop_prewarmed_steady(
    blocks: &[Symbols],
    admitted_indices: &[usize],
    lazy: bool,
    full_decode: bool,
) -> (usize, usize, usize, u64) {
    let k = Kernels::detect();
    let mut r = RunsMirror::default();
    let mut kern = MirrorKernel::default();
    let mut out = if full_decode {
        Vec::new()
    } else {
        vec![0u8; 900_000]
    };
    let mut n_blocks = 0usize;
    let mut total_recs = 0usize;
    let mut total_letters = 0usize;
    let mut checksum = 0u64;

    for &idx in admitted_indices {
        let b = &blocks[idx];
        let n = front_baseline(b, &mut r, k).unwrap();
        let res = if lazy {
            kern.slots_lazy_baseline(n, &r.runs, b.orig_ptr, lazy_budget(n), false, &mut out)
        } else {
            kern.slots_baseline(n, &r.runs, b.orig_ptr, eager_budget(n), false, &mut out)
        };
        assert!(res.is_ok());
        if full_decode {
            let ind = if lazy {
                kern.induce_lazy(lazy_budget(n), &mut out)
            } else {
                kern.induce_cells(eager_budget(n), &mut out)
            };
            if let Ok((w, len, _)) = ind {
                kern.write_owned(w, len, n, &mut out);
                checksum = checksum.wrapping_add(out[0] as u64);
            } else {
                out.truncate(n.min(out.len()));
            }
        } else {
            out.truncate(n.min(out.len()));
            checksum = checksum.wrapping_add(kern.letters as u64);
        }
        n_blocks += 1;
        total_recs += r.runs.len();
        total_letters += kern.letters;
    }
    (n_blocks, total_recs, total_letters, black_box(checksum))
}

fn compute_admitted(blocks: &[Symbols], lazy: bool) -> (Vec<bool>, Vec<usize>) {
    let k = Kernels::detect();
    let mut r = RunsMirror::default();
    let mut kern = MirrorKernel::default();
    let mut out = Vec::new();
    let mut mask = vec![false; blocks.len()];
    let mut indices = Vec::new();
    for (idx, b) in blocks.iter().enumerate() {
        if !runs::takes_runs(b) {
            continue;
        }
        let n = front_baseline(b, &mut r, k).unwrap();
        let ok = if lazy {
            kern.slots_lazy_baseline(n, &r.runs, b.orig_ptr, lazy_budget(n), false, &mut out)
                .is_ok()
                && kern.induce_lazy(lazy_budget(n), &mut out).is_ok()
        } else {
            kern.slots_baseline(n, &r.runs, b.orig_ptr, eager_budget(n), false, &mut out)
                .is_ok()
                && kern.induce_cells(eager_budget(n), &mut out).is_ok()
        };
        if ok {
            mask[idx] = true;
            indices.push(idx);
        }
    }
    (mask, indices)
}

fn bench_baseline(bz2_path: &Path, rounds: usize) {
    let blocks = load_symbol_blocks(bz2_path);
    let k = Kernels::detect();
    for &(label, lazy) in &[("eager", false), ("lazy", true)] {
        let (_, indices) = compute_admitted(&blocks, lazy);
        let mut t_front = Vec::new();
        let mut t_slots_steady = Vec::new();
        let mut t_slots_hwm = Vec::new();
        let mut t_induce = Vec::new();
        let mut t_write = Vec::new();

        for _ in 0..rounds {
            let mut r = RunsMirror::default();
            let mut kern = MirrorKernel::default();
            let mut out = vec![0u8; 900_000];
            let mut d_front = 0u128;
            let mut d_slots = 0u128;
            let mut d_induce = 0u128;
            let mut d_write = 0u128;
            for &idx in &indices {
                let b = &blocks[idx];
                let t0 = Instant::now();
                let n = front_baseline(b, &mut r, k).unwrap();
                let t1 = Instant::now();
                if lazy {
                    kern.slots_lazy_baseline(
                        n,
                        &r.runs,
                        b.orig_ptr,
                        lazy_budget(n),
                        false,
                        &mut out,
                    )
                    .unwrap();
                } else {
                    kern.slots_baseline(n, &r.runs, b.orig_ptr, eager_budget(n), false, &mut out)
                        .unwrap();
                }
                let t2 = Instant::now();
                let (w, len, _) = if lazy {
                    kern.induce_lazy(lazy_budget(n), &mut out).unwrap()
                } else {
                    kern.induce_cells(eager_budget(n), &mut out).unwrap()
                };
                let t3 = Instant::now();
                kern.write_owned(w, len, n, &mut out);
                let t4 = Instant::now();
                black_box(&out);
                d_front += (t1 - t0).as_nanos();
                d_slots += (t2 - t1).as_nanos();
                d_induce += (t3 - t2).as_nanos();
                d_write += (t4 - t3).as_nanos();
            }
            t_front.push(d_front as f64 / 1e6);
            t_slots_steady.push(d_slots as f64 / 1e6);
            t_induce.push(d_induce as f64 / 1e6);
            t_write.push(d_write as f64 / 1e6);

            let mut d_slots_hwm = 0u128;
            for &idx in &indices {
                let b = &blocks[idx];
                let n = front_baseline(b, &mut r, k).unwrap();
                let t1 = Instant::now();
                if lazy {
                    kern.slots_lazy_baseline(
                        n,
                        &r.runs,
                        b.orig_ptr,
                        lazy_budget(n),
                        false,
                        &mut out,
                    )
                    .unwrap();
                } else {
                    kern.slots_baseline(n, &r.runs, b.orig_ptr, eager_budget(n), false, &mut out)
                        .unwrap();
                }
                let t2 = Instant::now();
                out.truncate(n.min(out.len()));
                d_slots_hwm += (t2 - t1).as_nanos();
            }
            t_slots_hwm.push(d_slots_hwm as f64 / 1e6);
        }
        let med = |v: &mut Vec<f64>| {
            v.sort_by(|a, b| a.total_cmp(b));
            v[v.len() / 2]
        };
        let mf = med(&mut t_front);
        let ms = med(&mut t_slots_steady);
        let msh = med(&mut t_slots_hwm);
        let mi = med(&mut t_induce);
        let mw = med(&mut t_write);
        let mtot = mf + ms + mi + mw;
        println!(
            "BENCH {label} ({} blocks, {rounds}r median ms): front={mf:.2} ({:.1}%)  slots={ms:.2} ({:.1}%; warm_hwm={msh:.2})  induce={mi:.2} ({:.1}%)  write={mw:.2} ({:.1}%)  total={mtot:.2}",
            indices.len(),
            100.0 * mf / mtot,
            100.0 * ms / mtot,
            100.0 * mi / mtot,
            100.0 * mw / mtot,
        );
    }
}

fn check_one_symbol_block(
    b: &Symbols,
    k: Kernels,
    forced: bool,
    expect_fast_path: Option<bool>,
    check_output: bool,
    tag: &str,
) {
    let mut r_base = RunsMirror::default();
    let mut r_la = RunsLeverA::default();
    let mut r_la_sc = RunsLeverA::default();
    let n_base = front_baseline(b, &mut r_base, k);
    let n_la = front_lever_a(b, &mut r_la, k);
    let n_sc = front_scalar_lever_a(b, &b.syms, &mut r_la_sc);
    assert_eq!(n_base, n_la, "{tag}: front Result mismatch (avx2)");
    assert_eq!(n_base, n_sc, "{tag}: front Result mismatch (scalar)");
    let Ok(n) = n_base else { return };
    assert_eq!(r_base.runs, r_la.runs, "{tag}: runs mismatch (avx2)");
    assert_eq!(r_base.counts, r_la.counts, "{tag}: counts mismatch (avx2)");
    assert_eq!(r_base.runs, r_la_sc.runs, "{tag}: runs mismatch (scalar)");
    assert_eq!(
        r_base.counts, r_la_sc.counts,
        "{tag}: counts mismatch (scalar)"
    );
    assert_eq!(
        r_la.counts_valid, r_la_sc.counts_valid,
        "{tag}: counts_valid avx2 vs scalar mismatch"
    );
    if let Some(want_fast) = expect_fast_path {
        assert_eq!(
            r_la.counts_valid, want_fast,
            "{tag}: unexpected counts_valid={}",
            r_la.counts_valid
        );
    }
    if r_la.counts_valid {
        assert_eq!(
            r_la.letter_cnt, r_la_sc.letter_cnt,
            "{tag}: letter_cnt mismatch"
        );
        assert_eq!(r_la.prim_ia, r_la_sc.prim_ia, "{tag}: prim_ia mismatch");
        assert_eq!(r_la.prim_ib, r_la_sc.prim_ib, "{tag}: prim_ib mismatch");
        assert_eq!(r_la.prim_cz, r_la_sc.prim_cz, "{tag}: prim_cz mismatch");
        assert_eq!(
            r_la.prim_start, r_la_sc.prim_start,
            "{tag}: prim_start mismatch"
        );
        assert_eq!(
            r_la.prim_total, r_la_sc.prim_total,
            "{tag}: prim_total mismatch"
        );
    }

    let e_budget = if forced { n } else { eager_budget(n) };
    let l_budget = if forced { n } else { lazy_budget(n) };

    // Eager slots exact snapshot & route decision
    let mut ke_b = MirrorKernel::default();
    let mut ke_a = MirrorKernel::default();
    let mut out_eb = Vec::new();
    let mut out_ea = Vec::new();
    let re_b = ke_b.slots_baseline(n, &r_base.runs, b.orig_ptr, e_budget, forced, &mut out_eb);
    let re_a = slots_lever_a(
        &mut ke_a,
        &r_la,
        n,
        b.orig_ptr,
        e_budget,
        forced,
        &mut out_ea,
    );
    assert_eq!(re_b, re_a, "{tag}: eager route decision mismatch");
    if re_b.is_ok() {
        assert_eq!(
            ke_b.eager_snapshot(&out_eb),
            ke_a.eager_snapshot(&out_ea),
            "{tag}: eager prepared slots snapshot mismatch"
        );
        if check_output {
            let ib = ke_b.induce_cells(e_budget, &mut out_eb);
            let ia = ke_a.induce_cells(e_budget, &mut out_ea);
            assert_eq!(ib, ia, "{tag}: eager induce mismatch");
            if let Ok((w, len, _)) = ib {
                ke_b.write_owned(w, len, n, &mut out_eb);
                ke_a.write_owned(w, len, n, &mut out_ea);
                assert_eq!(out_eb, out_ea, "{tag}: eager output mismatch");
            }
        }
    }

    // Lazy slots exact snapshot & route decision
    let mut kl_b = MirrorKernel::default();
    let mut kl_a = MirrorKernel::default();
    let mut out_lb = Vec::new();
    let mut out_la = Vec::new();
    let rl_b = kl_b.slots_lazy_baseline(n, &r_base.runs, b.orig_ptr, l_budget, forced, &mut out_lb);
    let rl_a = slots_lazy_lever_a(
        &mut kl_a,
        &r_la,
        n,
        b.orig_ptr,
        l_budget,
        forced,
        &mut out_la,
    );
    assert_eq!(rl_b, rl_a, "{tag}: lazy route decision mismatch");
    if rl_b.is_ok() {
        assert_eq!(
            kl_b.lazy_snapshot(&out_lb),
            kl_a.lazy_snapshot(&out_la),
            "{tag}: lazy prepared slots snapshot mismatch"
        );
        if check_output {
            let ib = kl_b.induce_lazy(l_budget, &mut out_lb);
            let ia = kl_a.induce_lazy(l_budget, &mut out_la);
            assert_eq!(ib, ia, "{tag}: lazy induce mismatch");
            if let Ok((w, len, _)) = ib {
                kl_b.write_owned(w, len, n, &mut out_lb);
                kl_a.write_owned(w, len, n, &mut out_la);
                assert_eq!(out_lb, out_la, "{tag}: lazy output mismatch");
            }
        }
    }
}

fn verify_lever_a(bz2_path: &Path, guard_paths: &[&Path]) {
    let k = Kernels::detect();

    // 1. Exhaustive small columns: binary n=1..=10, ternary n=1..=7, every p in 0..n (39,758 cases)
    let mut small_cases = 0usize;
    let mut col = Vec::new();
    for &(alpha, max_n) in &[(2usize, 10usize), (3usize, 7usize)] {
        for n in 1..=max_n {
            let total = alpha.pow(n as u32);
            for mask in 0..total {
                col.clear();
                let mut x = mask;
                for _ in 0..n {
                    col.push((x % alpha) as u8);
                    x /= alpha;
                }
                for p in 0..n as u32 {
                    let sym = column_to_symbols(&col, p);
                    check_one_symbol_block(&sym, k, true, Some(true), true, "exhaustive");
                    // Also check unforced admission parity on the same block
                    check_one_symbol_block(
                        &sym,
                        k,
                        false,
                        Some(true),
                        false,
                        "exhaustive-unforced",
                    );
                    // Spot-check oracle on first 500 cases
                    if small_cases < 500 {
                        let want = lf_walk_oracle(&col, p);
                        let mut r_la = RunsLeverA::default();
                        let rn = front_lever_a(&sym, &mut r_la, k).unwrap();
                        let mut ke = MirrorKernel::default();
                        let mut out = Vec::new();
                        slots_lever_a(&mut ke, &r_la, rn, p, rn, true, &mut out).unwrap();
                        let (w, len, _) = ke.induce_cells(rn, &mut out).unwrap();
                        ke.write_owned(w, len, rn, &mut out);
                        assert_eq!(out, want);
                    }
                    small_cases += 1;
                }
            }
        }
    }
    println!("PASS exhaustive small columns: {small_cases}/39758 (forced+unforced, eager+lazy, avx2+scalar)");

    // 2. Adversarial synthetic cases:
    // (a) Non-injective seq_to_unseq (repeated bytes -> adjacent same-byte literals!)
    {
        let mut s2u = [0u8; 256];
        s2u[0] = b'A';
        s2u[1] = b'A'; // duplicate!
        s2u[2] = b'B';
        let sym = Symbols {
            crc: 0,
            orig_ptr: 5,
            seq_to_unseq: s2u,
            // opening RUNB (2 'A'), lit 2 ('A' again!), RUNA (1 'A'), lit 3 ('B'), lit 2 ('A'), EOB=4
            syms: vec![1, 2, 0, 3, 2, 0, 0, 4],
            eob: 4,
            max_len: 100_000,
        };
        check_one_symbol_block(&sym, k, true, Some(false), true, "non-injective-s2u");
    }
    // (b) Multi-record runs (>127 rows) both as opening run and interior run, p at every boundary
    {
        let mut ll = Vec::new();
        ll.extend(std::iter::repeat_n(b'a', 300)); // opening run: 3 records (127+127+46)
        ll.extend(std::iter::repeat_n(b'b', 1));
        ll.extend(std::iter::repeat_n(b'c', 254)); // exact multiple of 127: 2 records
        ll.extend(std::iter::repeat_n(b'd', 128)); // 127 + 1
        ll.extend(std::iter::repeat_n(b'a', 500)); // 4 records
        ll.extend(std::iter::repeat_n(b'e', 17));
        let n = ll.len() as u32;
        for p in [
            0,
            1,
            126,
            127,
            128,
            253,
            254,
            299,
            300,
            301,
            427,
            428,
            554,
            555,
            682,
            683,
            n - 1,
        ] {
            let sym = column_to_symbols(&ll, p);
            check_one_symbol_block(&sym, k, true, Some(true), true, &format!("long-run-p{p}"));
            check_one_symbol_block(
                &sym,
                k,
                false,
                Some(true),
                false,
                &format!("long-run-unforced-p{p}"),
            );
        }
        // Invalid p >= n
        let sym_bad_p = column_to_symbols(&ll, n);
        check_one_symbol_block(&sym_bad_p, k, true, Some(false), false, "bad-p-eq-n");
        // Mismatched p override in slots_lever_a (falls back cleanly to baseline)
        let sym_p0 = column_to_symbols(&ll, 0);
        let mut r_la = RunsLeverA::default();
        let rn = front_lever_a(&sym_p0, &mut r_la, k).unwrap();
        assert!(r_la.counts_valid);
        let mut kb = MirrorKernel::default();
        let mut ka = MirrorKernel::default();
        let mut ob = Vec::new();
        let mut oa = Vec::new();
        kb.slots_baseline(rn, &r_la.runs, 42, rn, true, &mut ob)
            .unwrap();
        slots_lever_a(&mut ka, &r_la, rn, 42, rn, true, &mut oa).unwrap();
        assert_eq!(kb.eager_snapshot(&ob), ka.eager_snapshot(&oa));
    }
    println!("PASS adversarial synthetic cases (non-injective s2u, multi-record >127 runs, p boundaries, p override)");

    // 3. All 431 real Wikidata blocks (reusing buffers across blocks just like production!)
    let blocks = load_symbol_blocks(bz2_path);
    let mut r_prod = Runs::default();
    let mut r_la = RunsLeverA::default();
    let mut ke_b = MirrorKernel::default();
    let mut ke_a = MirrorKernel::default();
    let mut kl_b = MirrorKernel::default();
    let mut kl_a = MirrorKernel::default();
    let mut out_eb = Vec::new();
    let mut out_ea = Vec::new();
    let mut out_lb = Vec::new();
    let mut out_la = Vec::new();
    let mut fast_hits = 0usize;
    let mut eager_ok = 0usize;
    let mut lazy_ok = 0usize;

    for (idx, b) in blocks.iter().enumerate() {
        let n_prod = runs::front(b, &mut r_prod, k).unwrap();
        let n_la = front_lever_a(b, &mut r_la, k).unwrap();
        assert_eq!(n_prod, n_la, "wikidata blk {idx}: len");
        assert_eq!(
            r_prod.records(),
            r_la.runs.as_slice(),
            "wikidata blk {idx}: recs"
        );
        if r_la.counts_valid {
            fast_hits += 1;
        }
        if !runs::takes_runs(b) {
            continue;
        }
        let re_b = ke_b.slots_baseline(
            n_la,
            &r_la.runs,
            b.orig_ptr,
            eager_budget(n_la),
            false,
            &mut out_eb,
        );
        let re_a = slots_lever_a(
            &mut ke_a,
            &r_la,
            n_la,
            b.orig_ptr,
            eager_budget(n_la),
            false,
            &mut out_ea,
        );
        assert_eq!(re_b, re_a, "wikidata blk {idx}: eager route decision");
        if re_b.is_ok() {
            assert_eq!(
                ke_b.eager_snapshot(&out_eb),
                ke_a.eager_snapshot(&out_ea),
                "wikidata blk {idx}: eager slots snapshot"
            );
            let ib = ke_b.induce_cells(eager_budget(n_la), &mut out_eb);
            let ia = ke_a.induce_cells(eager_budget(n_la), &mut out_ea);
            assert_eq!(ib, ia, "wikidata blk {idx}: eager induce");
            if let Ok((w, len, _)) = ib {
                ke_b.write_owned(w, len, n_la, &mut out_eb);
                ke_a.write_owned(w, len, n_la, &mut out_ea);
                assert_eq!(out_eb, out_ea, "wikidata blk {idx}: eager output");
                eager_ok += 1;
            }
        }
        let rl_b = kl_b.slots_lazy_baseline(
            n_la,
            &r_la.runs,
            b.orig_ptr,
            lazy_budget(n_la),
            false,
            &mut out_lb,
        );
        let rl_a = slots_lazy_lever_a(
            &mut kl_a,
            &r_la,
            n_la,
            b.orig_ptr,
            lazy_budget(n_la),
            false,
            &mut out_la,
        );
        assert_eq!(rl_b, rl_a, "wikidata blk {idx}: lazy route decision");
        if rl_b.is_ok() {
            assert_eq!(
                kl_b.lazy_snapshot(&out_lb),
                kl_a.lazy_snapshot(&out_la),
                "wikidata blk {idx}: lazy slots snapshot"
            );
            let ib = kl_b.induce_lazy(lazy_budget(n_la), &mut out_lb);
            let ia = kl_a.induce_lazy(lazy_budget(n_la), &mut out_la);
            assert_eq!(ib, ia, "wikidata blk {idx}: lazy induce");
            if let Ok((w, len, _)) = ib {
                kl_b.write_owned(w, len, n_la, &mut out_lb);
                kl_a.write_owned(w, len, n_la, &mut out_la);
                assert_eq!(out_lb, out_la, "wikidata blk {idx}: lazy output");
                lazy_ok += 1;
            }
        }
    }
    println!(
        "PASS Wikidata 431/431 blocks: counts_valid={fast_hits}/431, eager_exact={eager_ok}/196, lazy_exact={lazy_ok}/228"
    );

    // 4. Guard corpora (records.bz2, random.bz2)
    let mut guard_blocks = 0usize;
    for gp in guard_paths {
        let gblks = load_symbol_blocks(gp);
        for (idx, b) in gblks.iter().enumerate() {
            check_one_symbol_block(
                b,
                k,
                false,
                Some(true),
                true,
                &format!("{}:{idx}", gp.display()),
            );
            check_one_symbol_block(
                b,
                k,
                true,
                Some(true),
                false,
                &format!("{}:{idx}:forced", gp.display()),
            );
            guard_blocks += 1;
        }
    }
    println!("PASS guard corpora: {guard_blocks} blocks (route + slots + output exact)");
}

#[inline(never)]
fn run_ab_profile_base(
    blocks: &[Symbols],
    indices: &[usize],
    lazy: bool,
    warm_hwm: bool,
    only_front: bool,
) -> (usize, usize, u64) {
    let k = Kernels::detect();
    let mut r = RunsMirror::default();
    let mut kern = MirrorKernel::default();
    let mut out = vec![0u8; 900_000];
    if warm_hwm && !only_front {
        // Pre-warm self.buf to HWM (excluded from steady comparison? Wait: run outside toggle or pre-size!)
        // We pre-allocate kern.buf to the known corpus HWM (12 MiB) BEFORE loop if warm_hwm!
        kern.buf = vec![0u8; 12 * 1024 * 1024];
    }
    run_ab_profile_base_inner(
        blocks, indices, lazy, only_front, k, &mut r, &mut kern, &mut out,
    )
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_ab_profile_base_inner(
    blocks: &[Symbols],
    indices: &[usize],
    lazy: bool,
    only_front: bool,
    k: Kernels,
    r: &mut RunsMirror,
    kern: &mut MirrorKernel,
    out: &mut Vec<u8>,
) -> (usize, usize, u64) {
    let mut recs = 0usize;
    let mut letters = 0usize;
    let mut ck = 0u64;
    for &idx in indices {
        let b = &blocks[idx];
        let n = front_baseline(b, r, k).unwrap();
        recs += r.runs.len();
        if only_front {
            ck = ck.wrapping_add(r.runs.len() as u64);
            continue;
        }
        if lazy {
            kern.slots_lazy_baseline(n, &r.runs, b.orig_ptr, lazy_budget(n), false, out)
                .unwrap();
        } else {
            kern.slots_baseline(n, &r.runs, b.orig_ptr, eager_budget(n), false, out)
                .unwrap();
        }
        out.truncate(n.min(out.len()));
        letters += kern.letters;
        ck = ck.wrapping_add(kern.letters as u64);
    }
    (recs, letters, black_box(ck))
}

#[inline(never)]
fn run_ab_profile_lever_a(
    blocks: &[Symbols],
    indices: &[usize],
    lazy: bool,
    warm_hwm: bool,
    only_front: bool,
) -> (usize, usize, u64) {
    let k = Kernels::detect();
    let mut r = RunsLeverA::default();
    let mut kern = MirrorKernel::default();
    let mut out = vec![0u8; 900_000];
    if warm_hwm && !only_front {
        kern.buf = vec![0u8; 12 * 1024 * 1024];
    }
    run_ab_profile_lever_a_inner(
        blocks, indices, lazy, only_front, k, &mut r, &mut kern, &mut out,
    )
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_ab_profile_lever_a_inner(
    blocks: &[Symbols],
    indices: &[usize],
    lazy: bool,
    only_front: bool,
    k: Kernels,
    r: &mut RunsLeverA,
    kern: &mut MirrorKernel,
    out: &mut Vec<u8>,
) -> (usize, usize, u64) {
    let mut recs = 0usize;
    let mut letters = 0usize;
    let mut ck = 0u64;
    for &idx in indices {
        let b = &blocks[idx];
        let n = front_lever_a(b, r, k).unwrap();
        recs += r.runs.len();
        if only_front {
            ck = ck.wrapping_add(r.runs.len() as u64);
            continue;
        }
        if lazy {
            slots_lazy_lever_a(kern, r, n, b.orig_ptr, lazy_budget(n), false, out).unwrap();
        } else {
            slots_lever_a(kern, r, n, b.orig_ptr, eager_budget(n), false, out).unwrap();
        }
        out.truncate(n.min(out.len()));
        letters += kern.letters;
        ck = ck.wrapping_add(kern.letters as u64);
    }
    (recs, letters, black_box(ck))
}

fn bench_ab(bz2_path: &Path, rounds: usize, tsv_out: Option<&Path>) {
    let blocks = load_symbol_blocks(bz2_path);
    let k = Kernels::detect();
    let (_, eager_idx) = compute_admitted(&blocks, false);
    let (_, lazy_idx) = compute_admitted(&blocks, true);
    let all_takes_runs: Vec<usize> = blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| runs::takes_runs(b))
        .map(|(i, _)| i)
        .collect();

    let mut tsv = String::from(
        "benchmark\tblocks\trounds\tbase_med_ms\tlever_a_med_ms\tratio_med\tratio_min\tratio_max\twins\n",
    );

    let run_pair = |name: &str,
                    indices: &[usize],
                    f_base: &dyn Fn(&[usize]) -> f64,
                    f_la: &dyn Fn(&[usize]) -> f64,
                    tsv: &mut String| {
        // Warmup 1 round each
        black_box(f_base(indices));
        black_box(f_la(indices));
        let mut bases = Vec::with_capacity(rounds);
        let mut las = Vec::with_capacity(rounds);
        let mut ratios = Vec::with_capacity(rounds);
        let mut wins = 0usize;
        for r in 0..rounds {
            let (tb, ta) = if r % 2 == 0 {
                let tb = f_base(indices);
                let ta = f_la(indices);
                (tb, ta)
            } else {
                let ta = f_la(indices);
                let tb = f_base(indices);
                (tb, ta)
            };
            bases.push(tb);
            las.push(ta);
            let rat = ta / tb;
            if rat < 1.0 {
                wins += 1;
            }
            ratios.push(rat);
        }
        bases.sort_by(|a, b| a.total_cmp(b));
        las.sort_by(|a, b| a.total_cmp(b));
        ratios.sort_by(|a, b| a.total_cmp(b));
        let bm = bases[rounds / 2];
        let am = las[rounds / 2];
        let rm = ratios[rounds / 2];
        let rmin = ratios[0];
        let rmax = ratios[rounds - 1];
        println!(
            "AB {name:34} ({:3} blks, {rounds}r): base={bm:7.2} ms  lever_a={am:7.2} ms  paired={rm:.4}x [{rmin:.4}..{rmax:.4}]  faster={wins}/{rounds}",
            indices.len()
        );
        tsv.push_str(&format!(
            "{name}\t{}\t{rounds}\t{bm:.3}\t{am:.3}\t{rm:.4}\t{rmin:.4}\t{rmax:.4}\t{wins}/{rounds}\n",
            indices.len()
        ));
    };

    // 1. Joint (front + slots) eager warm-HWM
    run_pair(
        "eager_joint_warm_hwm",
        &eager_idx,
        &|idxs| {
            let mut r = RunsMirror::default();
            let mut kern = MirrorKernel {
                buf: vec![0u8; 8 * 1024 * 1024],
                ..Default::default()
            };
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_baseline(b, &mut r, k).unwrap();
                kern.slots_baseline(n, &r.runs, b.orig_ptr, eager_budget(n), false, &mut out)
                    .unwrap();
                out.truncate(n.min(out.len()));
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &|idxs| {
            let mut r = RunsLeverA::default();
            let mut kern = MirrorKernel {
                buf: vec![0u8; 8 * 1024 * 1024],
                ..Default::default()
            };
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_lever_a(b, &mut r, k).unwrap();
                slots_lever_a(
                    &mut kern,
                    &r,
                    n,
                    b.orig_ptr,
                    eager_budget(n),
                    false,
                    &mut out,
                )
                .unwrap();
                out.truncate(n.min(out.len()));
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &mut tsv,
    );

    // 2. Joint (front + slots) eager fresh-HWM (including cold self.buf growth)
    run_pair(
        "eager_joint_fresh_hwm",
        &eager_idx,
        &|idxs| {
            let mut r = RunsMirror::default();
            let mut kern = MirrorKernel::default();
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_baseline(b, &mut r, k).unwrap();
                kern.slots_baseline(n, &r.runs, b.orig_ptr, eager_budget(n), false, &mut out)
                    .unwrap();
                out.truncate(n.min(out.len()));
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &|idxs| {
            let mut r = RunsLeverA::default();
            let mut kern = MirrorKernel::default();
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_lever_a(b, &mut r, k).unwrap();
                slots_lever_a(
                    &mut kern,
                    &r,
                    n,
                    b.orig_ptr,
                    eager_budget(n),
                    false,
                    &mut out,
                )
                .unwrap();
                out.truncate(n.min(out.len()));
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &mut tsv,
    );

    // 3. Joint (front + slots_lazy) lazy warm-HWM
    run_pair(
        "lazy_joint_warm_hwm",
        &lazy_idx,
        &|idxs| {
            let mut r = RunsMirror::default();
            let mut kern = MirrorKernel {
                buf: vec![0u8; 12 * 1024 * 1024],
                ..Default::default()
            };
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_baseline(b, &mut r, k).unwrap();
                kern.slots_lazy_baseline(n, &r.runs, b.orig_ptr, lazy_budget(n), false, &mut out)
                    .unwrap();
                out.truncate(n.min(out.len()));
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &|idxs| {
            let mut r = RunsLeverA::default();
            let mut kern = MirrorKernel {
                buf: vec![0u8; 12 * 1024 * 1024],
                ..Default::default()
            };
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_lever_a(b, &mut r, k).unwrap();
                slots_lazy_lever_a(
                    &mut kern,
                    &r,
                    n,
                    b.orig_ptr,
                    lazy_budget(n),
                    false,
                    &mut out,
                )
                .unwrap();
                out.truncate(n.min(out.len()));
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &mut tsv,
    );

    // 4. Joint (front + slots_lazy) lazy fresh-HWM
    run_pair(
        "lazy_joint_fresh_hwm",
        &lazy_idx,
        &|idxs| {
            let mut r = RunsMirror::default();
            let mut kern = MirrorKernel::default();
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_baseline(b, &mut r, k).unwrap();
                kern.slots_lazy_baseline(n, &r.runs, b.orig_ptr, lazy_budget(n), false, &mut out)
                    .unwrap();
                out.truncate(n.min(out.len()));
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &|idxs| {
            let mut r = RunsLeverA::default();
            let mut kern = MirrorKernel::default();
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_lever_a(b, &mut r, k).unwrap();
                slots_lazy_lever_a(
                    &mut kern,
                    &r,
                    n,
                    b.orig_ptr,
                    lazy_budget(n),
                    false,
                    &mut out,
                )
                .unwrap();
                out.truncate(n.min(out.len()));
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &mut tsv,
    );

    // 5. End-to-end eager (front + slots + induce_cells + write_owned)
    run_pair(
        "eager_full_e2e",
        &eager_idx,
        &|idxs| {
            let mut r = RunsMirror::default();
            let mut kern = MirrorKernel::default();
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_baseline(b, &mut r, k).unwrap();
                kern.slots_baseline(n, &r.runs, b.orig_ptr, eager_budget(n), false, &mut out)
                    .unwrap();
                let (w, len, _) = kern.induce_cells(eager_budget(n), &mut out).unwrap();
                kern.write_owned(w, len, n, &mut out);
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &|idxs| {
            let mut r = RunsLeverA::default();
            let mut kern = MirrorKernel::default();
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_lever_a(b, &mut r, k).unwrap();
                slots_lever_a(
                    &mut kern,
                    &r,
                    n,
                    b.orig_ptr,
                    eager_budget(n),
                    false,
                    &mut out,
                )
                .unwrap();
                let (w, len, _) = kern.induce_cells(eager_budget(n), &mut out).unwrap();
                kern.write_owned(w, len, n, &mut out);
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &mut tsv,
    );

    // 6. End-to-end lazy (front + slots_lazy + induce_lazy + write_owned)
    run_pair(
        "lazy_full_e2e",
        &lazy_idx,
        &|idxs| {
            let mut r = RunsMirror::default();
            let mut kern = MirrorKernel::default();
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_baseline(b, &mut r, k).unwrap();
                kern.slots_lazy_baseline(n, &r.runs, b.orig_ptr, lazy_budget(n), false, &mut out)
                    .unwrap();
                let (w, len, _) = kern.induce_lazy(lazy_budget(n), &mut out).unwrap();
                kern.write_owned(w, len, n, &mut out);
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &|idxs| {
            let mut r = RunsLeverA::default();
            let mut kern = MirrorKernel::default();
            let mut out = vec![0u8; 900_000];
            let t0 = Instant::now();
            for &idx in idxs {
                let b = &blocks[idx];
                let n = front_lever_a(b, &mut r, k).unwrap();
                slots_lazy_lever_a(
                    &mut kern,
                    &r,
                    n,
                    b.orig_ptr,
                    lazy_budget(n),
                    false,
                    &mut out,
                )
                .unwrap();
                let (w, len, _) = kern.induce_lazy(lazy_budget(n), &mut out).unwrap();
                kern.write_owned(w, len, n, &mut out);
            }
            black_box(&out);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &mut tsv,
    );

    // 7. Producer-only overhead on ALL 383 takes_runs blocks (pricing cost on non-Cells/OpenCells blocks!)
    run_pair(
        "front_only_all383_takes_runs",
        &all_takes_runs,
        &|idxs| {
            let mut r = RunsMirror::default();
            let t0 = Instant::now();
            let mut acc = 0usize;
            for &idx in idxs {
                let b = &blocks[idx];
                acc += front_baseline(b, &mut r, k).unwrap();
            }
            black_box(acc);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &|idxs| {
            let mut r = RunsLeverA::default();
            let t0 = Instant::now();
            let mut acc = 0usize;
            for &idx in idxs {
                let b = &blocks[idx];
                acc += front_lever_a(b, &mut r, k).unwrap();
            }
            black_box(acc);
            (Instant::now() - t0).as_nanos() as f64 / 1e6
        },
        &mut tsv,
    );

    if let Some(p) = tsv_out {
        if let Some(par) = p.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(p, tsv).unwrap();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Usage: {} <extract-wikidata|census|verify-baseline|verify-lever-a|profile|profile-ab|bench-baseline|bench-ab> ...",
            args[0]
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "extract-wikidata" => {
            extract_wikidata(Path::new(&args[2]), Path::new(&args[3]));
        }
        "census" => {
            let tsv = args.get(3).map(|s| Path::new(s.as_str()));
            run_census(Path::new(&args[2]), tsv);
        }
        "verify-baseline" => {
            verify_baseline(Path::new(&args[2]));
        }
        "verify-lever-a" => {
            let guards: Vec<&Path> = args[3..].iter().map(|s| Path::new(s.as_str())).collect();
            verify_lever_a(Path::new(&args[2]), &guards);
        }
        "profile" => {
            let bz2 = Path::new(&args[2]);
            let mode = args[3].as_str();
            let stride: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(4);
            let blocks = load_symbol_blocks(bz2);
            let lazy = mode.starts_with("lazy");
            let full = mode.ends_with("-full");
            let (mask, all_idx) = compute_admitted(&blocks, lazy);
            let strided: Vec<usize> = all_idx
                .iter()
                .copied()
                .enumerate()
                .filter(|(i, _)| i % stride == 0)
                .map(|(_, b)| b)
                .collect();
            let (nb, nr, nl, ck) = if mode.contains("steady") {
                run_profile_loop_prewarmed_steady(&blocks, &strided, lazy, full)
            } else if mode.contains("cold") {
                run_profile_loop(&blocks, &mask, lazy, Regime::Cold, full, stride)
            } else {
                run_profile_loop(&blocks, &mask, lazy, Regime::Stream, full, stride)
            };
            println!("PROFILE {mode} stride={stride}: blocks={nb} recs={nr} letters={nl} ck={ck}");
        }
        "profile-ab" => {
            let bz2 = Path::new(&args[2]);
            let cohort = args[3].as_str(); // eager | lazy | all383
            let arm = args[4].as_str(); // base | lever-a
            let hwm = args[5].as_str(); // warm | fresh
            let stride: usize = args.get(6).and_then(|s| s.parse().ok()).unwrap_or(4);
            let blocks = load_symbol_blocks(bz2);
            let (lazy, only_front, all_idx) = match cohort {
                "eager" => (false, false, compute_admitted(&blocks, false).1),
                "lazy" => (true, false, compute_admitted(&blocks, true).1),
                "all383" => (
                    false,
                    true,
                    blocks
                        .iter()
                        .enumerate()
                        .filter(|(_, b)| runs::takes_runs(b))
                        .map(|(i, _)| i)
                        .collect(),
                ),
                other => panic!("unknown cohort {other}"),
            };
            let strided: Vec<usize> = all_idx
                .iter()
                .copied()
                .enumerate()
                .filter(|(i, _)| i % stride == 0)
                .map(|(_, b)| b)
                .collect();
            let warm_hwm = hwm == "warm";
            let (nr, nl, ck) = match arm {
                "base" => run_ab_profile_base(&blocks, &strided, lazy, warm_hwm, only_front),
                "lever-a" => run_ab_profile_lever_a(&blocks, &strided, lazy, warm_hwm, only_front),
                other => panic!("unknown arm {other}"),
            };
            println!(
                "PROFILE_AB {cohort} {arm} {hwm} stride={stride}: blocks={} recs={nr} letters={nl} ck={ck}",
                strided.len()
            );
        }
        "bench-baseline" => {
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
            bench_baseline(Path::new(&args[2]), rounds);
        }
        "bench-ab" => {
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(11);
            let tsv = args.get(4).map(|s| Path::new(s.as_str()));
            bench_ab(Path::new(&args[2]), rounds, tsv);
        }
        other => {
            eprintln!("Unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
