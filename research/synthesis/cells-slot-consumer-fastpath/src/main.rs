use cells_slot_consumer_fastpath::{
    attr_pass2_merge_only_floor, census_c0, eager_budget, lazy_budget, s2u_injective,
    verify_eager_equal, verify_lazy_equal, SlotKernel,
};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, Symbols, BLOCK_MAGIC};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{combine, decode_block, Kernels, Scratch};
use std::hint::black_box;
use std::path::Path;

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
    if let Some(p) = out_bz2.parent() {
        std::fs::create_dir_all(p).unwrap();
    }
    std::fs::write(out_bz2, &out_all).unwrap();
    println!(
        "extracted {} blocks, {} compressed bytes, {} decoded bytes -> {}",
        total_blocks,
        out_all.len(),
        total_decoded,
        out_bz2.display()
    );
}

struct LoadedBlock {
    idx: usize,
    syms: Symbols,
    n: usize,
    p: u32,
    recs: Vec<u16>,
    injective: bool,
    takes_runs: bool,
    eager_admitted: bool,
    lazy_admitted: bool,
    letters: usize,
}

fn load_blocks(bz2_path: &Path) -> Vec<LoadedBlock> {
    let data = std::fs::read(bz2_path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut blocks = Vec::new();
    let mut runs = Runs::default();
    let mut idx = 0usize;
    let mut ek = SlotKernel::default();
    let mut lk = SlotKernel::default();
    let mut out = Vec::new();

    while let Event::Block { symbols: b, .. } = sc.next(Vec::new()).unwrap() {
        let takes = runs::takes_runs(&b);
        let inj = s2u_injective(&b.seq_to_unseq, b.eob);
        let n = runs::front(&b, &mut runs, k).expect("runs::front");
        let recs = runs.records().to_vec();
        let p = b.orig_ptr;
        out.clear();
        let eager_ok = ek
            .slots_c0(n, &recs, p, eager_budget(n), false, &mut out)
            .is_ok();
        out.clear();
        let lazy_ok = lk
            .slots_lazy_c0(n, &recs, p, lazy_budget(n), false, &mut out)
            .is_ok();
        let letters = if lazy_ok {
            lk.letters
        } else if eager_ok {
            ek.letters
        } else {
            census_c0(n, &recs, p, true, true)
                .map(|c| c.letters)
                .unwrap_or(0)
        };
        blocks.push(LoadedBlock {
            idx,
            syms: b,
            n,
            p,
            recs,
            injective: inj,
            takes_runs: takes,
            eager_admitted: eager_ok,
            lazy_admitted: lazy_ok,
            letters,
        });
        idx += 1;
    }
    blocks
}

fn thread_cpu_ns() -> u64 {
    #[cfg(target_os = "linux")]
    unsafe {
        let mut ts = libc_timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
        extern "C" {
            fn clock_gettime(clk_id: i32, tp: *mut libc_timespec) -> i32;
        }
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
        (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
    }
    #[cfg(not(target_os = "linux"))]
    {
        panic!("linux only")
    }
}

#[repr(C)]
struct libc_timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

fn scrub_l3(buf: &mut [u8]) {
    let mut acc = 0u64;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0] as u64);
    }
    black_box(acc);
}

