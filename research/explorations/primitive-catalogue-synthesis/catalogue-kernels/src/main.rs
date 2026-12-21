//! Standalone generic benchmark driver for the external primitive catalogue.
//!
//! CLI: `catalogue-kernels <corpus.bz2> <rounds> <arms_csv>`
//! Compatible with `bench/coop_kernel_bench.py` (`kind: "generic"`):
//!   - Verifies 100% exactness on all Open blocks BEFORE timing (`exact: <N> blocks`).
//!   - Times interleaved rotated paired rounds with baseline = first arm in `arms_csv`.
//!   - Supports native `KERNEL_BENCH_COUNTER_ARM`, `KERNEL_BENCH_COUNTER_REPS`,
//!     `KERNEL_BENCH_PERF_CTL`, and `KERNEL_BENCH_PERF_ACK`.

mod bz2_reader;

use std::hint::black_box;
use std::io::{BufRead, Write};
use std::time::Instant;

use bz2_reader::RawBlock;
use catalogue_kernels as ck;
use catalogue_kernels::reference as ref_impl;

struct KbPerfCtl {
    ctl: Option<std::fs::File>,
    ack: Option<std::io::BufReader<std::fs::File>>,
}

impl KbPerfCtl {
    fn open() -> Self {
        if let (Ok(ctl_p), Ok(ack_p)) = (
            std::env::var("KERNEL_BENCH_PERF_CTL"),
            std::env::var("KERNEL_BENCH_PERF_ACK"),
        ) {
            let ctl = std::fs::OpenOptions::new().write(true).open(&ctl_p).expect("open perf ctl");
            let ack = std::io::BufReader::new(std::fs::File::open(&ack_p).expect("open perf ack"));
            Self { ctl: Some(ctl), ack: Some(ack) }
        } else {
            Self { ctl: None, ack: None }
        }
    }
    fn send(&mut self, cmd: &[u8]) {
        if let (Some(ctl), Some(ack)) = (&mut self.ctl, &mut self.ack) {
            ctl.write_all(cmd).expect("write perf ctl");
            ctl.flush().expect("flush perf ctl");
            let mut line = String::new();
            let _ = ack.read_line(&mut line);
        }
    }
}

struct Fixtures {
    blocks: Vec<RawBlock>,
    // Precomputed per-block derived structures (built outside timing loop)
    masks_u64: Vec<Vec<u64>>,
    svb_keys: Vec<Vec<u8>>,
    svb_data: Vec<Vec<u8>>,
    compact_u8_lut: [[u8; 8]; 256],
    compact_u32_lut: [[u32; 8]; 256],
    svb_shuf_lut: [[u8; 16]; 256],
    svb_len_lut: [u8; 256],
    repeat_tbl: [[u8; 16]; 16],
    mtf_shuf_lut: [[u8; 16]; 16],
    nibble_lo: [u8; 16],
    nibble_hi: [u8; 16],
    chase_edges: Vec<u32>,
    chase_mask: u32,
    chase_starts4: [u32; 4],
    chase_starts8: [u32; 8],
    rank_words: Vec<Vec<u64>>,
    rank_dirs: Vec<ref_impl::Rank512Dir>,
    b2_tables: Vec<Box<[u32; 65_536]>>,
}

