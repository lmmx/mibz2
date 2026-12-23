//! Brief inverse-BWT reference points on the 233 Open Wikidata blocks:
//! compares mibz2's Open and Segmented kernels against libsais v2.12.3 and
//! libbsc v3.4.1's bundled libsais v2.12.2 (research-only; never a library
//! dependency) and times libsais's individual internal components.
//!
//! Usage: bwt-ref-points CORPUS.bz2 [PASSES] [OUT.json]

use std::ffi::c_void;
use std::io::Write;
use std::time::Instant;

use mibz2::bwt::{build, walk_segments_room_parts, InverseBwt, OpenCells, SegScratch, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{crc, mtf, rle, Kernels};

struct Block {
    ll: Vec<u8>,
    counts: [u32; 256],
    orig_ptr: u32,
    crc: u32,
    is_open: bool,
}

fn load_blocks(data: &[u8], k: Kernels) -> Vec<Block> {
    let mut sc = Scanner::new(SliceSource(data));
    let mut out = Vec::new();
    let mut syms = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let (mut ll, mut counts) = (Vec::new(), [0u32; 256]);
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        // Match Open admission on Wikidata: n >= 65536 and run-count r/n < 0.21
        let mut runs = 0usize;
        if n > 0 {
            runs = 1;
            for w in ll.windows(2) {
                if w[0] != w[1] {
                    runs += 1;
                }
            }
        }
        let is_open = n >= 65_536 && runs * 100 < n * 21;
        out.push(Block {
            ll,
            counts,
            orig_ptr: b.orig_ptr,
            crc: b.crc,
            is_open,
        });
        syms = b.syms;
    }
    out
}

#[cfg(has_ref_libs)]
extern "C" {
    fn libsais_unbwt_create_ctx() -> *mut c_void;
    fn libsais_unbwt_free_ctx(ctx: *mut c_void);
    fn libsais_unbwt_cyclic_ctx(
        ctx: *const c_void,
        t: *const u8,
        u: *mut u8,
        a: *mut i32,
        n: i32,
        freq: *const i32,
        i: i32,
    ) -> i32;

    fn bsc_libsais_unbwt_create_ctx() -> *mut c_void;
    fn bsc_libsais_unbwt_free_ctx(ctx: *mut c_void);
    fn bsc_libsais_unbwt_cyclic_ctx(
        ctx: *const c_void,
        t: *const u8,
        u: *mut u8,
        a: *mut i32,
        n: i32,
        freq: *const i32,
        i: i32,
    ) -> i32;

    fn timed_libsais_unbwt_create_ctx() -> *mut c_void;
    fn timed_libsais_unbwt_free_ctx(ctx: *mut c_void);
    fn timed_libsais_unbwt_cyclic_ctx(
        ctx: *const c_void,
        t: *const u8,
        u: *mut u8,
        a: *mut i32,
        n: i32,
        freq: *const i32,
        i: i32,
    ) -> i32;
    fn timed_libsais_reset_phases();
    fn timed_libsais_get_phases(out: *mut u64);
}

#[cfg(has_ref_libs)]
struct RefCtx {
    ctx: *mut c_void,
    free_fn: unsafe extern "C" fn(*mut c_void),
    run_fn: unsafe extern "C" fn(*const c_void, *const u8, *mut u8, *mut i32, i32, *const i32, i32) -> i32,
    u: Vec<u8>,
    a: Vec<i32>,
    freq: Vec<i32>,
}

#[cfg(has_ref_libs)]
impl RefCtx {
    fn new(
        create_fn: unsafe extern "C" fn() -> *mut c_void,
        free_fn: unsafe extern "C" fn(*mut c_void),
        run_fn: unsafe extern "C" fn(*const c_void, *const u8, *mut u8, *mut i32, i32, *const i32, i32) -> i32,
    ) -> Self {
        // SAFETY: research-only FFI constructor; null checked immediately.
        let ctx = unsafe { create_fn() };
        assert!(!ctx.is_null(), "libsais_unbwt_create_ctx returned null");
        Self {
            ctx,
            free_fn,
            run_fn,
            u: Vec::with_capacity(900_000),
            a: Vec::with_capacity(900_001),
            freq: Vec::with_capacity(256),
        }
    }

    fn run_block(&mut self, b: &Block, pass_freq: bool) -> f64 {
        let n = b.ll.len();
        self.u.resize(n, 0);
        self.a.resize(n + 1, 0);
        let freq_ptr = if pass_freq {
            self.freq.clear();
            self.freq.extend(b.counts.iter().map(|&c| c as i32));
            self.freq.as_ptr()
        } else {
            std::ptr::null()
        };
        let t0 = Instant::now();
        // SAFETY: ctx is valid; u has len n, a has len n + 1, ll has len n,
        // freq_ptr is null or points to 256 valid counts, orig_ptr < n.
        let r = unsafe {
            (self.run_fn)(
                self.ctx,
                b.ll.as_ptr(),
                self.u.as_mut_ptr(),
                self.a.as_mut_ptr(),
                n as i32,
                freq_ptr,
                b.orig_ptr as i32,
            )
        };
        let dt = t0.elapsed().as_secs_f64();
        assert_eq!(r, 0, "libsais cyclic unbwt failed with {r}");
        dt
    }
}

