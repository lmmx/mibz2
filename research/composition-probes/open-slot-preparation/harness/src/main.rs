mod proto;

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, Symbols, BLOCK_MAGIC};
use mibz2::bwt::{InverseBwt, OpenCells};
use mibz2::crc::crc32;
use mibz2::mtf::mtf;
use mibz2::rle::unrle;
use mibz2::runs::{front, takes_runs, Runs};
use mibz2::Kernels;
use proto::{
    extract_outq_ranks, front_avx2_candidate, front_avx2_control, OpenSlotScratch, ProtoRuns,
};
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::Instant;

const LIMIT: u32 = 16;

#[allow(dead_code)]
struct RawBlock {
    id: usize,
    window: String,
    window_block: usize,
    symbols: Symbols,
    n: usize,
    p: u32,
    crc: u32,
    recs: Vec<u16>,
    route: Route,
    thin_runs: usize,
    thick_runs: usize,
    merged_recs: usize,
    retained_m: usize,
    rle_out_len: usize,
    takes_runs_flag: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    OpenOutright,
    OpenLazyDense,
    OpenDenseBand,
    SegmentedRunsFallback,
    ColumnFallback,
}

impl Route {
    fn is_open(self) -> bool {
        matches!(
            self,
            Route::OpenOutright | Route::OpenLazyDense | Route::OpenDenseBand
        )
    }
}

fn decode_mtf_records(seq_to_unseq: &[u8; 256], syms: &[u16], eob: u16) -> (Vec<u16>, usize) {
    let mut mtf = *seq_to_unseq;
    let mut recs: Vec<u16> = Vec::with_capacity(syms.len());
    let mut n = 0usize;
    let mut push_run = |byte: u8, mut len: usize| {
        n += len;
        while len > 0 {
            let chunk = len.min(127);
            recs.push(((byte as u16) << 8) | (chunk as u16));
            len -= chunk;
        }
    };
    let mut i = 0usize;
    while i < syms.len() {
        let s = syms[i];
        if s == eob {
            break;
        }
        if s <= 1 {
            let mut run = 0usize;
            let mut pow = 1usize;
            while i < syms.len() && syms[i] <= 1 {
                run += if syms[i] == 0 { pow } else { 2 * pow };
                pow <<= 1;
                i += 1;
            }
            push_run(mtf[0], run);
        } else {
            let idx = (s - 1) as usize;
            let byte = mtf[idx];
            mtf.copy_within(0..idx, 1);
            mtf[0] = byte;
            let mut run = 1usize;
            i += 1;
            if i < syms.len() && syms[i] <= 1 {
                let mut pow = 1usize;
                while i < syms.len() && syms[i] <= 1 {
                    run += if syms[i] == 0 { pow } else { 2 * pow };
                    pow <<= 1;
                    i += 1;
                }
            }
            push_run(byte, run);
        }
    }
    (recs, n)
}

fn analyze_records(recs: &[u16], n: usize, p: u32) -> (Route, usize, usize, usize, usize) {
    let r = recs.len();
    let lazy_admit = n > 0 && n <= 900_000 && r * 64 >= n && r * 100 < n * 15;
    let in_outright = lazy_admit && r * 10 < n;
    let in_lazy_dense = lazy_admit && !in_outright;
    let in_dense_band = !lazy_admit && n > 0 && n <= 900_000 && r * 64 >= n && r * 100 < n * 21;

    let mut thin_runs = 0usize;
    let mut thick_runs = 0usize;
    let mut merged_recs = 0usize;
    let mut retained_m = 0usize;
    let mut strips = 0usize;
    let mut pos = 0u32;
    let mut i = 0usize;
    while i < r {
        let rec = recs[i];
        let c = (rec >> 8) as u8;
        let mut width = u32::from(rec & 0xFF);
        i += 1;
        while i < r && (recs[i] >> 8) as u8 == c {
            width += u32::from(recs[i] & 0xFF);
            i += 1;
            merged_recs += 1;
        }
        if width <= LIMIT {
            thin_runs += 1;
            retained_m += width as usize;
        } else {
            thick_runs += 1;
            if p >= pos && p < pos + width {
                retained_m += 1;
                if pos < p {
                    strips += 1;
                }
                if p + 1 < pos + width {
                    strips += 1;
                }
            } else {
                strips += 1;
            }
        }
        pos += width;
    }
    assert_eq!(pos as usize, n);

    let dense_m = 256_000usize.min((n as u64 * 27 / 100) as usize);
    let route = if (p as usize) >= n || n == 0 || n > 900_000 {
        Route::SegmentedRunsFallback
    } else if in_outright {
        Route::OpenOutright
    } else if in_lazy_dense {
        if retained_m <= dense_m && strips <= 16_384 {
            Route::OpenLazyDense
        } else {
            Route::SegmentedRunsFallback
        }
    } else if in_dense_band {
        if retained_m <= dense_m && strips <= 16_384 {
            Route::OpenDenseBand
        } else {
            Route::SegmentedRunsFallback
        }
    } else {
        Route::SegmentedRunsFallback
    };

    (route, thin_runs, thick_runs, merged_recs, retained_m)
}