impl Fixtures {
    fn from_blocks(blocks: Vec<RawBlock>) -> Self {
        let mut masks_u64 = Vec::with_capacity(blocks.len());
        let mut svb_keys = Vec::with_capacity(blocks.len());
        let mut svb_data = Vec::with_capacity(blocks.len());
        let mut rank_words = Vec::with_capacity(blocks.len());
        let mut rank_dirs = Vec::with_capacity(blocks.len());
        let mut b2_tables = Vec::with_capacity(blocks.len());

        for b in &blocks {
            // 1 bit per run marking thin (width <= 16)
            let nw = b.run_widths.len().div_ceil(64);
            let mut m = vec![0u64; nw];
            for (i, &w) in b.run_widths.iter().enumerate() {
                if w <= 16 {
                    m[i >> 6] |= 1u64 << (i & 63);
                }
            }
            masks_u64.push(m);

            // StreamVByte-encoded real run widths
            let (mut k, mut d) = (Vec::new(), Vec::new());
            ck::streamvbyte_pack(&b.run_widths, &mut k, &mut d);
            svb_keys.push(k);
            svb_data.push(d);

            // Rank512 over 1-bit-per-byte (byte == 0) truncated to 64K bits (8 KiB) for fast dir build
            let rw_len = (b.ll.len().min(65_536)).div_ceil(64);
            let mut rw = vec![0u64; rw_len];
            for (i, &ch) in b.ll.iter().take(65_536).enumerate() {
                if ch == 0 {
                    rw[i >> 6] |= 1u64 << (i & 63);
                }
            }
            let rd = ref_impl::Rank512Dir::build(&rw);
            rank_words.push(rw);
            rank_dirs.push(rd);

            let mut b1 = [0u32; 256];
            ref_impl::exclusive_prefix_sum_u32(&b.counts, &mut b1);
            let mut b2 = Box::new([0u32; 65_536]);
            ref_impl::bigram_histogram(&b.ll, &b1, &mut b2);
            b2_tables.push(b2);
        }

        // L2-resident deterministic chase graph (16384 nodes, 64 KiB) derived from block 0
        let chase_n = 16_384usize;
        let chase_mask = (chase_n - 1) as u32;
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut chase_edges = vec![0u32; chase_n];
        for e in chase_edges.iter_mut() {
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            *e = (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) as u32;
        }
        let chase_starts4 = [0, 4096, 8192, 12288];
        let chase_starts8 = [0, 2048, 4096, 6144, 8192, 10240, 12288, 14336];

        let (svb_shuf_lut, svb_len_lut) = ck::build_svb_decode_lut();
        Self {
            blocks,
            masks_u64,
            svb_keys,
            svb_data,
            compact_u8_lut: ck::build_compact_u8_lut(),
            compact_u32_lut: ck::build_compact_u32_lut(),
            svb_shuf_lut,
            svb_len_lut,
            repeat_tbl: ck::build_repeat_table(),
            mtf_shuf_lut: ck::build_mtf_shuf_lut(),
            nibble_lo: std::array::from_fn(|i| (i * 3 + 1) as u8 & 0x0f),
            nibble_hi: std::array::from_fn(|i| (i ^ 0x5) as u8 & 0x0f),
            chase_edges,
            chase_mask,
            chase_starts4,
            chase_starts8,
            rank_words,
            rank_dirs,
            b2_tables,
        }
    }
}

struct Scratch {
    u8_buf: Vec<u8>,
    u32_buf: Vec<u32>,
    u64_buf: Vec<u64>,
    dst_bytes: Vec<u8>,
    tt: Vec<u32>,
    b2t: Box<[u32; 65_536]>,
    counts: [u32; 256],
    out16: [u32; 16],
    pdep_src: Vec<u64>,
    pext_src: Vec<u64>,
}

impl Scratch {
    fn new() -> Self {
        Self {
            u8_buf: Vec::with_capacity(910_000),
            u32_buf: Vec::with_capacity(300_000),
            u64_buf: Vec::with_capacity(16_384),
            dst_bytes: vec![0u8; 910_000],
            tt: vec![0u32; 910_000],
            b2t: Box::new([0u32; 65_536]),
            counts: [0u32; 256],
            out16: [0u32; 16],
            pdep_src: vec![0x5555_5555_5555_5555u64; 16_384],
            pext_src: vec![0xaaaa_aaaa_aaaa_aaaa_u64; 16_384],
        }
    }
}

fn total_units_for_arm(arm: &str, fx: &Fixtures) -> usize {
    match arm {
        "crc_ref" | "crc_pclmul" | "rle1_ref" | "rle1_avx2" | "zr_ref" | "zr_avx2"
        | "count0_ref" | "count0_avx2" | "nib_ref" | "nib_avx2" | "hist_tiled"
        | "run_lanes_ref" | "run_lanes_sse2" | "wildcopy_ref" | "wildcopy_avx2"
        | "repeat_ref" | "repeat_ssse3" => fx.blocks.iter().map(|b| b.ll.len()).sum(),
        "mtf_ref" | "mtf_ssse3" => fx.blocks.iter().map(|b| b.mtf_indices.len()).sum(),
        "psum_ref" | "psum_avx2" | "cmp8_ref" | "cmp8_ssse3" | "cmp32_ref" | "cmp32_avx2"
        | "svb_ref" | "svb_ssse3" | "segscan_ref" | "p1_gap_ref" | "p1_tord_ref"
        | "p1_thist_ref" => fx.blocks.iter().map(|b| b.run_widths.len()).sum(),
        "pxor_ref" | "pxor_clmul" | "b2i_ref" | "b2i_bmi1" | "sel64_ref" | "sel64_bmi2"
        | "pdep_ref" | "pdep_bmi2" | "pext_ref" | "pext_bmi2" => {
            fx.masks_u64.iter().map(|m| m.len()).sum()
        }
        "pbig_ref" | "pbig_sse2" | "trans256" => fx.blocks.len() * 65_536,
        "chase_k4" => fx.blocks.len() * 4 * 4096,
        "chase_k8_gather" => fx.blocks.len() * 8 * 2048,
        "rank512" | "wavelet_step" => fx.blocks.len() * 4096,
        _ => fx.blocks.len(),
    }
}