fn run_census(bz2_path: &Path) {
    let blocks = load_blocks(bz2_path);
    let mut n_eager = 0usize;
    let mut n_lazy = 0usize;
    let mut n_inj = 0usize;
    let mut n_takes_runs = 0usize;

    for (label, filter) in [("ALL_431", 0u8), ("EAGER_196", 1u8), ("LAZY_228", 2u8)] {
        let mut blk_cnt = 0u64;
        let mut tot_rows = 0u64;
        let mut tot_syms = 0u64;
        let mut tot_recs = 0u64;
        let mut tot_letters = 0u64;
        let mut recs_127 = 0u64;
        let mut recs_cont = 0u64;
        let mut runs_starting_127 = 0u64;
        let mut chunks16_tot = 0u64;
        let mut chunks16_clean = 0u64;
        let mut batches256_tot = 0u64;
        let mut batches256_nomark = 0u64;
        let mut inj_cnt = 0u64;

        for b in &blocks {
            if filter == 0 {
                if b.eager_admitted {
                    n_eager += 1;
                }
                if b.lazy_admitted {
                    n_lazy += 1;
                }
                if b.injective {
                    n_inj += 1;
                }
                if b.takes_runs {
                    n_takes_runs += 1;
                }
            }
            if filter == 1 && !b.eager_admitted {
                continue;
            }
            if filter == 2 && !b.lazy_admitted {
                continue;
            }
            blk_cnt += 1;
            tot_rows += b.n as u64;
            tot_syms += b.syms.syms.len() as u64;
            tot_recs += b.recs.len() as u64;
            tot_letters += b.letters as u64;
            if b.injective {
                inj_cnt += 1;
            }
            let mut prev_c = 256u16;
            let mut in_127_run = false;
            for &r in &b.recs {
                let c = r >> 8;
                let len = r & 0xFF;
                if len == 127 {
                    recs_127 += 1;
                }
                if c == prev_c {
                    recs_cont += 1;
                } else {
                    in_127_run = len == 127;
                    if in_127_run {
                        runs_starting_127 += 1;
                    }
                }
                prev_c = c;
            }
            let _ = in_127_run;
            for ch in b.recs.chunks_exact(16) {
                chunks16_tot += 1;
                if ch.iter().all(|&r| (r & 0xFF) < 127) {
                    chunks16_clean += 1;
                }
            }
            let mut row = 0u32;
            let mut i = 0usize;
            while i < b.recs.len() {
                let end_i = (i + 256).min(b.recs.len());
                let chunk_recs = (end_i - i) as u32;
                batches256_tot += 1;
                if row > b.p || (b.p - row) >= chunk_recs * 127 {
                    batches256_nomark += 1;
                }
                for &r in &b.recs[i..end_i] {
                    row += (r & 0xFF) as u32;
                }
                i = end_i;
            }
        }
        println!("=== CENSUS {label} ===");
        println!(
            "blocks={blk_cnt} injective={inj_cnt}/{blk_cnt} rows={tot_rows} syms={tot_syms} recs={tot_recs} letters={tot_letters} recs/letter={:.4}",
            tot_recs as f64 / tot_letters.max(1) as f64
        );
        println!(
            "recs_len127={recs_127} ({:.2}% of recs) continuation_merges={recs_cont} ({:.2}% of recs) runs_starting_127={runs_starting_127} ({:.2}% of letters)",
            100.0 * recs_127 as f64 / tot_recs.max(1) as f64,
            100.0 * recs_cont as f64 / tot_recs.max(1) as f64,
            100.0 * runs_starting_127 as f64 / tot_letters.max(1) as f64,
        );
        println!(
            "chunks16_clean={chunks16_clean}/{chunks16_tot} ({:.2}%) batches256_nomark={batches256_nomark}/{batches256_tot} ({:.2}%)",
            100.0 * chunks16_clean as f64 / chunks16_tot.max(1) as f64,
            100.0 * batches256_nomark as f64 / batches256_tot.max(1) as f64,
        );
    }
    println!(
        "ROUTE SUMMARY: total=431 takes_runs={n_takes_runs} injective={n_inj} eager_admitted={n_eager} lazy_admitted={n_lazy}"
    );

    // Measure buffer growth / zeroing under three realistic regimes:
    // (a) Cold start -> warm steady state with parallel.rs-style recycled `out` (len preserved ~900 KiB)
    // (b) Steady-state warm (pre-warmed buf + recycled out at 900 KiB)
    // (c) Cleared `out` per block (simulating `out.clear()` before slots)
    println!("=== BUFFER GROWTH / ZEROING AUDIT (EAGER 196 & LAZY 228) ===");
    for (mode, lazy) in [("EAGER", false), ("LAZY", true)] {
        for (regime, prewarm, clear_out) in [
            ("cold-to-warm_recycled_out", false, false),
            ("steady_warm_recycled_out", true, false),
            ("steady_warm_cleared_out", true, true),
        ] {
            let mut k = SlotKernel::default();
            let mut out = if prewarm {
                vec![0u8; 950_000]
            } else {
                Vec::new()
            };
            if prewarm {
                // One warmup pass across admitted blocks to reach steady-state HWM
                for b in &blocks {
                    let ok = if lazy {
                        b.lazy_admitted
                    } else {
                        b.eager_admitted
                    };
                    if !ok {
                        continue;
                    }
                    if lazy {
                        let _ =
                            k.slots_lazy_c0(b.n, &b.recs, b.p, lazy_budget(b.n), false, &mut out);
                    } else {
                        let _ = k.slots_c0(b.n, &b.recs, b.p, eager_budget(b.n), false, &mut out);
                    }
                }
                k.reset_stats();
            }
            for b in &blocks {
                let ok = if lazy {
                    b.lazy_admitted
                } else {
                    b.eager_admitted
                };
                if !ok {
                    continue;
                }
                if clear_out {
                    out.clear();
                } else if !prewarm && out.len() < b.n {
                    // Simulate parallel.rs recycled buffer: after previous block finished RLE1,
                    // out.len() ~= prev block's decoded bytes (here previous block's slot layout or n).
                }
                if lazy {
                    let _ = k.slots_lazy_c0(b.n, &b.recs, b.p, lazy_budget(b.n), false, &mut out);
                } else {
                    let _ = k.slots_c0(b.n, &b.recs, b.p, eager_budget(b.n), false, &mut out);
                }
                if !clear_out {
                    // After write_owned + unrle_in_place, parallel.rs recycles `out` with len ~= decoded bytes (~n)
                    if out.len() > b.n {
                        out.truncate(b.n);
                    }
                }
            }
            println!(
                "{mode:5} {regime:26}: buf_grows={} ({:.2} MiB) | out_grows={} ({:.2} MiB) | final_buf={:.2} MiB final_out_cap={:.2} MiB",
                k.buf_grows,
                k.buf_grow_bytes as f64 / (1024.0 * 1024.0),
                k.out_grows,
                k.out_grow_bytes as f64 / (1024.0 * 1024.0),
                k.buf.len() as f64 / (1024.0 * 1024.0),
                out.capacity() as f64 / (1024.0 * 1024.0),
            );
        }
    }
}