#[cfg(has_ref_libs)]
impl Drop for RefCtx {
    fn drop(&mut self) {
        // SAFETY: ctx was allocated by matching create_fn and freed once on drop.
        unsafe { (self.free_fn)(self.ctx) };
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) * 0.5
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let corpus_path = args
        .get(1)
        .expect("usage: bwt-ref-points CORPUS.bz2 [PASSES] [OUT.json]");
    let passes: usize = args.get(2).map_or(9, |s| s.parse().unwrap());
    let out_path = args.get(3);

    let k = Kernels::detect();
    let data = std::fs::read(corpus_path).expect("read corpus");
    let all_blocks = load_blocks(&data, k);
    let open_blocks: Vec<&Block> = all_blocks.iter().filter(|b| b.is_open).collect();
    let open_bytes: usize = open_blocks.iter().map(|b| b.ll.len()).sum();
    eprintln!(
        "loaded {} total blocks, {} open blocks ({} bytes)",
        all_blocks.len(),
        open_blocks.len(),
        open_bytes
    );

    let mut open_k = OpenCells::default();
    let mut open_out = Vec::with_capacity(900_000);
    let mut seg_tt = TVector::new();
    let mut seg_scratch = SegScratch::default();
    let mut seg_out = Vec::with_capacity(900_000);
    let mut rle_out = Vec::with_capacity(900_000);

    #[cfg(has_ref_libs)]
    let mut sais2123 = RefCtx::new(
        libsais_unbwt_create_ctx,
        libsais_unbwt_free_ctx,
        libsais_unbwt_cyclic_ctx,
    );
    #[cfg(has_ref_libs)]
    let mut bsc2122 = RefCtx::new(
        bsc_libsais_unbwt_create_ctx,
        bsc_libsais_unbwt_free_ctx,
        bsc_libsais_unbwt_cyclic_ctx,
    );
    #[cfg(has_ref_libs)]
    let mut timed2123 = RefCtx::new(
        timed_libsais_unbwt_create_ctx,
        timed_libsais_unbwt_free_ctx,
        timed_libsais_unbwt_cyclic_ctx,
    );

    // Untimed exactness check across every Open block
    for (idx, b) in open_blocks.iter().enumerate() {
        open_k.invert(&b.ll, &b.counts, b.orig_ptr, &mut open_out);
        build(&b.ll, &b.counts, &mut seg_tt);
        let seg = walk_segments_room_parts(&mut seg_tt, b.orig_ptr, &mut seg_out, &mut seg_scratch);
        if seg {
            seg_scratch.assemble(&mut seg_out);
        }
        assert_eq!(open_out, seg_out, "open vs segmented mismatch on block {idx}");
        #[cfg(has_ref_libs)]
        {
            sais2123.run_block(b, true);
            assert_eq!(open_out, sais2123.u, "libsais 2.12.3 (freq) mismatch on block {idx}");
            sais2123.run_block(b, false);
            assert_eq!(open_out, sais2123.u, "libsais 2.12.3 (nofreq) mismatch on block {idx}");
            bsc2122.run_block(b, false);
            assert_eq!(open_out, bsc2122.u, "libbsc libsais 2.12.2 mismatch on block {idx}");
            timed2123.run_block(b, true);
            assert_eq!(open_out, timed2123.u, "timed libsais 2.12.3 mismatch on block {idx}");
        }
        rle_out.clear();
        rle::unrle(&open_out, &mut rle_out, k).unwrap();
        assert_eq!(crc::crc32(&rle_out, k), b.crc, "CRC mismatch on block {idx}");
    }
    eprintln!(
        "exact: {}/{} open blocks byte-identical & CRC-exact across all arms",
        open_blocks.len(),
        open_blocks.len()
    );

    // Whole-block rotated passes
    let mut arms: Vec<&str> = vec!["mibz2_open", "mibz2_segmented"];
    #[cfg(has_ref_libs)]
    arms.extend(["libsais_2123_freq", "libsais_2123_nofreq", "libbsc_2122_nofreq"]);

    let mut totals: Vec<Vec<f64>> = vec![Vec::with_capacity(passes); arms.len()];
    let mut seg_phases: [Vec<f64>; 3] = Default::default();