fn load_blocks_from_bz2_stream(label: &str, data: &[u8]) -> Vec<RawBlock> {
    let k = Kernels::detect();
    let mut blocks = Vec::new();
    let mut open = OpenCells::default();
    let mut rle_out = Vec::new();
    let mut out = Vec::new();
    let mut ll = Vec::new();

    let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
        let mut br = Bits::at(data, b);
        ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == BLOCK_MAGIC
    });
    let Some(mut bit) = first else {
        return blocks;
    };
    let mut level = 9u32;
    if data.len() >= 4 && &data[0..3] == b"BZh" && (b'1'..=b'9').contains(&data[3]) {
        level = (data[3] - b'0') as u32;
    }
    let mut syms = Vec::new();
    let mut w_blk = 0usize;
    loop {
        let mut br = Bits::at(data, bit);
        let item = read_item(&mut br, level, syms);
        if br.overran() {
            break;
        }
        let end = br.bit_pos();
        match item {
            Ok(Item::Block(b)) => {
                let p = b.orig_ptr;
                let crc = b.crc;
                let tr = takes_runs(&b);
                let (n, recs, route, thin_runs, thick_runs, merged_recs, retained_m) = if tr {
                    let mut r = Runs::default();
                    let n = front(&b, &mut r, k)
                        .unwrap_or_else(|e| panic!("{label} block {w_blk}: runs::front: {e}"));
                    let (recs, n2) = decode_mtf_records(&b.seq_to_unseq, &b.syms, b.eob);
                    assert_eq!(n, n2);
                    out.clear();
                    assert!(open.invert_runs(&r, n, p, &mut out, k));
                    assert_eq!(out.len(), n);
                    let (route, thin, thick, merged, m) = analyze_records(&recs, n, p);
                    (n, recs, route, thin, thick, merged, m)
                } else {
                    let mut counts = [0u32; 256];
                    ll.clear();
                    mtf(&b, &mut ll, &mut counts, k)
                        .unwrap_or_else(|e| panic!("{label} block {w_blk}: mtf: {e}"));
                    let n = ll.len();
                    out.clear();
                    open.invert(&ll, &counts, p, &mut out);
                    assert_eq!(out.len(), n);
                    (n, Vec::new(), Route::ColumnFallback, 0, 0, 0, 0)
                };

                rle_out.clear();
                unrle(&out, &mut rle_out, k)
                    .unwrap_or_else(|e| panic!("{label} block {w_blk}: unrle: {e}"));
                let computed = crc32(&rle_out, k);
                assert_eq!(
                    computed, crc,
                    "CRC mismatch on {label} block {w_blk}: got {computed:#x} want {crc:#x}"
                );
                let rle_out_len = rle_out.len();

                blocks.push(RawBlock {
                    id: blocks.len(),
                    window: label.to_string(),
                    window_block: w_blk,
                    symbols: b,
                    n,
                    p,
                    crc,
                    recs,
                    route,
                    thin_runs,
                    thick_runs,
                    merged_recs,
                    retained_m,
                    rle_out_len,
                    takes_runs_flag: tr,
                });
                syms = Vec::new();
                bit = end;
                w_blk += 1;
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
            Err((e, _)) => panic!("{label} at bit {bit}: {e}"),
        }
    }
    blocks
}