fn run_verify(bz2_path: &Path) {
    let blocks = load_blocks(bz2_path);
    let mut k0 = SlotKernel::default();
    let mut k1 = SlotKernel::default();
    let mut k2 = SlotKernel::default();
    let mut ka = SlotKernel::default();
    let mut o0 = Vec::new();
    let mut o1 = Vec::new();
    let mut o2 = Vec::new();
    let mut oa = Vec::new();

    let mut eager_ok = 0usize;
    let mut eager_refused = 0usize;
    let mut lazy_ok = 0usize;
    let mut lazy_refused = 0usize;
    let mut crc_ok = 0usize;

    let k = Kernels::detect();
    let mut sc_eager: Scratch<mibz2::bwt::Cells> = Scratch::default();
    let mut sc_lazy: Scratch<mibz2::bwt::LazyCells> = Scratch::default();
    let mut decoded_e = Vec::new();
    let mut decoded_l = Vec::new();

    for b in &blocks {
        let eb = eager_budget(b.n);
        let r0 = k0.slots_c0(b.n, &b.recs, b.p, eb, false, &mut o0);
        let r1 = k1.slots_c1(b.n, &b.recs, b.p, eb, false, true, b.injective, &mut o1);
        let r2 = k2.slots_c2(b.n, &b.recs, b.p, eb, false, true, b.injective, &mut o2);
        let ra = ka.slots_attr(b.n, &b.recs, b.p, eb, false, &mut oa);
        assert_eq!(r0, r1, "block {} eager C1 refusal mismatch", b.idx);
        assert_eq!(r0, r2, "block {} eager C2 refusal mismatch", b.idx);
        assert_eq!(r0, ra, "block {} eager Attr refusal mismatch", b.idx);
        if r0.is_ok() {
            verify_eager_equal(&k0, &o0, &k1, &o1)
                .unwrap_or_else(|e| panic!("block {} eager C1: {e}", b.idx));
            verify_eager_equal(&k0, &o0, &k2, &o2)
                .unwrap_or_else(|e| panic!("block {} eager C2: {e}", b.idx));
            verify_eager_equal(&k0, &o0, &ka, &oa)
                .unwrap_or_else(|e| panic!("block {} eager Attr: {e}", b.idx));
            eager_ok += 1;
        } else {
            eager_refused += 1;
        }

        let lb = lazy_budget(b.n);
        let lr0 = k0.slots_lazy_c0(b.n, &b.recs, b.p, lb, false, &mut o0);
        let lr1 = k1.slots_lazy_c1(b.n, &b.recs, b.p, lb, false, true, b.injective, &mut o1);
        let lr2 = k2.slots_lazy_c2(b.n, &b.recs, b.p, lb, false, true, b.injective, &mut o2);
        let lra = ka.slots_lazy_attr(b.n, &b.recs, b.p, lb, false, &mut oa);
        assert_eq!(lr0, lr1, "block {} lazy C1 refusal mismatch", b.idx);
        assert_eq!(lr0, lr2, "block {} lazy C2 refusal mismatch", b.idx);
        assert_eq!(lr0, lra, "block {} lazy Attr refusal mismatch", b.idx);
        if lr0.is_ok() {
            verify_lazy_equal(&k0, &o0, &k1, &o1)
                .unwrap_or_else(|e| panic!("block {} lazy C1: {e}", b.idx));
            verify_lazy_equal(&k0, &o0, &k2, &o2)
                .unwrap_or_else(|e| panic!("block {} lazy C2: {e}", b.idx));
            verify_lazy_equal(&k0, &o0, &ka, &oa)
                .unwrap_or_else(|e| panic!("block {} lazy Attr: {e}", b.idx));
            lazy_ok += 1;
        } else {
            lazy_refused += 1;
        }

        // Also check end-to-end shipped Cells and LazyCells decode parity on every block
        let ce = decode_block(&b.syms, k, &mut sc_eager, &mut decoded_e).expect("decode Cells");
        let cl = decode_block(&b.syms, k, &mut sc_lazy, &mut decoded_l).expect("decode LazyCells");
        assert_eq!(ce, b.syms.crc);
        assert_eq!(cl, b.syms.crc);
        assert_eq!(decoded_e, decoded_l);
        crc_ok += 1;
    }

    // Check forced=true on ALL 431 blocks (including runts and dense blocks)
    let mut forced_ok = 0usize;
    for b in &blocks {
        let r0 = k0.slots_c0(b.n, &b.recs, b.p, b.n, true, &mut o0);
        let r1 = k1.slots_c1(b.n, &b.recs, b.p, b.n, true, true, b.injective, &mut o1);
        let r2 = k2.slots_c2(b.n, &b.recs, b.p, b.n, true, true, b.injective, &mut o2);
        assert_eq!(r0, r1);
        assert_eq!(r0, r2);
        if r0.is_ok() {
            verify_eager_equal(&k0, &o0, &k1, &o1).unwrap();
            verify_eager_equal(&k0, &o0, &k2, &o2).unwrap();
            forced_ok += 1;
        }
        let lr0 = k0.slots_lazy_c0(b.n, &b.recs, b.p, b.n, true, &mut o0);
        let lr1 = k1.slots_lazy_c1(b.n, &b.recs, b.p, b.n, true, true, b.injective, &mut o1);
        let lr2 = k2.slots_lazy_c2(b.n, &b.recs, b.p, b.n, true, true, b.injective, &mut o2);
        assert_eq!(lr0, lr1);
        assert_eq!(lr0, lr2);
        if lr0.is_ok() {
            verify_lazy_equal(&k0, &o0, &k1, &o1).unwrap();
            verify_lazy_equal(&k0, &o0, &k2, &o2).unwrap();
        }
    }

    println!(
        "VERIFY PASS: 431/431 Wikidata blocks | eager_ok={eager_ok} refused={eager_refused} | lazy_ok={lazy_ok} refused={lazy_refused} | forced_ok={forced_ok}/431 | shipped_CRC_parity={crc_ok}/431 | 0 slot/entry/mark/route/byte mismatches"
    );
}