fn run_arm(arm: &str, fx: &Fixtures, sc: &mut Scratch) -> u64 {
    let mut acc = 0u64;
    for (bi, b) in fx.blocks.iter().enumerate() {
        let m = &fx.masks_u64[bi];
        match arm {
            // --- Settle / Bytes ---
            "crc_ref" => acc ^= ref_impl::crc32_bzip2(&b.ll, !0) as u64,
            "crc_pclmul" => acc ^= ck::crc32_bzip2(&b.ll, !0) as u64,
            "rle1_ref" => {
                sc.u32_buf.clear();
                acc ^= ref_impl::rle1_quartet_scan(&b.ll, &mut sc.u32_buf) as u64;
            }
            "rle1_avx2" => {
                sc.u32_buf.clear();
                acc ^= ck::rle1_quartet_scan(&b.ll, &mut sc.u32_buf) as u64;
            }
            "zr_ref" => {
                sc.u32_buf.clear();
                acc ^= ref_impl::zero_run_scan(&b.ll, &mut sc.u32_buf) as u64;
            }
            "zr_avx2" => {
                sc.u32_buf.clear();
                acc ^= ck::zero_run_scan(&b.ll, &mut sc.u32_buf) as u64;
            }
            "count0_ref" => acc ^= ref_impl::count_eq_u8(&b.ll, 0) as u64,
            "count0_avx2" => acc ^= ck::count_eq_u8(&b.ll, 0) as u64,
            "nib_ref" => {
                ref_impl::nibble_classify(&b.ll, &fx.nibble_lo, &fx.nibble_hi, &mut sc.dst_bytes[..b.ll.len()]);
                acc ^= sc.dst_bytes[0] as u64;
            }
            "nib_avx2" => {
                ck::nibble_classify(&b.ll, &fx.nibble_lo, &fx.nibble_hi, &mut sc.dst_bytes[..b.ll.len()]);
                acc ^= sc.dst_bytes[0] as u64;
            }
            "hist_tiled" => {
                ref_impl::tiled_histogram_u8(&b.ll, &mut sc.counts);
                acc ^= sc.counts[0] as u64;
            }
            // --- MTF (row 140 near-move unmeasured on i9) ---
            "mtf_ref" => {
                let mut st: [u8; 256] = std::array::from_fn(|i| i as u8);
                let mut s = 0u64;
                for &idx in &b.mtf_indices {
                    s = s.wrapping_add(ref_impl::mtf_shift_byte(&mut st, idx) as u64);
                }
                acc ^= s;
            }
            "mtf_ssse3" => {
                let mut st: [u8; 256] = std::array::from_fn(|i| i as u8);
                let mut s = 0u64;
                for &idx in &b.mtf_indices {
                    s = s.wrapping_add(ck::mtf_front_shift(&mut st, idx, &fx.mtf_shuf_lut) as u64);
                }
                acc ^= s;
            }
            // --- Runs / Pass 1 / Scans / Compaction ---
            "psum_ref" => {
                sc.u32_buf.resize(b.run_widths.len(), 0);
                acc ^= ref_impl::exclusive_prefix_sum_u32(&b.run_widths, &mut sc.u32_buf) as u64;
            }
            "psum_avx2" => {
                sc.u32_buf.resize(b.run_widths.len(), 0);
                acc ^= ck::exclusive_prefix_sum_u32(&b.run_widths, &mut sc.u32_buf) as u64;
            }
            "cmp8_ref" => {
                sc.u8_buf.clear();
                acc ^= ref_impl::compact_u8(&b.run_syms, m, &mut sc.u8_buf) as u64;
            }
            "cmp8_ssse3" => {
                sc.u8_buf.clear();
                acc ^= ck::compact_u8(&b.run_syms, m, &fx.compact_u8_lut, &mut sc.u8_buf) as u64;
            }
            "cmp32_ref" => {
                sc.u32_buf.clear();
                acc ^= ref_impl::compact_u32(&b.run_widths, m, &mut sc.u32_buf) as u64;
            }
            "cmp32_avx2" => {
                sc.u32_buf.clear();
                acc ^= ck::compact_u32(&b.run_widths, m, &fx.compact_u32_lut, &mut sc.u32_buf) as u64;
            }
            "svb_ref" => {
                sc.u32_buf.resize(b.run_widths.len(), 0);
                ref_impl::streamvbyte_unpack(&fx.svb_keys[bi], &fx.svb_data[bi], b.run_widths.len(), &mut sc.u32_buf);
                acc ^= sc.u32_buf[0] as u64;
            }
            "svb_ssse3" => {
                sc.u32_buf.resize(b.run_widths.len(), 0);
                ck::streamvbyte_unpack(
                    &fx.svb_keys[bi],
                    &fx.svb_data[bi],
                    b.run_widths.len(),
                    &fx.svb_shuf_lut,
                    &fx.svb_len_lut,
                    &mut sc.u32_buf,
                );
                acc ^= sc.u32_buf[0] as u64;
            }
            "segscan_ref" => {
                sc.u32_buf.resize(b.run_widths.len(), 0);
                sc.u8_buf.resize(b.run_widths.len(), 0);
                ref_impl::pass1_classify_thick(&b.run_widths, 16, &mut sc.u8_buf);
                ref_impl::segmented_scan_add(&b.run_widths, &sc.u8_buf, &mut sc.u32_buf);
                acc ^= sc.u32_buf.last().copied().unwrap_or(0) as u64;
            }
            "p1_gap_ref" => {
                sc.u32_buf.clear();
                ref_impl::pass1_gap_profile(&b.run_widths, 16, &mut sc.u32_buf);
                acc ^= sc.u32_buf.len() as u64;
            }
            "p1_thist_ref" => {
                ref_impl::pass1_thin_hist(&b.run_syms, &b.run_widths, 16, &mut sc.counts);
                acc ^= sc.counts[0] as u64;
            }
            // --- Bitmasks / BMI2 ---
            "pxor_ref" => {
                sc.u64_buf.resize(m.len(), 0);
                ref_impl::prefix_xor_batch(m, &mut sc.u64_buf);
                acc ^= sc.u64_buf[0];
            }
            "pxor_clmul" => {
                sc.u64_buf.resize(m.len(), 0);
                ck::prefix_xor_batch(m, &mut sc.u64_buf);
                acc ^= sc.u64_buf[0];
            }
            "b2i_ref" => {
                sc.u32_buf.clear();
                acc ^= ref_impl::bitmask_to_indices(m, &mut sc.u32_buf) as u64;
            }
            "b2i_bmi1" => {
                sc.u32_buf.clear();
                acc ^= ck::bitmask_to_indices(m, &mut sc.u32_buf) as u64;
            }
            "sel64_ref" => {
                let mut s = 0u64;
                for &w in m {
                    s = s.wrapping_add(ref_impl::select64(w, 3) as u64);
                }
                acc ^= s;
            }
            "sel64_bmi2" => {
                let mut s = 0u64;
                for &w in m {
                    s = s.wrapping_add(ck::select64(w, 3) as u64);
                }
                acc ^= s;
            }
            "pdep_ref" => {
                let mut s = 0u64;
                for &w in m {
                    s ^= ref_impl::pdep64(0x5555_5555_5555_5555, w);
                }
                acc ^= s;
            }
            "pdep_bmi2" => {
                sc.u64_buf.resize(m.len(), 0);
                ck::pdep64_batch(&sc.pdep_src[..m.len()], m, &mut sc.u64_buf);
                let mut s = 0u64;
                for &v in &sc.u64_buf { s ^= v; }
                acc ^= s;
            }
            "pext_ref" => {
                let mut s = 0u64;
                for &w in m {
                    s ^= ref_impl::pext64(0xaaaa_aaaa_aaaa_aaaa, w);
                }
                acc ^= s;
            }
            "pext_bmi2" => {
                sc.u64_buf.resize(m.len(), 0);
                ck::pext64_batch(&sc.pext_src[..m.len()], m, &mut sc.u64_buf);
                let mut s = 0u64;
                for &v in &sc.u64_buf { s ^= v; }
                acc ^= s;
            }
            // --- libsais building blocks ---
            "pbig_ref" => {
                let mut sum = 0u32;
                let mut nz = 0u64;
                for chunk in fx.b2_tables[bi].chunks_exact(16) {
                    let arr: &[u32; 16] = chunk.try_into().unwrap();
                    nz ^= ref_impl::prefix_bigrams_16(arr, &mut sum, &mut sc.out16) as u64;
                }
                acc ^= nz ^ sum as u64;
            }
            "pbig_sse2" => {
                let mut sum = 0u32;
                let mut nz = 0u64;
                for chunk in fx.b2_tables[bi].chunks_exact(16) {
                    let arr: &[u32; 16] = chunk.try_into().unwrap();
                    nz ^= ck::prefix_bigrams_16(arr, &mut sum, &mut sc.out16) as u64;
                }
                acc ^= nz ^ sum as u64;
            }
            "trans256" => {
                ref_impl::transpose_256_u32(&fx.b2_tables[bi], &mut sc.b2t);
                acc ^= sc.b2t[1] as u64;
            }
            "run_lanes_ref" => {
                ref_impl::run_lanes_scatter(&b.ll, &b.counts, &mut sc.tt[..b.ll.len()]);
                acc ^= sc.tt[0] as u64;
            }
            "run_lanes_sse2" => {
                ck::run_lanes_scatter(&b.ll, &b.counts, &mut sc.tt[..b.ll.len()]);
                acc ^= sc.tt[0] as u64;
            }
            // --- Spelling / Copy ---
            "wildcopy_ref" => {
                let len = b.ll.len().min(sc.dst_bytes.len() - 64) - 64;
                ref_impl::wildcopy_bytes(&b.ll, &mut sc.dst_bytes, len);
                acc ^= sc.dst_bytes[len - 1] as u64;
            }
            "wildcopy_avx2" => {
                let len = b.ll.len().min(sc.dst_bytes.len() - 64) - 64;
                ck::wildcopy_bytes(&b.ll, &mut sc.dst_bytes, len);
                acc ^= sc.dst_bytes[len - 1] as u64;
            }
            "repeat_ref" => {
                let pat = &b.ll[..7];
                let len = b.ll.len().min(sc.dst_bytes.len());
                ref_impl::periodic_repeat_fill(pat, len, &mut sc.dst_bytes);
                acc ^= sc.dst_bytes[len - 1] as u64;
            }
            "repeat_ssse3" => {
                let pat = &b.ll[..7];
                let len = b.ll.len().min(sc.dst_bytes.len());
                ck::periodic_repeat_fill(pat, len, &fx.repeat_tbl, &mut sc.dst_bytes);
                acc ^= sc.dst_bytes[len - 1] as u64;
            }
            // --- Chase / Succinct ---
            "chase_k4" => {
                acc ^= ref_impl::chase_k4(&fx.chase_edges, fx.chase_starts4, 4096, fx.chase_mask) as u64;
            }
            "chase_k8_gather" => {
                acc ^= ck::chase_k8(&fx.chase_edges, fx.chase_starts8, 2048, fx.chase_mask) as u64;
            }
            "rank512" => {
                let rw = &fx.rank_words[bi];
                let rd = &fx.rank_dirs[bi];
                let limit = rw.len() * 64;
                let mut s = 0u64;
                for k in 0..4096usize {
                    s = s.wrapping_add(rd.rank1(rw, (k * 13) % limit));
                }
                acc ^= s;
            }
            "wavelet_step" => {
                let rw = &fx.rank_words[bi];
                let rd = &fx.rank_dirs[bi];
                let limit = rw.len() * 64;
                let mut s = 0u64;
                for k in 0..4096usize {
                    let (bit, pos) = ref_impl::wavelet_step(rw, rd, 32_768, (k * 13) % limit);
                    s = s.wrapping_add(bit as u64 + pos as u64);
                }
                acc ^= s;
            }
            other => panic!("unknown catalogue-kernels arm {other}"),
        }
    }
    black_box(acc)
}