fn load_wikidata_blocks(windows_dir: &Path) -> Vec<RawBlock> {
    let mut blocks = Vec::new();
    for w_idx in 0..12 {
        let name = format!("w{w_idx:02}");
        let path = windows_dir.join(format!("{name}.bin"));
        let data = std::fs::read(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        let wb = load_blocks_from_bz2_stream(&name, &data);
        for mut b in wb {
            b.id = blocks.len();
            blocks.push(b);
        }
    }
    blocks
}

#[inline(never)]
fn run_shipped_front(b: &Symbols, r: &mut Runs, k: Kernels) -> usize {
    front(b, r, k).expect("runs::front failed")
}

#[inline(never)]
fn run_shipped_invert(
    open: &mut OpenCells,
    r: &Runs,
    n: usize,
    p: u32,
    out: &mut Vec<u8>,
    k: Kernels,
) -> bool {
    open.invert_runs(r, n, p, out, k)
}

fn cmd_census(windows_dir: &Path) {
    let blocks = load_wikidata_blocks(windows_dir);
    let mut by_route = [0usize; 5];
    let mut rows_by_route = [0usize; 5];
    let mut open_recs = 0usize;
    let mut open_thin = 0usize;
    let mut open_thick = 0usize;
    let mut open_merged = 0usize;
    let mut open_m = 0usize;
    let mut total_decoded_bytes = 0usize;

    let mut prev_out_len = 0usize;
    let mut recycled_zero_bytes = 0usize;
    let mut cleared_zero_bytes = 0usize;

    for b in &blocks {
        let idx = match b.route {
            Route::OpenOutright => 0,
            Route::OpenLazyDense => 1,
            Route::OpenDenseBand => 2,
            Route::SegmentedRunsFallback => 3,
            Route::ColumnFallback => 4,
        };
        by_route[idx] += 1;
        rows_by_route[idx] += b.n;
        total_decoded_bytes += b.rle_out_len;
        if b.route.is_open() {
            open_recs += b.recs.len();
            open_thin += b.thin_runs;
            open_thick += b.thick_runs;
            open_merged += b.merged_recs;
            open_m += b.retained_m;
            let need = b.n + 16;
            cleared_zero_bytes += need;
            if prev_out_len < need {
                recycled_zero_bytes += need - prev_out_len;
            }
            prev_out_len = b.rle_out_len;
        }
    }

    let open_blks = by_route[0] + by_route[1] + by_route[2];
    let open_runs = open_thin + open_thick;
    println!("total_blocks: {}", blocks.len());
    println!("total_decoded_bytes: {}", total_decoded_bytes);
    println!(
        "routes: open_outright={} ({} rows), open_lazy_dense={} ({} rows), open_dense_band={} ({} rows), seg_runs_fallback={} ({} rows), col_fallback={} ({} rows)",
        by_route[0], rows_by_route[0],
        by_route[1], rows_by_route[1],
        by_route[2], rows_by_route[2],
        by_route[3], rows_by_route[3],
        by_route[4], rows_by_route[4],
    );
    println!(
        "open_totals: blocks={} rows={} records={} maximal_runs={} merged_recs={} ({:.3}% of recs) thin_runs={} ({:.2}%) thick_runs={} ({:.2}%) retained_m={}",
        open_blks,
        rows_by_route[0] + rows_by_route[1] + rows_by_route[2],
        open_recs,
        open_runs,
        open_merged,
        100.0 * open_merged as f64 / open_recs as f64,
        open_thin,
        100.0 * open_thin as f64 / open_runs as f64,
        open_thick,
        100.0 * open_thick as f64 / open_runs as f64,
        open_m,
    );
    println!(
        "out_resize_zero_bytes: recycled_1w={} ({:.2} KiB/blk, {:.3}% of cleared) cleared={} ({:.2} KiB/blk)",
        recycled_zero_bytes,
        recycled_zero_bytes as f64 / open_blks as f64 / 1024.0,
        100.0 * recycled_zero_bytes as f64 / cleared_zero_bytes as f64,
        cleared_zero_bytes,
        cleared_zero_bytes as f64 / open_blks as f64 / 1024.0,
    );
}

fn cmd_cg_shipped(windows_dir: &Path, stride: usize, mode: &str) {
    let blocks = load_wikidata_blocks(windows_dir);
    let open_blocks: Vec<&RawBlock> = blocks.iter().filter(|b| b.route.is_open()).collect();
    let sample: Vec<&RawBlock> = open_blocks.iter().step_by(stride).copied().collect();

    let k = Kernels::detect();
    let mut r = Runs::default();
    let mut open = OpenCells::default();
    let mut out = Vec::with_capacity(960_000);

    if mode != "cold-alloc" {
        let b0 = sample[0];
        let n0 = front(&b0.symbols, &mut r, k).expect("warmup front");
        assert!(open.invert_runs(&r, n0, b0.p, &mut out, k));
        if mode == "recycled" {
            out.resize(b0.rle_out_len, 0);
        }
    }

    let mut total_recs = 0usize;
    let mut total_runs = 0usize;
    let mut total_rows = 0usize;
    let mut checksum = 0u64;

    for b in &sample {
        if mode == "cleared" {
            out.clear();
        }
        let n = run_shipped_front(&b.symbols, &mut r, k);
        debug_assert_eq!(n, b.n);
        let ok = run_shipped_invert(&mut open, &r, n, b.p, &mut out, k);
        assert!(ok && out.len() == n);
        checksum ^= out[0] as u64 ^ ((out[n - 1] as u64) << 8);
        if mode == "recycled" && out.len() > b.rle_out_len {
            out.truncate(b.rle_out_len);
        }
        total_recs += b.recs.len();
        total_runs += b.thin_runs + b.thick_runs;
        total_rows += b.n;
    }
    black_box(checksum);
    eprintln!(
        "cg-shipped mode={mode} stride={stride} blocks={} rows={} recs={} runs={} checksum={checksum:#x}",
        sample.len(),
        total_rows,
        total_recs,
        total_runs
    );
}

fn cmd_wall_shipped(windows_dir: &Path, rounds: usize) {
    let blocks = load_wikidata_blocks(windows_dir);
    let open_blocks: Vec<&RawBlock> = blocks.iter().filter(|b| b.route.is_open()).collect();
    let k = Kernels::detect();

    for mode in ["recycled", "cleared"] {
        let mut r = Runs::default();
        let mut open = OpenCells::default();
        let mut out = Vec::with_capacity(960_000);
        for b in &open_blocks {
            if mode == "cleared" {
                out.clear();
            }
            let n = run_shipped_front(&b.symbols, &mut r, k);
            assert!(run_shipped_invert(&mut open, &r, n, b.p, &mut out, k));
        }

        let mut front_ms_v = Vec::with_capacity(rounds);
        let mut inv_ms_v = Vec::with_capacity(rounds);
        let mut tot_ms_v = Vec::with_capacity(rounds);

        for _ in 0..rounds {
            let mut front_ns = 0u128;
            let mut inv_ns = 0u128;
            let t_all = Instant::now();
            for b in &open_blocks {
                if mode == "cleared" {
                    out.clear();
                }
                let t0 = Instant::now();
                let n = run_shipped_front(&b.symbols, &mut r, k);
                let t1 = Instant::now();
                let ok = run_shipped_invert(&mut open, &r, n, b.p, &mut out, k);
                let t2 = Instant::now();
                assert!(ok);
                black_box(out[0]);
                front_ns += (t1 - t0).as_nanos();
                inv_ns += (t2 - t1).as_nanos();
            }
            let tot_ns = t_all.elapsed().as_nanos();
            front_ms_v.push(front_ns as f64 / 1e6);
            inv_ms_v.push(inv_ns as f64 / 1e6);
            tot_ms_v.push(tot_ns as f64 / 1e6);
        }
        front_ms_v.sort_by(|a, b| a.total_cmp(b));
        inv_ms_v.sort_by(|a, b| a.total_cmp(b));
        tot_ms_v.sort_by(|a, b| a.total_cmp(b));
        let mid = rounds / 2;
        println!(
            "wall-shipped mode={mode} blocks={} rounds={rounds}: front_med={:.2} ms invert_med={:.2} ms total_med={:.2} ms",
            open_blocks.len(),
            front_ms_v[mid],
            inv_ms_v[mid],
            tot_ms_v[mid],
        );
    }
}

fn verify_block_slice(label: &str, blocks: &[RawBlock]) {
    let mut r_ctl = ProtoRuns::default();
    let mut r_cnd = ProtoRuns::default();
    let mut s_ctl = OpenSlotScratch::default();
    let mut s_cnd = OpenSlotScratch::default();
    let mut out_ctl = Vec::with_capacity(960_000);
    let mut out_cnd = Vec::with_capacity(960_000);

    let mut checked_runs = 0usize;
    let mut checked_open = 0usize;
    let mut checked_fallback = 0usize;

    for b in blocks {
        if !b.takes_runs_flag {
            continue;
        }
        checked_runs += 1;
        let n_ctl = unsafe { front_avx2_control(&b.symbols, &b.symbols.syms, &mut r_ctl) }
            .expect("control front_avx2");
        let n_cnd = unsafe { front_avx2_candidate(&b.symbols, &b.symbols.syms, &mut r_cnd) }
            .expect("candidate front_avx2");
        assert_eq!(n_ctl, b.n);
        assert_eq!(n_cnd, n_ctl, "{label} blk {}: n mismatch", b.id);
        assert_eq!(
            r_cnd.runs, r_ctl.runs,
            "{label} blk {}: runs mismatch",
            b.id
        );
        assert_eq!(
            r_cnd.runs, b.recs,
            "{label} blk {}: vs ref recs mismatch",
            b.id
        );

        let f_ctl = s_ctl.prepare_slots::<false>(&r_ctl, n_ctl, b.p, &mut out_ctl);
        let f_cnd = s_cnd.prepare_slots::<true>(&r_cnd, n_cnd, b.p, &mut out_cnd);
        assert_eq!(
            f_cnd.is_some(),
            f_ctl.is_some(),
            "{label} blk {}: route decision mismatch",
            b.id
        );
        assert_eq!(
            f_ctl.is_some(),
            b.route.is_open(),
            "{label} blk {}: vs census route mismatch",
            b.id
        );

        if let (Some(fc), Some(fn_)) = (f_ctl, f_cnd) {
            checked_open += 1;
            assert_eq!(fn_, fc, "{label} blk {}: FirstOut mismatch", b.id);
            assert_eq!(
                &s_cnd.edges[..3 * fn_.ns],
                &s_ctl.edges[..3 * fc.ns],
                "{label} blk {}: edges mismatch",
                b.id
            );
            assert_eq!(
                s_cnd.spill.cuts, s_ctl.spill.cuts,
                "{label} blk {}: spill.cuts mismatch",
                b.id
            );
            let q_ctl = extract_outq_ranks(&out_ctl, &s_ctl.spill, &fc);
            let q_cnd = extract_outq_ranks(&out_cnd, &s_cnd.spill, &fn_);
            assert_eq!(
                q_cnd, q_ctl,
                "{label} blk {}: OutQ16 rank streams mismatch",
                b.id
            );
        } else {
            checked_fallback += 1;
        }

        // Verify lazy counts match control counts identically on EVERY block (Open & fallback)
        let cnt_cnd = *r_cnd.ensure_counts();
        assert_eq!(
            cnt_cnd, r_ctl.counts,
            "{label} blk {}: counts mismatch",
            b.id
        );
    }
    println!(
        "PASS verify {label}: total_blocks={} runs_route={} open_exact={} fallback_exact={} (100% identical records, slots, primary mark, edges, OutQ16, route, counts)",
        blocks.len(),
        checked_runs,
        checked_open,
        checked_fallback,
    );
}

fn verify_synthetic_edge_cases() {
    let mut r_ctl = ProtoRuns::default();
    let mut r_cnd = ProtoRuns::default();
    let mut s_ctl = OpenSlotScratch::default();
    let mut s_cnd = OpenSlotScratch::default();
    let mut out_ctl = Vec::new();
    let mut out_cnd = Vec::new();

    // Case 1: Non-injective seq_to_unseq (two MTF entries map to b'a') -> adjacent thin runs of b'a'
    let mut s2u = [0u8; 256];
    s2u[0] = b'a';
    s2u[1] = b'a';
    s2u[2] = b'b';
    s2u[3] = b'c';
    // Build a block of >= 128 rows where r/n < 0.10 (OpenOutright) with adjacent thin 'a' runs
    // Symbols: repeat [2 (mtf[1]='a'), 0, 0 (run=4), 3 (mtf[2]='b'), 1, 1, 1, 1 (run=31), ...]
    let mut syms: Vec<u16> = Vec::new();
    for _ in 0..8 {
        syms.extend_from_slice(&[2, 0, 2, 0, 3, 1, 1, 1, 1, 4, 1, 1, 1, 1]);
    }
    syms.push(5); // EOB
    let b_noninj = Symbols {
        orig_ptr: 7,
        crc: 0,
        max_len: 900_000,
        seq_to_unseq: s2u,
        eob: 5,
        syms: syms.clone(),
    };
    let n_ctl = unsafe { front_avx2_control(&b_noninj, &b_noninj.syms, &mut r_ctl) }.unwrap();
    let n_cnd = unsafe { front_avx2_candidate(&b_noninj, &b_noninj.syms, &mut r_cnd) }.unwrap();
    assert_eq!(n_ctl, n_cnd);
    assert_eq!(r_ctl.runs, r_cnd.runs);
    assert!(
        !r_cnd.injective,
        "non-injective s2u must set injective=false"
    );
    let f_ctl = s_ctl
        .prepare_slots::<false>(&r_ctl, n_ctl, 7, &mut out_ctl)
        .unwrap();
    let f_cnd = s_cnd
        .prepare_slots::<true>(&r_cnd, n_cnd, 7, &mut out_cnd)
        .unwrap();
    assert!(!f_ctl.used_fast_slot8 && !f_cnd.used_fast_slot8);
    assert_eq!(f_ctl, f_cnd);
    assert_eq!(&s_ctl.edges[..3 * f_ctl.ns], &s_cnd.edges[..3 * f_cnd.ns]);
    assert_eq!(
        extract_outq_ranks(&out_ctl, &s_ctl.spill, &f_ctl),
        extract_outq_ranks(&out_cnd, &s_cnd.spill, &f_cnd)
    );
    assert_eq!(*r_cnd.ensure_counts(), r_ctl.counts);

    // Case 2: max_len overflow -> both return None
    let b_over = Symbols {
        orig_ptr: 7,
        crc: 0,
        max_len: n_ctl - 1,
        seq_to_unseq: s2u,
        eob: 5,
        syms: syms.clone(),
    };
    assert!(unsafe { front_avx2_control(&b_over, &b_over.syms, &mut r_ctl) }.is_none());
    assert!(unsafe { front_avx2_candidate(&b_over, &b_over.syms, &mut r_cnd) }.is_none());

    // Case 3: Missing EOB -> both return None
    let mut syms_noeob = syms;
    syms_noeob.pop();
    let b_noeob = Symbols {
        orig_ptr: 7,
        crc: 0,
        max_len: 900_000,
        seq_to_unseq: s2u,
        eob: 5,
        syms: syms_noeob,
    };
    assert!(unsafe { front_avx2_control(&b_noeob, &b_noeob.syms, &mut r_ctl) }.is_none());
    assert!(unsafe { front_avx2_candidate(&b_noeob, &b_noeob.syms, &mut r_cnd) }.is_none());

    // Case 4: Duplicate entries ONLY past max_sym (unused tail of s2u is all zeros, real bzip2!)
    let mut s2u_real = [0u8; 256];
    s2u_real[0] = b'x';
    s2u_real[1] = b'y';
    s2u_real[2] = b'z';
    let mut syms2: Vec<u16> = Vec::new();
    for _ in 0..8 {
        syms2.extend_from_slice(&[2, 0, 3, 1, 1, 1, 1]);
    }
    syms2.push(4); // EOB = 4, max_sym = 3, used = 3
    let b_real_tail = Symbols {
        orig_ptr: 5,
        crc: 0,
        max_len: 900_000,
        seq_to_unseq: s2u_real,
        eob: 4,
        syms: syms2,
    };
    let n1 = unsafe { front_avx2_control(&b_real_tail, &b_real_tail.syms, &mut r_ctl) }.unwrap();
    let n2 = unsafe { front_avx2_candidate(&b_real_tail, &b_real_tail.syms, &mut r_cnd) }.unwrap();
    assert_eq!(n1, n2);
    assert!(
        r_cnd.injective,
        "distinct s2u[..used] with zeroed unused tail must set injective=true"
    );
    let f1 = s_ctl
        .prepare_slots::<false>(&r_ctl, n1, 5, &mut out_ctl)
        .unwrap();
    let f2 = s_cnd
        .prepare_slots::<true>(&r_cnd, n2, 5, &mut out_cnd)
        .unwrap();
    assert!(f1.used_fast_slot8 && f2.used_fast_slot8);
    assert_eq!(f1, f2);
    assert_eq!(*r_cnd.ensure_counts(), r_ctl.counts);

    println!("PASS verify synthetic edge cases: 4/4 (non-injective s2u, max_len overflow, missing EOB, zeroed unused s2u tail)");
}

#[inline(never)]
fn run_proto_control_pass(
    blocks: &[&RawBlock],
    r: &mut ProtoRuns,
    s: &mut OpenSlotScratch,
    out: &mut Vec<u8>,
) -> (u128, u128, u64) {
    let mut front_ns = 0u128;
    let mut slot_ns = 0u128;
    let mut acc = 0u64;
    for b in blocks {
        let t0 = Instant::now();
        let n = unsafe { front_avx2_control(&b.symbols, &b.symbols.syms, r) }.unwrap();
        let t1 = Instant::now();
        let res = s.prepare_slots::<false>(r, n, b.p, out);
        let t2 = Instant::now();
        front_ns += (t1 - t0).as_nanos();
        slot_ns += (t2 - t1).as_nanos();
        match res {
            Some(f) => acc ^= f.m as u64 ^ (f.starts[b'e' as usize] as u64),
            None => acc ^= r.counts[b'e' as usize] as u64,
        }
    }
    (front_ns, slot_ns, acc)
}

#[inline(never)]
fn run_proto_candidate_pass(
    blocks: &[&RawBlock],
    r: &mut ProtoRuns,
    s: &mut OpenSlotScratch,
    out: &mut Vec<u8>,
) -> (u128, u128, u64) {
    let mut front_ns = 0u128;
    let mut slot_ns = 0u128;
    let mut acc = 0u64;
    for b in blocks {
        let t0 = Instant::now();
        let n = unsafe { front_avx2_candidate(&b.symbols, &b.symbols.syms, r) }.unwrap();
        let t1 = Instant::now();
        let res = s.prepare_slots::<true>(r, n, b.p, out);
        // Charge lazy counts reconstruction on every fallback block!
        let fb_acc = if res.is_none() {
            r.ensure_counts()[b'e' as usize] as u64
        } else {
            0
        };
        let t2 = Instant::now();
        front_ns += (t1 - t0).as_nanos();
        slot_ns += (t2 - t1).as_nanos();
        match res {
            Some(f) => acc ^= f.m as u64 ^ (f.starts[b'e' as usize] as u64),
            None => acc ^= fb_acc,
        }
    }
    (front_ns, slot_ns, acc)
}

fn summarize_paired(
    label: &str,
    ctl_tot: &[f64],
    cnd_tot: &[f64],
    ctl_f: &[f64],
    cnd_f: &[f64],
    ctl_s: &[f64],
    cnd_s: &[f64],
) {
    let n = ctl_tot.len();
    let mut ratios: Vec<f64> = ctl_tot.iter().zip(cnd_tot).map(|(a, b)| b / a).collect();
    let logs: Vec<f64> = ratios.iter().map(|r| r.ln()).collect();
    let mean_log = logs.iter().sum::<f64>() / n as f64;
    let var = if n > 1 {
        logs.iter().map(|x| (x - mean_log).powi(2)).sum::<f64>() / (n - 1) as f64
    } else {
        0.0
    };
    let se = (var / n as f64).sqrt();
    // 95% t-critical (approx for n>=12; exact table for common n)
    let tcrit = match n {
        15 => 2.1448,
        13 => 2.1788,
        11 => 2.2281,
        9 => 2.3060,
        7 => 2.4469,
        _ => 1.96,
    };
    let gm = mean_log.exp();
    let lo = (mean_log - tcrit * se).exp();
    let hi = (mean_log + tcrit * se).exp();

    let med = |xs: &[f64]| {
        let mut v = xs.to_vec();
        v.sort_by(|a, b| a.total_cmp(b));
        v[v.len() / 2]
    };
    ratios.sort_by(|a, b| a.total_cmp(b));
    let wins = ctl_tot.iter().zip(cnd_tot).filter(|(a, b)| b < a).count();
    println!(
        "BENCH {label} (n={n}): tot ctl={:.2} ms cnd={:.2} ms | ratio med={:.4}x gm={:.4}x 95%CI=[{:.4}, {:.4}] wins={wins}/{n} | front {:.2}->{:.2} ms ({:.4}x) | slots {:.2}->{:.2} ms ({:.4}x)",
        med(ctl_tot),
        med(cnd_tot),
        ratios[ratios.len() / 2],
        gm,
        lo,
        hi,
        med(ctl_f),
        med(cnd_f),
        med(cnd_f) / med(ctl_f),
        med(ctl_s),
        med(cnd_s),
        med(cnd_s) / med(ctl_s),
    );
}

fn bench_slice(label: &str, blocks: &[&RawBlock], rounds: usize) {
    if blocks.is_empty() {
        println!("BENCH {label}: 0 blocks (skipped)");
        return;
    }
    let mut r_ctl = ProtoRuns::default();
    let mut r_cnd = ProtoRuns::default();
    let mut s_ctl = OpenSlotScratch::default();
    let mut s_cnd = OpenSlotScratch::default();
    let mut out_ctl = Vec::with_capacity(960_000);
    let mut out_cnd = Vec::with_capacity(960_000);

    // Warmup both arms identically so high-water allocations match steady state
    let (_, _, a0) = run_proto_control_pass(blocks, &mut r_ctl, &mut s_ctl, &mut out_ctl);
    let (_, _, b0) = run_proto_candidate_pass(blocks, &mut r_cnd, &mut s_cnd, &mut out_cnd);
    assert_eq!(a0, b0, "{label}: warmup checksum mismatch");

    let mut ctl_tot = Vec::with_capacity(rounds);
    let mut cnd_tot = Vec::with_capacity(rounds);
    let mut ctl_f = Vec::with_capacity(rounds);
    let mut cnd_f = Vec::with_capacity(rounds);
    let mut ctl_s = Vec::with_capacity(rounds);
    let mut cnd_s = Vec::with_capacity(rounds);

    for round in 0..rounds {
        let ((cf, cs, ca), (nf, ns, na)) = if round % 2 == 0 {
            let c = run_proto_control_pass(blocks, &mut r_ctl, &mut s_ctl, &mut out_ctl);
            let n = run_proto_candidate_pass(blocks, &mut r_cnd, &mut s_cnd, &mut out_cnd);
            (c, n)
        } else {
            let n = run_proto_candidate_pass(blocks, &mut r_cnd, &mut s_cnd, &mut out_cnd);
            let c = run_proto_control_pass(blocks, &mut r_ctl, &mut s_ctl, &mut out_ctl);
            (c, n)
        };
        assert_eq!(ca, na, "{label}: round {round} checksum mismatch");
        black_box(ca);
        ctl_f.push(cf as f64 / 1e6);
        ctl_s.push(cs as f64 / 1e6);
        ctl_tot.push((cf + cs) as f64 / 1e6);
        cnd_f.push(nf as f64 / 1e6);
        cnd_s.push(ns as f64 / 1e6);
        cnd_tot.push((nf + ns) as f64 / 1e6);
    }
    summarize_paired(label, &ctl_tot, &cnd_tot, &ctl_f, &cnd_f, &ctl_s, &cnd_s);
}

#[inline(never)]
fn measure_proto_control_cg(
    blocks: &[&RawBlock],
    r: &mut ProtoRuns,
    s: &mut OpenSlotScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let mut acc = 0u64;
    for b in blocks {
        let n = unsafe { front_avx2_control(&b.symbols, &b.symbols.syms, r) }.unwrap();
        match s.prepare_slots::<false>(r, n, b.p, out) {
            Some(f) => acc ^= f.m as u64 ^ (f.starts[b'e' as usize] as u64),
            None => acc ^= r.counts[b'e' as usize] as u64,
        }
    }
    acc
}

#[inline(never)]
fn measure_proto_candidate_cg(
    blocks: &[&RawBlock],
    r: &mut ProtoRuns,
    s: &mut OpenSlotScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let mut acc = 0u64;
    for b in blocks {
        let n = unsafe { front_avx2_candidate(&b.symbols, &b.symbols.syms, r) }.unwrap();
        match s.prepare_slots::<true>(r, n, b.p, out) {
            Some(f) => acc ^= f.m as u64 ^ (f.starts[b'e' as usize] as u64),
            None => acc ^= r.ensure_counts()[b'e' as usize] as u64,
        }
    }
    acc
}

fn cmd_proto_verify(windows_dir: &Path, extra_bz2: &[String]) {
    let wiki = load_wikidata_blocks(windows_dir);
    verify_block_slice("wikidata-431", &wiki);
    for p in extra_bz2 {
        let path = Path::new(p);
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {p}: {e}"));
        let blks = load_blocks_from_bz2_stream(&name, &data);
        verify_block_slice(&name, &blks);
    }
    verify_synthetic_edge_cases();
}

fn cmd_proto_bench(windows_dir: &Path, rounds: usize, extra_bz2: &[String]) {
    let wiki = load_wikidata_blocks(windows_dir);
    let open_only: Vec<&RawBlock> = wiki.iter().filter(|b| b.route.is_open()).collect();
    let all_runs: Vec<&RawBlock> = wiki.iter().filter(|b| b.takes_runs_flag).collect();
    bench_slice("wikidata-233-open", &open_only, rounds);
    bench_slice("wikidata-383-all-runs", &all_runs, rounds);
    for p in extra_bz2 {
        let path = Path::new(p);
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {p}: {e}"));
        let blks = load_blocks_from_bz2_stream(&name, &data);
        let run_blks: Vec<&RawBlock> = blks.iter().filter(|b| b.takes_runs_flag).collect();
        bench_slice(&format!("guard-{name}"), &run_blks, rounds);
    }
}

fn cmd_proto_cg(windows_dir: &Path, arm: &str, stride: usize) {
    let wiki = load_wikidata_blocks(windows_dir);
    let open_only: Vec<&RawBlock> = wiki.iter().filter(|b| b.route.is_open()).collect();
    let sample: Vec<&RawBlock> = open_only.iter().step_by(stride).copied().collect();

    let mut r = ProtoRuns::default();
    let mut s = OpenSlotScratch::default();
    let mut out = Vec::with_capacity(960_000);
    // Warmup on block 0 outside measure_proto_*_cg
    let b0 = sample[0];
    let n0 = unsafe { front_avx2_control(&b0.symbols, &b0.symbols.syms, &mut r) }.unwrap();
    let _ = s.prepare_slots::<false>(&r, n0, b0.p, &mut out);

    let acc = match arm {
        "control" => measure_proto_control_cg(&sample, &mut r, &mut s, &mut out),
        "candidate" => measure_proto_candidate_cg(&sample, &mut r, &mut s, &mut out),
        _ => panic!("unknown arm {arm}"),
    };
    black_box(acc);
    eprintln!(
        "proto-cg arm={arm} stride={stride} blocks={} acc={acc:#x}",
        sample.len()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "Usage: {} <census|cg-shipped|wall-shipped|proto-verify|proto-bench|proto-cg> <windows_dir> [args...]",
            args[0]
        );
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let windows_dir = PathBuf::from(&args[2]);
    match cmd {
        "census" => cmd_census(&windows_dir),
        "cg-shipped" => {
            let stride: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4);
            let mode = args.get(4).map(|s| s.as_str()).unwrap_or("recycled");
            cmd_cg_shipped(&windows_dir, stride, mode);
        }
        "wall-shipped" => {
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(7);
            cmd_wall_shipped(&windows_dir, rounds);
        }
        "proto-verify" => {
            cmd_proto_verify(&windows_dir, &args[3..]);
        }
        "proto-bench" => {
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(15);
            cmd_proto_bench(&windows_dir, rounds, &args[4..]);
        }
        "proto-cg" => {
            let arm = args.get(3).map(|s| s.as_str()).unwrap_or("control");
            let stride: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(4);
            cmd_proto_cg(&windows_dir, arm, stride);
        }
        _ => {
            eprintln!("unknown subcommand: {cmd}");
            std::process::exit(2);
        }
    }
}