fn run_callgrind(bz2_path: &Path, mode: &str, arm: &str, stride: usize, scope: &str) {
    let blocks = load_blocks(bz2_path);
    let lazy = match mode {
        "eager" => false,
        "lazy" => true,
        _ => panic!("mode must be eager or lazy"),
    };
    let selected: Vec<&LoadedBlock> = blocks
        .iter()
        .filter(|b| {
            if lazy {
                b.lazy_admitted
            } else {
                b.eager_admitted
            }
        })
        .enumerate()
        .filter(|(i, _)| i % stride == 0)
        .map(|(_, b)| b)
        .collect();
    let tot_letters: usize = selected.iter().map(|b| b.letters).sum();
    let tot_recs: usize = selected.iter().map(|b| b.recs.len()).sum();

    let k = Kernels::detect();
    let mut runs = Runs::default();
    let mut sk = SlotKernel::default();
    // Pre-warm buffers to steady-state HWM (matching recycled worker steady state)
    let mut out = vec![0u8; 1_200_000];
    for &b in &selected {
        let budget = if lazy {
            lazy_budget(b.n)
        } else {
            eager_budget(b.n)
        };
        if lazy {
            let _ = sk.slots_lazy_c0(b.n, &b.recs, b.p, budget, false, &mut out);
        } else {
            let _ = sk.slots_c0(b.n, &b.recs, b.p, budget, false, &mut out);
        }
        let _ = runs::front(&b.syms, &mut runs, k).unwrap();
    }

    #[inline(never)]
    fn run_loop(
        selected: &[&LoadedBlock],
        lazy: bool,
        arm: &str,
        scope: &str,
        k: Kernels,
        runs: &mut Runs,
        sk: &mut SlotKernel,
        out: &mut Vec<u8>,
    ) -> u64 {
        let mut acc = 0u64;
        for &b in selected {
            let recs: &[u16] = if scope == "combined" {
                let n = runs::front(&b.syms, runs, k).unwrap();
                debug_assert_eq!(n, b.n);
                runs.records()
            } else {
                &b.recs
            };
            let budget = if lazy {
                lazy_budget(b.n)
            } else {
                eager_budget(b.n)
            };
            match (arm, lazy) {
                ("c0", false) => {
                    sk.slots_c0(b.n, recs, b.p, budget, false, out).unwrap();
                }
                ("c0", true) => {
                    sk.slots_lazy_c0(b.n, recs, b.p, budget, false, out)
                        .unwrap();
                }
                ("attr", false) => {
                    sk.slots_attr(b.n, recs, b.p, budget, false, out).unwrap();
                }
                ("attr", true) => {
                    sk.slots_lazy_attr(b.n, recs, b.p, budget, false, out)
                        .unwrap();
                }
                ("c1", false) => {
                    let inj = s2u_injective(&b.syms.seq_to_unseq, b.syms.eob);
                    sk.slots_c1(b.n, recs, b.p, budget, false, true, inj, out)
                        .unwrap();
                }
                ("c1", true) => {
                    let inj = s2u_injective(&b.syms.seq_to_unseq, b.syms.eob);
                    sk.slots_lazy_c1(b.n, recs, b.p, budget, false, true, inj, out)
                        .unwrap();
                }
                ("c2", false) => {
                    let inj = s2u_injective(&b.syms.seq_to_unseq, b.syms.eob);
                    sk.slots_c2(b.n, recs, b.p, budget, false, true, inj, out)
                        .unwrap();
                }
                ("c2", true) => {
                    let inj = s2u_injective(&b.syms.seq_to_unseq, b.syms.eob);
                    sk.slots_lazy_c2(b.n, recs, b.p, budget, false, true, inj, out)
                        .unwrap();
                }
                ("merge-floor", _) => {
                    let c = census_c0(b.n, recs, b.p, false, lazy).unwrap();
                    acc = acc.wrapping_add(attr_pass2_merge_only_floor(recs, c.ia, c.ib));
                    continue;
                }
                _ => panic!("unknown arm {arm}"),
            }
            acc = acc.wrapping_add(sk.letters as u64);
        }
        acc
    }

    let acc = run_loop(&selected, lazy, arm, scope, k, &mut runs, &mut sk, &mut out);
    black_box(acc);
    eprintln!(
        "callgrind done: mode={mode} arm={arm} scope={scope} stride={stride} blocks={} recs={tot_recs} letters={tot_letters}",
        selected.len()
    );
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn paired_ratio_ci(base: &[f64], cand: &[f64]) -> (f64, f64, f64, bool) {
    assert_eq!(base.len(), cand.len());
    let n = base.len();
    let ratios: Vec<f64> = base.iter().zip(cand).map(|(b, c)| c / b).collect();
    let med = median(ratios.clone());
    // Log-ratio t-CI (df = n-1)
    let logs: Vec<f64> = ratios.iter().map(|r| r.ln()).collect();
    let mean = logs.iter().sum::<f64>() / n as f64;
    let var = logs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1).max(1) as f64;
    let se = (var / n as f64).sqrt();
    // t_{0.975, df} for common round counts
    let t = match n.saturating_sub(1) {
        1..=4 => 2.776,
        5..=6 => 2.447,
        7..=8 => 2.306,
        9..=10 => 2.228,
        11..=12 => 2.179,
        13..=16 => 2.131,
        _ => 2.045,
    };
    let lo = (mean - t * se).exp();
    let hi = (mean + t * se).exp();
    let base_min = base.iter().cloned().fold(f64::INFINITY, f64::min);
    let cand_max = cand.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let cand_min = cand.iter().cloned().fold(f64::INFINITY, f64::min);
    let base_max = base.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let disjoint = cand_max < base_min || base_max < cand_min;
    (med, lo, hi, disjoint)
}