    for p in 0..passes {
        let mut order: Vec<usize> = (0..arms.len()).collect();
        order.rotate_left(p % arms.len());
        if (p / arms.len()) % 2 == 1 {
            order.reverse();
        }
        for ai in order {
            let mut sum_s = 0.0;
            let mut sp = [0.0f64; 3];
            for b in &open_blocks {
                match arms[ai] {
                    "mibz2_open" => {
                        let t0 = Instant::now();
                        open_k.invert(&b.ll, &b.counts, b.orig_ptr, &mut open_out);
                        sum_s += t0.elapsed().as_secs_f64();
                    }
                    "mibz2_segmented" => {
                        let t0 = Instant::now();
                        build(&b.ll, &b.counts, &mut seg_tt);
                        let t1 = Instant::now();
                        let seg = walk_segments_room_parts(
                            &mut seg_tt,
                            b.orig_ptr,
                            &mut seg_out,
                            &mut seg_scratch,
                        );
                        let t2 = Instant::now();
                        if seg {
                            seg_scratch.assemble(&mut seg_out);
                        }
                        let t3 = Instant::now();
                        sp[0] += (t1 - t0).as_secs_f64();
                        sp[1] += (t2 - t1).as_secs_f64();
                        sp[2] += (t3 - t2).as_secs_f64();
                        sum_s += (t3 - t0).as_secs_f64();
                    }
                    #[cfg(has_ref_libs)]
                    "libsais_2123_freq" => sum_s += sais2123.run_block(b, true),
                    #[cfg(has_ref_libs)]
                    "libsais_2123_nofreq" => sum_s += sais2123.run_block(b, false),
                    #[cfg(has_ref_libs)]
                    "libbsc_2122_nofreq" => sum_s += bsc2122.run_block(b, false),
                    _ => unreachable!(),
                }
            }
            totals[ai].push(sum_s);
            if arms[ai] == "mibz2_segmented" {
                for j in 0..3 {
                    seg_phases[j].push(sp[j]);
                }
            }
        }
    }

    // Component timing passes for libsais 2.12.3 (freq=given and freq=NULL)
    let phase_names = [
        "touch",
        "histogram",
        "bigram_hist_transpose",
        "bigram_starts",
        "first_symbols",
        "bipsi_scatter",
        "mark_setup",
        "decode_chains",
        "link_chains",
        "stitch_copy",
    ];
    let mut comp_freq_ms: [Vec<f64>; 10] = Default::default();
    let mut comp_nofreq_ms: [Vec<f64>; 10] = Default::default();

    #[cfg(has_ref_libs)]
    for _ in 0..passes {
        // SAFETY: single-threaded global phase counters reset/read around timed calls.
        unsafe { timed_libsais_reset_phases() };
        for b in &open_blocks {
            timed2123.run_block(b, true);
        }
        let mut raw = [0u64; 10];
        unsafe { timed_libsais_get_phases(raw.as_mut_ptr()) };
        for j in 0..10 {
            comp_freq_ms[j].push(raw[j] as f64 / 1e6);
        }

        unsafe { timed_libsais_reset_phases() };
        for b in &open_blocks {
            timed2123.run_block(b, false);
        }
        unsafe { timed_libsais_get_phases(raw.as_mut_ptr()) };
        for j in 0..10 {
            comp_nofreq_ms[j].push(raw[j] as f64 / 1e6);
        }
    }

    // Build JSON summary manually (zero external deps)
    let mut j = String::new();
    j.push_str("{\n");
    j.push_str(&format!(
        "  \"open_blocks\": {},\n  \"open_bytes\": {},\n  \"passes\": {},\n",
        open_blocks.len(),
        open_bytes,
        passes
    ));
    j.push_str("  \"arms\": {\n");
    for (i, name) in arms.iter().enumerate() {
        let med_s = median(totals[i].clone());
        let ns_b = med_s * 1e9 / open_bytes as f64;
        let mb_s = open_bytes as f64 / 1e6 / med_s;
        let comma = if i + 1 < arms.len() { "," } else { "" };
        j.push_str(&format!(
            "    \"{name}\": {{\"median_ms\": {:.3}, \"ns_per_byte\": {:.4}, \"mb_per_s\": {:.2}}}{comma}\n",
            med_s * 1000.0,
            ns_b,
            mb_s
        ));
    }
    j.push_str("  },\n");
    j.push_str(&format!(
        "  \"mibz2_segmented_phases_ms\": {{\"build\": {:.3}, \"walk\": {:.3}, \"assemble\": {:.3}}},\n",
        median(seg_phases[0].clone()) * 1000.0,
        median(seg_phases[1].clone()) * 1000.0,
        median(seg_phases[2].clone()) * 1000.0
    ));
    j.push_str("  \"libsais_2123_components_freq_ms\": {\n");
    for (i, pn) in phase_names.iter().enumerate() {
        let val = if comp_freq_ms[i].is_empty() { 0.0 } else { median(comp_freq_ms[i].clone()) };
        let comma = if i + 1 < 10 { "," } else { "" };
        j.push_str(&format!("    \"{pn}\": {val:.3}{comma}\n"));
    }
    j.push_str("  },\n");
    j.push_str("  \"libsais_2123_components_nofreq_ms\": {\n");
    for (i, pn) in phase_names.iter().enumerate() {
        let val = if comp_nofreq_ms[i].is_empty() { 0.0 } else { median(comp_nofreq_ms[i].clone()) };
        let comma = if i + 1 < 10 { "," } else { "" };
        j.push_str(&format!("    \"{pn}\": {val:.3}{comma}\n"));
    }
    j.push_str("  }\n}\n");

    println!("{j}");
    if let Some(path) = out_path {
        let mut f = std::fs::File::create(path).expect("create out json");
        f.write_all(j.as_bytes()).expect("write out json");
    }
}