fn verify_exactness(fx: &Fixtures, sc: &mut Scratch) {
    let pairs: &[(&str, &str)] = &[
        ("crc_ref", "crc_pclmul"),
        ("rle1_ref", "rle1_avx2"),
        ("zr_ref", "zr_avx2"),
        ("count0_ref", "count0_avx2"),
        ("nib_ref", "nib_avx2"),
        ("mtf_ref", "mtf_ssse3"),
        ("psum_ref", "psum_avx2"),
        ("cmp8_ref", "cmp8_ssse3"),
        ("cmp32_ref", "cmp32_avx2"),
        ("svb_ref", "svb_ssse3"),
        ("pxor_ref", "pxor_clmul"),
        ("b2i_ref", "b2i_bmi1"),
        ("sel64_ref", "sel64_bmi2"),
        ("pdep_ref", "pdep_bmi2"),
        ("pext_ref", "pext_bmi2"),
        ("pbig_ref", "pbig_sse2"),
        ("run_lanes_ref", "run_lanes_sse2"),
        ("wildcopy_ref", "wildcopy_avx2"),
        ("repeat_ref", "repeat_ssse3"),
    ];
    for &(r, s) in pairs {
        let a = run_arm(r, fx, sc);
        let b = run_arm(s, fx, sc);
        assert_eq!(a, b, "exactness mismatch between {r} and {s} across {} blocks", fx.blocks.len());
    }
    eprintln!("exact: {} blocks", fx.blocks.len());
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { 0.5 * (v[n / 2 - 1] + v[n / 2]) }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let corpus_path = args.get(1).expect("usage: catalogue-kernels CORPUS.bz2 ROUNDS ARMS_CSV");
    let rounds: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(9);
    let arms: Vec<&str> = args
        .get(3)
        .map(|s| s.split(',').filter(|a| !a.is_empty()).collect())
        .unwrap_or_else(|| vec!["crc_ref", "crc_pclmul"]);

    let raw = std::fs::read(corpus_path).expect("read corpus");
    let blocks = bz2_reader::read_open_blocks(&raw);
    let fx = Fixtures::from_blocks(blocks);
    let mut sc = Scratch::new();

    // Native PMU counter hook mode (no timing output)
    if let Ok(only_arm) = std::env::var("KERNEL_BENCH_COUNTER_ARM") {
        let inner_reps: usize = std::env::var("KERNEL_BENCH_COUNTER_REPS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3);
        let mut pctl = KbPerfCtl::open();
        black_box(run_arm(&only_arm, &fx, &mut sc)); // uncounted warmup
        pctl.send(b"enable\n");
        let mut tot = 0u64;
        for _ in 0..inner_reps {
            tot ^= run_arm(&only_arm, &fx, &mut sc);
        }
        pctl.send(b"disable\n");
        black_box(tot);
        return;
    }

    verify_exactness(&fx, &mut sc);

    // 1 untimed warmup per arm
    for &arm in &arms {
        black_box(run_arm(arm, &fx, &mut sc));
    }

    // Interleaved rotated paired rounds
    let mut samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..arms.len()).collect();
        order.rotate_left(r % arms.len());
        if (r / arms.len()) % 2 == 1 {
            order.reverse();
        }
        for ai in order {
            let t0 = Instant::now();
            black_box(run_arm(arms[ai], &fx, &mut sc));
            samples[ai].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }

    let base_name = arms[0];
    let base_med = median(samples[0].clone());
    println!("arm\tmedian_ms\tmin_ms\tmax_ms\tratio_median_vs_{base_name}\tns_per_step");
    for (i, &arm) in arms.iter().enumerate() {
        let med = median(samples[i].clone());
        let mn = samples[i].iter().copied().fold(f64::INFINITY, f64::min);
        let mx = samples[i].iter().copied().fold(0.0, f64::max);
        let units = total_units_for_arm(arm, &fx).max(1) as f64;
        let ns_unit = med * 1e6 / units;
        println!("{arm}\t{med:.3}\t{mn:.3}\t{mx:.3}\t{:.4}\t{ns_unit:.4}", med / base_med);
    }
    for i in 1..arms.len() {
        let mut ratios: Vec<f64> = samples[i].iter().zip(samples[0].iter()).map(|(a, b)| a / b).collect();
        ratios.sort_by(f64::total_cmp);
        let rmin = ratios[0];
        let rmed = median(ratios.clone());
        let rmax = ratios[ratios.len() - 1];
        println!("paired {}/{base_name}: min {rmin:.4} median {rmed:.4} max {rmax:.4}", arms[i]);
    }
}