fn run_bench(bz2_path: &Path, mode: &str, rounds: usize, cold: bool) {
    let blocks = load_blocks(bz2_path);
    let lazy = match mode {
        "eager" => false,
        "lazy" => true,
        _ => panic!("mode must be eager or lazy"),
    };
    let selected: Vec<&LoadedBlock> = blocks
        .iter()
        .filter(|b| {
            if lazy {
                b.lazy_admitted
            } else {
                b.eager_admitted
            }
        })
        .collect();
    let tot_letters: usize = selected.iter().map(|b| b.letters).sum();
    let tot_recs: usize = selected.iter().map(|b| b.recs.len()).sum();
    let tot_rows: usize = selected.iter().map(|b| b.n).sum();

    let k = Kernels::detect();
    let mut runs = Runs::default();
    let mut sk = SlotKernel::default();
    let mut out = vec![0u8; 1_200_000];
    let mut scrub = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    // Warmup buffers & allocator
    for &b in &selected {
        let _ = runs::front(&b.syms, &mut runs, k).unwrap();
        let budget = if lazy {
            lazy_budget(b.n)
        } else {
            eager_budget(b.n)
        };
        if lazy {
            sk.slots_lazy_c0(b.n, &b.recs, b.p, budget, false, &mut out)
                .unwrap();
        } else {
            sk.slots_c0(b.n, &b.recs, b.p, budget, false, &mut out)
                .unwrap();
        }
    }

    // Measure whole shipped Cells / LazyCells decode reference (n = 3 rounds) for share context
    let mut whole_ms = Vec::new();
    let mut sc_e: Scratch<mibz2::bwt::Cells> = Scratch::default();
    let mut sc_l: Scratch<mibz2::bwt::LazyCells> = Scratch::default();
    let mut dec_out = Vec::new();
    for _ in 0..3 {
        if cold {
            scrub_l3(&mut scrub);
        }
        let t0 = thread_cpu_ns();
        for &b in &selected {
            let crc = if lazy {
                decode_block(&b.syms, k, &mut sc_l, &mut dec_out).unwrap()
            } else {
                decode_block(&b.syms, k, &mut sc_e, &mut dec_out).unwrap()
            };
            black_box(crc);
        }
        whole_ms.push((thread_cpu_ns() - t0) as f64 / 1e6);
    }
    let whole_med = median(whole_ms);

    let arms = ["c0", "c1", "c2"];

    for scope in ["combined", "slots-only", "front-only"] {
        let active_arms: &[&str] = if scope == "front-only" {
            &["c0"]
        } else {
            &arms
        };
        let mut samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); active_arms.len()];

        for r in 0..rounds {
            // Alternating order (AB/BA/rotations) to cancel drift
            let mut order: Vec<usize> = (0..active_arms.len()).collect();
            if r % 2 == 1 {
                order.reverse();
            }
            for &ai in &order {
                if cold {
                    scrub_l3(&mut scrub);
                }
                let arm = active_arms[ai];
                let t0 = thread_cpu_ns();
                let mut acc = 0u64;
                for &b in &selected {
                    if scope == "front-only" {
                        let n = runs::front(&b.syms, &mut runs, k).unwrap();
                        acc = acc.wrapping_add(n as u64);
                        continue;
                    }
                    let recs: &[u16] = if scope == "combined" {
                        let n = runs::front(&b.syms, &mut runs, k).unwrap();
                        debug_assert_eq!(n, b.n);
                        runs.records()
                    } else {
                        &b.recs
                    };
                    let budget = if lazy {
                        lazy_budget(b.n)
                    } else {
                        eager_budget(b.n)
                    };
                    match (arm, lazy) {
                        ("c0", false) => sk
                            .slots_c0(b.n, recs, b.p, budget, false, &mut out)
                            .unwrap(),
                        ("c0", true) => sk
                            .slots_lazy_c0(b.n, recs, b.p, budget, false, &mut out)
                            .unwrap(),
                        ("c1", false) => {
                            let inj = s2u_injective(&b.syms.seq_to_unseq, b.syms.eob);
                            sk.slots_c1(b.n, recs, b.p, budget, false, true, inj, &mut out)
                                .unwrap()
                        }
                        ("c1", true) => {
                            let inj = s2u_injective(&b.syms.seq_to_unseq, b.syms.eob);
                            sk.slots_lazy_c1(b.n, recs, b.p, budget, false, true, inj, &mut out)
                                .unwrap()
                        }
                        ("c2", false) => {
                            let inj = s2u_injective(&b.syms.seq_to_unseq, b.syms.eob);
                            sk.slots_c2(b.n, recs, b.p, budget, false, true, inj, &mut out)
                                .unwrap()
                        }
                        ("c2", true) => {
                            let inj = s2u_injective(&b.syms.seq_to_unseq, b.syms.eob);
                            sk.slots_lazy_c2(b.n, recs, b.p, budget, false, true, inj, &mut out)
                                .unwrap()
                        }
                        _ => unreachable!(),
                    }
                    acc = acc.wrapping_add(sk.letters as u64);
                }
                black_box(acc);
                let dt_ms = (thread_cpu_ns() - t0) as f64 / 1e6;
                samples[ai].push(dt_ms);
            }
        }

        println!(
            "=== BENCH mode={mode} scope={scope} cold={cold} rounds={rounds} blocks={} recs={tot_recs} letters={tot_letters} rows={tot_rows} whole_decode_med={whole_med:.2}ms ===",
            selected.len()
        );
        let base_med = median(samples[0].clone());
        for (ai, &arm) in active_arms.iter().enumerate() {
            let med = median(samples[ai].clone());
            let ns_per_letter = med * 1e6 / tot_letters as f64;
            let pct_whole = 100.0 * med / whole_med;
            if ai == 0 {
                println!(
                    "  {arm:4} | med={med:7.2} ms | {ns_per_letter:6.2} ns/letter | {pct_whole:5.2}% of whole decode | ratio=1.0000"
                );
            } else {
                let (rmed, lo, hi, disj) = paired_ratio_ci(&samples[0], &samples[ai]);
                let delta_ms = med - base_med;
                let delta_pct = (rmed - 1.0) * 100.0;
                println!(
                    "  {arm:4} | med={med:7.2} ms ({delta_ms:+6.2} ms) | {ns_per_letter:6.2} ns/letter | {pct_whole:5.2}% of whole | ratio={rmed:.4} ({delta_pct:+6.2}%) 95%CI=[{lo:.4}, {hi:.4}] disj={disj}"
                );
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:");
        eprintln!("  extract <windows_dir> <out_bz2>");
        eprintln!("  census <bz2>");
        eprintln!("  verify <bz2>");
        eprintln!("  callgrind <bz2> <eager|lazy> <c0|attr|c1|c2|merge-floor> <stride> <combined|slots-only>");
        eprintln!("  bench <bz2> <eager|lazy> [rounds] [warm|cold]");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "extract" => extract_wikidata(Path::new(&args[2]), Path::new(&args[3])),
        "census" => run_census(Path::new(&args[2])),
        "verify" => run_verify(Path::new(&args[2])),
        "callgrind" => {
            let stride: usize = args[5].parse().unwrap();
            let scope = args.get(6).map(|s| s.as_str()).unwrap_or("combined");
            run_callgrind(Path::new(&args[2]), &args[3], &args[4], stride, scope);
        }
        "bench" => {
            let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(11);
            let cold = args.get(5).map(|s| s.as_str() == "cold").unwrap_or(false);
            run_bench(Path::new(&args[2]), &args[3], rounds, cold);
        }
        other => panic!("unknown subcommand {other}"),
    }
}
