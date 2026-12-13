#![forbid(unsafe_code)]
//! Benchmark, exactness, and adversarial verification driver for `simd-cert-stripe-pool`.

use std::env;
use std::fs;
use std::io::Read;
use std::sync::Arc;
use std::time::Instant;

use mibz2::simd_cert_pool::{
    certify_block_header, decode_simd_pool, decode_stripe_cert, find_all_magics, CertVerdict,
    FinderKind, PoolStats, RejectReason,
};
use mibz2::{BzReader, Error, ErrorKind};

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;

struct StreamFold {
    h: u64,
    rem: [u8; 8],
    rem_len: usize,
}

impl StreamFold {
    fn new() -> Self {
        Self {
            h: 0xCBF2_9CE4_8422_2325,
            rem: [0; 8],
            rem_len: 0,
        }
    }
    #[inline]
    fn mix(&mut self, w: u64) {
        self.h = self
            .h
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(13)
            ^ w;
    }
    fn update(&mut self, mut bytes: &[u8]) {
        if self.rem_len > 0 {
            let need = 8 - self.rem_len;
            if bytes.len() < need {
                self.rem[self.rem_len..self.rem_len + bytes.len()].copy_from_slice(bytes);
                self.rem_len += bytes.len();
                return;
            }
            self.rem[self.rem_len..8].copy_from_slice(&bytes[..need]);
            let w = u64::from_le_bytes(self.rem);
            self.mix(w);
            self.rem_len = 0;
            bytes = &bytes[need..];
        }
        let chunks = bytes.chunks_exact(8);
        let tail = chunks.remainder();
        for c in chunks {
            self.mix(u64::from_le_bytes(c.try_into().unwrap()));
        }
        if !tail.is_empty() {
            self.rem[..tail.len()].copy_from_slice(tail);
            self.rem_len = tail.len();
        }
    }
    fn finish(mut self) -> u64 {
        if self.rem_len > 0 {
            let mut pad = [0u8; 8];
            pad[..self.rem_len].copy_from_slice(&self.rem[..self.rem_len]);
            self.mix(u64::from_le_bytes(pad) ^ (self.rem_len as u64).rotate_left(56));
        }
        self.h
    }
}

fn read_vm_hwm_kib() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|x| x.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn read_self_sched() -> (u64, u64) {
    let s = fs::read_to_string("/proc/self/schedstat").unwrap_or_default();
    let mut it = s.split_whitespace();
    let exec_ns = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let delay_ns = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    (exec_ns, delay_ns)
}

fn read_proc_ticks() -> (u64, u64, u64) {
    let stat = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let rparen = stat.rfind(')').unwrap_or(0);
    let fields: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
    let minflt = fields.get(7).and_then(|x| x.parse().ok()).unwrap_or(0);
    let utime = fields.get(11).and_then(|x| x.parse().ok()).unwrap_or(0);
    let stime = fields.get(12).and_then(|x| x.parse().ok()).unwrap_or(0);
    (utime, stime, minflt)
}

fn parse_finder(s: &str) -> FinderKind {
    match s {
        "d0" | "f4_bitset" => FinderKind::F4Bitset,
        "d1" | "f4_m0m1" => FinderKind::F4M0M1Safe,
        "d2" | "avx2_2b" => FinderKind::Avx2TwoByte,
        "d3" | "avx2_3b" => FinderKind::Avx2ThreeByte,
        _ => panic!("unknown finder: {s}"),
    }
}

fn concat_repeats(unit: &[u8], repeats: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(unit.len() * repeats);
    for _ in 0..repeats {
        out.extend_from_slice(unit);
    }
    out
}

fn configure_mode(mode: &str) {
    #[cfg(overlay)]
    {
        match mode {
            "C" | "F" => mibz2::configure(false),
            "T" | "FT" => mibz2::configure(true),
            _ => panic!("unknown mode: {mode}"),
        }
    }
    #[cfg(not(overlay))]
    {
        let _ = mode;
    }
}

struct SharedSlice {
    buf: std::sync::Arc<[u8]>,
    pos: usize,
}

impl Read for SharedSlice {
    fn read(&mut self, dst: &mut [u8]) -> std::io::Result<usize> {
        let rem = &self.buf[self.pos..];
        let n = rem.len().min(dst.len());
        dst[..n].copy_from_slice(&rem[..n]);
        self.pos += n;
        Ok(n)
    }
}

fn run_bz(data: std::sync::Arc<[u8]>, workers: usize, slots_mult: usize) -> Result<(u64, u64), Error> {
    let slots = (workers * slots_mult).max(2);
    let mut r = BzReader::parallel_with(
        SharedSlice { buf: data, pos: 0 },
        workers,
        slots,
        mibz2::Kernels::detect(),
    );
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0u64;
    let mut fold = StreamFold::new();
    loop {
        match r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                total += n as u64;
                fold.update(&buf[..n]);
            }
            Err(e) => {
                if let Some(inner) = e.into_inner() {
                    if let Ok(bz_err) = inner.downcast::<Error>() {
                        return Err(*bz_err);
                    }
                }
                return Err(Error {
                    kind: ErrorKind::Truncated,
                    block: None,
                    bit: None,
                });
            }
        }
    }
    Ok((total, fold.finish()))
}

fn run_pooled(data: &[u8], workers: usize) -> Result<(u64, u64, bool), Error> {
    let mut total = 0u64;
    let mut fold = StreamFold::new();
    let reuse = mibz2::pooled::decode_pooled_with_reuse(data, workers, workers, true, |chunk| {
        total += chunk.len() as u64;
        fold.update(chunk);
    })?;
    Ok((total, fold.finish(), reuse.fallback))
}

fn run_arch(
    arch: &str,
    data: &std::sync::Arc<[u8]>,
    workers: usize,
    slots_mult: usize,
    stripe_kb: usize,
) -> Result<(u64, u64, PoolStats), Error> {
    let mut total = 0u64;
    let mut fold = StreamFold::new();
    match arch {
        "bz" => {
            let (t, f) = run_bz(std::sync::Arc::clone(data), workers, slots_mult)?;
            Ok((t, f, PoolStats::default()))
        }
        "pool" => {
            let (t, f, fb) = run_pooled(data, workers)?;
            let mut st = PoolStats::default();
            if fb {
                st.blocks_reconciled_gap = 1;
            }
            Ok((t, f, st))
        }
        "simd_pool_2b" => {
            let st = decode_simd_pool(
                data,
                workers,
                slots_mult,
                FinderKind::Avx2TwoByte,
                true,
                |chunk| {
                    total += chunk.len() as u64;
                    fold.update(chunk);
                },
            )?;
            Ok((total, fold.finish(), st))
        }
        "simd_pool_3b" => {
            let st = decode_simd_pool(
                data,
                workers,
                slots_mult,
                FinderKind::Avx2ThreeByte,
                true,
                |chunk| {
                    total += chunk.len() as u64;
                    fold.update(chunk);
                },
            )?;
            Ok((total, fold.finish(), st))
        }
        "simd_pool_nocert" => {
            let st = decode_simd_pool(
                data,
                workers,
                slots_mult,
                FinderKind::Avx2ThreeByte,
                false,
                |chunk| {
                    total += chunk.len() as u64;
                    fold.update(chunk);
                },
            )?;
            Ok((total, fold.finish(), st))
        }
        "stripe_cert_2b" => {
            let st = decode_stripe_cert(
                data,
                workers,
                slots_mult,
                stripe_kb,
                FinderKind::Avx2TwoByte,
                true,
                |chunk| {
                    total += chunk.len() as u64;
                    fold.update(chunk);
                },
            )?;
            Ok((total, fold.finish(), st))
        }
        "stripe_cert_3b" => {
            let st = decode_stripe_cert(
                data,
                workers,
                slots_mult,
                stripe_kb,
                FinderKind::Avx2ThreeByte,
                true,
                |chunk| {
                    total += chunk.len() as u64;
                    fold.update(chunk);
                },
            )?;
            Ok((total, fold.finish(), st))
        }
        "stripe_nocert" => {
            let st = decode_stripe_cert(
                data,
                workers,
                slots_mult,
                stripe_kb,
                FinderKind::Avx2ThreeByte,
                false,
                |chunk| {
                    total += chunk.len() as u64;
                    fold.update(chunk);
                },
            )?;
            Ok((total, fold.finish(), st))
        }
        _ => panic!("unknown arch: {arch}"),
    }
}

/// Build a 100%-valid bzip2 stream whose single block uses a flat 8-bit Huffman table (so
/// compressed symbols map 1-to-1 to raw bytes in the bitstream) and embeds `n_false` exact
/// 48-bit `BLOCK_MAGIC` patterns inside its compressed payload at varied bit shifts!
struct BitWriter {
    buf: Vec<u8>,
    cur: u8,
    nbits: u8,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            buf: Vec::new(),
            cur: 0,
            nbits: 0,
        }
    }
    fn put(&mut self, val: u64, n: u32) {
        for i in (0..n).rev() {
            self.cur = (self.cur << 1) | (((val >> i) & 1) as u8);
            self.nbits += 1;
            if self.nbits == 8 {
                self.buf.push(self.cur);
                self.cur = 0;
                self.nbits = 0;
            }
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.nbits > 0 {
            self.buf.push(self.cur << (8 - self.nbits));
        }
        self.buf
    }
}

/// Write a valid `BLOCK_MAGIC` bit sequence at an arbitrary bit offset in a byte buffer.
fn plant_bits(buf: &mut [u8], bit_pos: usize, val: u64, nbits: usize) {
    for i in 0..nbits {
        let b = ((val >> (nbits - 1 - i)) & 1) as u8;
        let idx = (bit_pos + i) / 8;
        let shift = 7 - ((bit_pos + i) % 8);
        buf[idx] = (buf[idx] & !(1 << shift)) | (b << shift);
    }
}

/// Construct a valid bzip2 stream whose block payload embeds `n_false` exact `BLOCK_MAGIC`
/// occurrences (via a valid 2-group, 16-symbol uniform 4-bit Huffman code where 12 symbols
/// spell `0x314159265359` verbatim in the compressed bitstream!).
fn build_planted_false_magic_stream(n_false: usize) -> Vec<u8> {
    // Alphabet: 14 bytes in use (`0..14`), plus RUNA=0, RUNB=1, EOB=15 => alpha = 16!
    // Uniform 4-bit code: symbol s (0..15) has exact 4-bit codeword `s`!
    // Nibbles of BLOCK_MAGIC (0x314159265359) are:
    //   3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 9 -> NONE is 15 (EOB) and NONE is 0 (RUNA) or 1?
    // Wait: nibble `1` IS RUNB! That's 100% legal in bzip2! (RUNB adds 2 to the current run
    // of MTF[0], which is just a valid 2-byte run of byte 0!).
    // Each 12-nibble occurrence emits:
    //   sym 3 (1B), sym 1 (RUNB -> 2B), sym 4 (1B), sym 1 (RUNB -> 2B), sym 5,9,2,6,5,3,5,9 (8B)
    //   = 14 uncompressed bytes per false magic!
    // Add 3 random noise nibbles (e.g. 7, 8, 10) after each false magic so bit shifts vary AND
    // the bits following each false magic look like garbage!
    // Total symbols per false magic = 15 (12 magic + 3 noise) -> up to 1,000 false magics =
    // 15,000 symbols = ~17,000 uncompressed bytes, easily fitting inside one `BZh1` block!
    // Wait: we MUST also emit the exact block CRC! We can compute the exact uncompressed bytes
    // by first decoding our own block with CRC ignored, OR compute CRC directly!
    // Even cleaner: build the block with dummy CRC=0, decode once via `read_item` + MTF/BWT/RLE1
    // (or let `mibz2::decode` tell us `BlockCrc { stored: 0, computed }`!), then patch the exact
    // 32-bit block CRC and stream combined CRC! That guarantees 100% libbz2/Python bz2 validity!

    let mut bw = BitWriter::new();
    // Stream header: BZh9
    bw.put(u64::from(b'B'), 8);
    bw.put(u64::from(b'Z'), 8);
    bw.put(u64::from(b'h'), 8);
    bw.put(u64::from(b'9'), 8);
    // Block header
    bw.put(BLOCK_MAGIC, 48);
    let block_crc_bit = bw.buf.len() * 8 + bw.nbits as usize;
    bw.put(0, 32); // placeholder CRC
    bw.put(0, 1); // randomized = 0
    bw.put(0, 24); // orig_ptr = 0
    // in_use16: only group 0 active (bit 15 = 1), bytes 0..14 active (top 14 bits of 16)
    bw.put(0x8000, 16);
    bw.put(0xFFFC, 16); // 14 symbols in use => alpha = 16 (0=RUNA,1=RUNB,2..14=mtf,15=EOB)
    bw.put(2, 3); // n_groups = 2
    // Total symbols = n_false * 16 + 1 (EOB)
    let total_syms = n_false * 16 + 1;
    let n_sel = total_syms.div_ceil(50).max(1);
    bw.put(n_sel as u64, 15);
    // Selectors: all group 0 (`0` bit each)
    for _ in 0..n_sel {
        bw.put(0, 1);
    }
    // Code lengths for 2 groups: both uniform length 4 for all 16 symbols
    for _ in 0..2 {
        bw.put(4, 5); // initial len = 4
        for _ in 0..16 {
            bw.put(0, 1); // delta = 0
        }
    }
    // Payload: n_false occurrences of BLOCK_MAGIC (12 nibbles) + 4 varied filler nibbles
    let magic_nibbles: [u64; 12] = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 9];
    let mut rng: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..n_false {
        for &nib in &magic_nibbles {
            bw.put(nib, 4);
        }
        // 4 pseudo-random nibbles in 2..=14 (never EOB=15) so false header fails cleanly
        for _ in 0..4 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let nib = 2 + (rng % 13);
            bw.put(nib, 4);
        }
    }
    // EOB = 15
    bw.put(15, 4);
    // Stream END_MAGIC + placeholder combined CRC
    bw.put(0x1772_4538_5090, 48);
    let stream_crc_bit = bw.buf.len() * 8 + bw.nbits as usize;
    bw.put(0, 32);

    let mut data = bw.finish();
    // Discover exact computed CRC from mibz2::decode!
    let true_crc = match mibz2::decode(&data) {
        Ok(_) => 0u32,
        Err(Error {
            kind: ErrorKind::BlockCrc { computed, .. },
            ..
        }) => computed,
        Err(other) => panic!("unexpected error constructing planted stream: {other:?}"),
    };
    plant_bits(&mut data, block_crc_bit, u64::from(true_crc), 32);
    plant_bits(&mut data, stream_crc_bit, u64::from(true_crc), 32);
    // Self-check validity!
    mibz2::decode(&data).expect("planted false-magic stream must be 100% valid bzip2");
    data
}

/// Build a valid 0-byte bzip2 stream (`BZh<level>` + `END_MAGIC` + `0` CRC)
fn build_empty_valid_stream(level: u8) -> Vec<u8> {
    let mut bw = BitWriter::new();
    bw.put(u64::from(b'B'), 8);
    bw.put(u64::from(b'Z'), 8);
    bw.put(u64::from(b'h'), 8);
    bw.put(u64::from(b'0' + level), 8);
    bw.put(0x1772_4538_5090, 48);
    bw.put(0, 32);
    bw.finish()
}

fn cmd_discover(args: &[String]) {
    let path = &args[0];
    let repeats: usize = args[1].parse().unwrap();
    let finder = parse_finder(&args[2]);
    let threads: usize = args[3].parse().unwrap();
    let unit = fs::read(path).expect("read bz2");
    let data = concat_repeats(&unit, repeats);

    // Warmup
    let warm = find_all_magics(&data, finder, threads);

    let (e0, d0) = read_self_sched();
    let (u0, s0, mf0) = read_proc_ticks();
    let t0 = Instant::now();
    let cands = find_all_magics(&data, finder, threads);
    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    let (e1, d1) = read_self_sched();
    let (u1, s1, mf1) = read_proc_ticks();

    assert_eq!(warm, cands, "warmup/timed candidate mismatch");
    let mut h = 0u64;
    for &b in &cands {
        h = h.rotate_left(7) ^ b;
    }
    let gbps = (data.len() as f64) / (wall_ms * 1e6);
    println!(
        "finder={} threads={} bytes={} count={} hash={} wall_ms={:.3} sched_exec_ms={:.3} sched_delay_ms={:.3} ticks={} minflt={} gbps={:.2}",
        args[2],
        threads,
        data.len(),
        cands.len(),
        h,
        wall_ms,
        (e1.saturating_sub(e0)) as f64 / 1e6,
        (d1.saturating_sub(d0)) as f64 / 1e6,
        (u1 - u0) + (s1 - s0),
        mf1 - mf0,
        gbps,
    );
}

fn cmd_cert_bench(args: &[String]) {
    let path = &args[0];
    let n_false: usize = args[1].parse().unwrap();
    let data = fs::read(path).expect("read bz2");
    let real_cands = find_all_magics(&data, FinderKind::Avx2ThreeByte, 1);

    let t_real = Instant::now();
    let mut real_valid = 0usize;
    let mut real_rej = 0usize;
    for &bit in &real_cands {
        match certify_block_header(&data, bit) {
            CertVerdict::Valid { .. } => real_valid += 1,
            CertVerdict::Reject(_) => real_rej += 1,
        }
    }
    let real_ns = t_real.elapsed().as_nanos() as f64;

    // 10,000 random-payload planted BLOCK_MAGICs
    let mut rand_buf = vec![0u8; n_false * 256 + 64];
    let mut rng: u64 = 0xD1B5_4A32_D192_ED03;
    for b in &mut rand_buf {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        *b = rng as u8;
    }
    let mut false_bits = Vec::with_capacity(n_false);
    for i in 0..n_false {
        let bit_pos = i * 256 * 8 + (i % 8);
        plant_bits(&mut rand_buf, bit_pos, BLOCK_MAGIC, 48);
        false_bits.push(bit_pos as u64);
    }

    let t_false = Instant::now();
    let mut false_valid = 0usize;
    let mut rej_rand = 0usize;
    let mut rej_orig = 0usize;
    let mut rej_sym = 0usize;
    let mut rej_grp = 0usize;
    let mut rej_sel = 0usize;
    let mut rej_len = 0usize;
    let mut rej_kraft = 0usize;
    let mut rej_other = 0usize;
    for &bit in &false_bits {
        match certify_block_header(&rand_buf, bit) {
            CertVerdict::Valid { .. } => false_valid += 1,
            CertVerdict::Reject(r) => match r {
                RejectReason::Randomised => rej_rand += 1,
                RejectReason::OrigPtrAboveMax => rej_orig += 1,
                RejectReason::NoSymbols => rej_sym += 1,
                RejectReason::BadGroups => rej_grp += 1,
                RejectReason::BadSelectors | RejectReason::BadSelectorUnary => rej_sel += 1,
                RejectReason::BadCodeLength => rej_len += 1,
                RejectReason::KraftOversubscribed => rej_kraft += 1,
                _ => rej_other += 1,
            },
        }
    }
    let false_ns = t_false.elapsed().as_nanos() as f64;

    // Structured false magics: valid magic + randomized=0 + valid orig_ptr + valid in_use +
    // valid n_groups=4 + valid n_sel=20 + valid selectors=0, random delta lengths!
    let mut struct_streams = Vec::with_capacity(1000);
    for seed in 0..1000u64 {
        let mut bw = BitWriter::new();
        bw.put(BLOCK_MAGIC, 48);
        bw.put(0x1234_5678, 32); // crc
        bw.put(0, 1); // randomized = 0
        bw.put(1234, 24); // valid orig_ptr
        bw.put(0x8000, 16);
        bw.put(0xFFFF, 16); // 16 symbols in use => alpha = 18
        bw.put(4, 3); // n_groups = 4
        bw.put(20, 15); // n_sel = 20
        for _ in 0..20 {
            bw.put(0, 1); // valid selector 0
        }
        let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5_5A5A;
        for _ in 0..128 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            bw.put(s & 0xFF, 8);
        }
        struct_streams.push(bw.finish());
    }
    let t_struct = Instant::now();
    let mut struct_valid = 0usize;
    let mut struct_rej_len = 0usize;
    let mut struct_rej_kraft = 0usize;
    let mut struct_rej_other = 0usize;
    for buf in &struct_streams {
        match certify_block_header(buf, 0) {
            CertVerdict::Valid { .. } => struct_valid += 1,
            CertVerdict::Reject(RejectReason::BadCodeLength) => struct_rej_len += 1,
            CertVerdict::Reject(RejectReason::KraftOversubscribed) => struct_rej_kraft += 1,
            CertVerdict::Reject(_) => struct_rej_other += 1,
        }
    }
    let struct_ns = t_struct.elapsed().as_nanos() as f64;

    println!(
        "real_cands={} real_valid={} real_rej={} real_ns_per_cand={:.1}",
        real_cands.len(),
        real_valid,
        real_rej,
        real_ns / (real_cands.len().max(1) as f64)
    );
    println!(
        "false_cands={} false_valid={} false_reject_pct={:.4} false_ns_per_cand={:.1} rej_rand={} rej_orig={} rej_sym={} rej_grp={} rej_sel={} rej_len={} rej_kraft={} rej_other={}",
        n_false,
        false_valid,
        100.0 * ((n_false - false_valid) as f64) / (n_false as f64),
        false_ns / (n_false as f64),
        rej_rand,
        rej_orig,
        rej_sym,
        rej_grp,
        rej_sel,
        rej_len,
        rej_kraft,
        rej_other,
    );
    println!(
        "struct_cands=1000 struct_valid={} struct_rej_len={} struct_rej_kraft={} struct_rej_other={} struct_ns_per_cand={:.1}",
        struct_valid,
        struct_rej_len,
        struct_rej_kraft,
        struct_rej_other,
        struct_ns / 1000.0,
    );
}

fn cmd_verify(args: &[String]) {
    let bz2_path = &args[0];
    let raw_path = &args[1];
    let mode = args.get(2).map(|s| s.as_str()).unwrap_or("C");
    configure_mode(mode);

    let unit = fs::read(bz2_path).expect("read bz2");
    let raw = fs::read(raw_path).expect("read raw");
    let data_x4 = concat_repeats(&unit, 4);

    // 1. Exhaustive finder parity on synthetic bit alignments, 32B/64B/stripe seams, adjacent magics
    let mut syn = vec![0xAAu8; 600_000];
    let mut expected = Vec::new();
    // All 8 shifts at start (bit 0..7)
    for r in 0..8usize {
        let pos = r * 64 + r;
        plant_bits(&mut syn, pos, BLOCK_MAGIC, 48);
        expected.push(pos as u64);
    }
    // Adjacent back-to-back magics (48 bits apart!)
    plant_bits(&mut syn, 2000, BLOCK_MAGIC, 48);
    plant_bits(&mut syn, 2048, BLOCK_MAGIC, 48);
    expected.push(2000);
    expected.push(2048);
    // Straddling 32B, 64B, and 256 KiB stripe boundaries at all 8 shifts (non-overlapping!)
    for (idx, base_byte) in [4094usize, 8190, 16382, 262_141, 524_285].iter().enumerate() {
        let r = idx % 8;
        let pos = base_byte * 8 + r;
        plant_bits(&mut syn, pos, BLOCK_MAGIC, 48);
        expected.push(pos as u64);
    }
    for r in 0..8usize {
        let pos = (262_208 + r * 16) * 8 + r;
        plant_bits(&mut syn, pos, BLOCK_MAGIC, 48);
        expected.push(pos as u64);
    }
    // Exact final 6 bytes (r = 0)
    let end_pos = (syn.len() - 6) * 8;
    plant_bits(&mut syn, end_pos, BLOCK_MAGIC, 48);
    expected.push(end_pos as u64);
    expected.sort_unstable();
    expected.dedup();

    for f in [
        FinderKind::F4Bitset,
        FinderKind::F4M0M1Safe,
        FinderKind::Avx2TwoByte,
        FinderKind::Avx2ThreeByte,
    ] {
        for t in [1usize, 3] {
            let got = find_all_magics(&syn, f, t);
            assert_eq!(got, expected, "synthetic finder mismatch: {f:?} t={t}");
        }
    }

    // Exact finder parity on full wikidata x4
    let ref_cands = find_all_magics(&data_x4, FinderKind::F4Bitset, 1);
    for f in [
        FinderKind::F4M0M1Safe,
        FinderKind::Avx2TwoByte,
        FinderKind::Avx2ThreeByte,
    ] {
        for t in [1usize, 2, 4] {
            let got = find_all_magics(&data_x4, f, t);
            assert_eq!(got, ref_cands, "wikidata x4 finder mismatch: {f:?} t={t}");
        }
    }
    println!(
        "FINDER_PARITY=PASS synthetic={} wikidata_x4={}",
        expected.len(),
        ref_cands.len()
    );

    let data_x4_arc: Arc<[u8]> = Arc::from(data_x4.as_slice());
    // 2. Full x4 byte-for-byte parity vs raw
    let mut expected_fold_s = StreamFold::new();
    for _ in 0..4 {
        expected_fold_s.update(&raw);
    }
    let expected_fold = expected_fold_s.finish();
    let expected_bytes = (raw.len() * 4) as u64;
    for arch in [
        "bz",
        "pool",
        "simd_pool_2b",
        "simd_pool_3b",
        "stripe_cert_2b",
        "stripe_cert_3b",
    ] {
        for w in [1usize, 3] {
            let (bytes, fold, st) = run_arch(arch, &data_x4_arc, w, 2, 256)
                .unwrap_or_else(|e| panic!("verify x4 failed on {arch} w={w}: {e:?}"));
            assert_eq!(bytes, expected_bytes, "{arch} w={w} byte count mismatch");
            assert_eq!(fold, expected_fold, "{arch} w={w} fold mismatch");
            if arch.starts_with("simd_pool") || arch.starts_with("stripe_cert") {
                assert_eq!(st.blocks_fast_path, 1724, "{arch} w={w} fast path count");
                assert_eq!(st.blocks_reconciled_level, 0);
                assert_eq!(st.blocks_reconciled_gap, 0);
            }
        }
    }
    println!(
        "WIKIDATA_X4_PARITY=PASS mode={} bytes={} fold={}",
        mode, expected_bytes, expected_fold
    );

    // 3. Adversarial valid streams: planted 100 & 1000 false magics, empty valid stream,
    // concatenated multi-level stream with planted block + wikidata!
    let planted_100 = build_planted_false_magic_stream(100);
    let planted_1000 = build_planted_false_magic_stream(1000);
    let empty_valid = build_empty_valid_stream(1);
    let mut multi = Vec::new();
    multi.extend_from_slice(&empty_valid);
    multi.extend_from_slice(&planted_100);
    multi.extend_from_slice(&unit[..unit.len()]);
    multi.extend_from_slice(&build_empty_valid_stream(5));
    multi.extend_from_slice(&planted_1000);

    for (name, stream) in [
        ("planted_100", &planted_100),
        ("planted_1000", &planted_1000),
        ("empty_valid", &empty_valid),
        ("multi_level_planted", &multi),
    ] {
        let ref_out = mibz2::decode(stream).expect("ref decode");
        let mut ref_fold_s = StreamFold::new();
        ref_fold_s.update(&ref_out);
        let ref_fold = ref_fold_s.finish();
        let stream_arc: Arc<[u8]> = Arc::from(stream.as_slice());
        for arch in ["pool", "simd_pool_3b", "stripe_cert_3b"] {
            let (b, f, st) = run_arch(arch, &stream_arc, 3, 2, 64)
                .unwrap_or_else(|e| panic!("adversarial {name} failed on {arch}: {e:?}"));
            assert_eq!(b, ref_out.len() as u64, "{name} {arch} len mismatch");
            assert_eq!(f, ref_fold, "{name} {arch} fold mismatch");
            if name == "planted_1000" && arch == "stripe_cert_3b" {
                println!(
                    "PLANTED_1000_CERT raw={} cert={} rej={} fast={} rec_gap={}",
                    st.candidates_raw,
                    st.candidates_certified,
                    st.candidates_rejected,
                    st.blocks_fast_path,
                    st.blocks_reconciled_gap
                );
                assert!(
                    st.candidates_rejected >= 990,
                    "expected >=990 false magics rejected by header cert, got {}",
                    st.candidates_rejected
                );
            }
        }
    }
    println!("ADVERSARIAL_VALID_PARITY=PASS");

    // 4. Malformed stream error-for-error parity against mibz2::decode
    let mut bad_cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("not_bz2", b"hello world".to_vec()),
        ("bad_level", b"BZh0".to_vec()),
        ("truncated_hdr", b"BZh".to_vec()),
    ];
    // 9 truncation cuts of unit
    for &cut in &[5usize, 10, 14, 32, 100, 1000, 50_000, 500_000, unit.len() - 1] {
        bad_cases.push(("trunc", unit[..cut].to_vec()));
    }
    // Trailing garbage after valid stream
    let mut trailing = unit.clone();
    trailing.extend_from_slice(b"JUNK");
    bad_cases.push(("trailing_garbage", trailing));
    // Corrupted block CRC (flip bit inside first block's stored CRC at byte 10)
    let mut bad_blk_crc = unit.clone();
    bad_blk_crc[10] ^= 0xFF;
    bad_cases.push(("bad_block_crc", bad_blk_crc));
    // Corrupted stream combined CRC (flip last byte)
    let mut bad_stream_crc = unit.clone();
    let last = bad_stream_crc.len() - 1;
    bad_stream_crc[last] ^= 0x01;
    bad_cases.push(("bad_stream_crc", bad_stream_crc));
    // Randomized bit set (bit 48+32 = bit 80 after BZh9 = byte 14 bit 7)
    let mut bad_rand = unit.clone();
    bad_rand[14] ^= 0x80;
    bad_cases.push(("randomised", bad_rand));
    // Bad block magic
    let mut bad_magic = unit.clone();
    bad_magic[5] ^= 0xFF;
    bad_cases.push(("bad_magic", bad_magic));
    // Late corrupt block CRC in x2 stream
    let mut late_bad = concat_repeats(&unit, 2);
    let pos = unit.len() + 10;
    late_bad[pos] ^= 0x55;
    bad_cases.push(("late_bad_block_crc", late_bad));

    for (idx, (name, bytes)) in bad_cases.iter().enumerate() {
        let ref_err = mibz2::decode(bytes).expect_err(&format!("case {idx} ({name}) must fail"));
        let bytes_arc: Arc<[u8]> = Arc::from(bytes.as_slice());
        for arch in ["simd_pool_3b", "stripe_cert_3b"] {
            let got_err = run_arch(arch, &bytes_arc, 3, 2, 256)
                .expect_err(&format!("case {idx} ({name}) on {arch} must fail"));
            assert_eq!(
                got_err.kind, ref_err.kind,
                "error kind mismatch on case {idx} ({name}) arch={arch}: got={got_err:?} ref={ref_err:?}"
            );
            assert_eq!(
                got_err.block, ref_err.block,
                "error block mismatch on case {idx} ({name}) arch={arch}: got={got_err:?} ref={ref_err:?}"
            );
            assert_eq!(
                got_err.bit, ref_err.bit,
                "error bit mismatch on case {idx} ({name}) arch={arch}: got={got_err:?} ref={ref_err:?}"
            );
        }
    }
    println!("MALFORMED_PARITY=PASS cases={}", bad_cases.len());
}

fn cmd_run(args: &[String]) {
    let mode = &args[0];
    let arch = &args[1];
    let workers: usize = args[2].parse().unwrap();
    let slots_mult: usize = args[3].parse().unwrap();
    let stripe_kb: usize = args[4].parse().unwrap();
    let path = &args[5];
    let repeats: usize = args[6].parse().unwrap();

    configure_mode(mode);
    let unit = fs::read(path).expect("read bz2");
    let data: Arc<[u8]> = Arc::from(concat_repeats(&unit, repeats));

    // Warmup
    let (w_bytes, w_fold, _) = run_arch(arch, &data, workers, slots_mult, stripe_kb)
        .expect("warmup decode failed");

    let (e0, d0) = read_self_sched();
    let (u0, s0, mf0) = read_proc_ticks();
    let t0 = Instant::now();
    let (bytes, fold, st) =
        run_arch(arch, &data, workers, slots_mult, stripe_kb).expect("timed decode failed");
    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    let (e1, d1) = read_self_sched();
    let (u1, s1, mf1) = read_proc_ticks();
    let hwm_kib = read_vm_hwm_kib();

    assert_eq!(bytes, w_bytes, "bytes mismatch warmup vs timed");
    assert_eq!(fold, w_fold, "fold mismatch warmup vs timed");

    println!(
        "mode={} arch={} workers={} slots_mult={} stripe_kb={} wall_ms={:.3} sched_exec_ms={:.3} sched_delay_ms={:.3} utime={} stime={} minflt={} hwm_kib={} bytes={} fold={} first_block_us={} disc_ms={:.3} cert_ms={:.3} cands_raw={} cands_cert={} cands_rej={} fast={} rec_lvl={} rec_gap={} w_exec_ms={:.3} w_delay_ms={:.3} w_wait_ms={:.3} w_scan_ms={:.3} w_dec_ms={:.3} w_nvcsw={} w_nivcsw={} peak_inflight={} stripes={}",
        mode,
        arch,
        workers,
        slots_mult,
        stripe_kb,
        wall_ms,
        (e1.saturating_sub(e0)) as f64 / 1e6,
        (d1.saturating_sub(d0)) as f64 / 1e6,
        u1 - u0,
        s1 - s0,
        mf1 - mf0,
        hwm_kib,
        bytes,
        fold,
        st.first_block_us,
        st.discovery_ns as f64 / 1e6,
        st.cert_ns as f64 / 1e6,
        st.candidates_raw,
        st.candidates_certified,
        st.candidates_rejected,
        st.blocks_fast_path,
        st.blocks_reconciled_level,
        st.blocks_reconciled_gap,
        st.worker_exec_ns as f64 / 1e6,
        st.worker_run_delay_ns as f64 / 1e6,
        st.worker_wait_ns as f64 / 1e6,
        st.worker_scan_ns as f64 / 1e6,
        st.worker_decode_ns as f64 / 1e6,
        st.worker_nvcsw,
        st.worker_nivcsw,
        st.peak_in_flight,
        st.stripes_discovered,
    );
}

fn cmd_adversarial(args: &[String]) {
    let mode = &args[0];
    let arch = &args[1];
    let workers: usize = args[2].parse().unwrap();
    let case = &args[3];
    let path = &args[4];

    configure_mode(mode);
    let unit = fs::read(path).expect("read bz2");

    let (data_vec, expect_err) = match case.as_str() {
        "planted_1000" => {
            let p = build_planted_false_magic_stream(1000);
            let mut v = Vec::with_capacity(p.len() * 4 + unit.len());
            v.extend_from_slice(&p);
            v.extend_from_slice(&unit);
            v.extend_from_slice(&p);
            v.extend_from_slice(&p);
            v.extend_from_slice(&p);
            (v, false)
        }
        "late_trailing_err" => {
            let mut v = concat_repeats(&unit, 2);
            v.extend_from_slice(b"TAIL");
            (v, true)
        }
        "level_shift" => {
            let p1 = build_empty_valid_stream(1);
            let p5 = build_empty_valid_stream(5);
            let mut v = Vec::new();
            v.extend_from_slice(&p1);
            v.extend_from_slice(&unit);
            v.extend_from_slice(&p5);
            v.extend_from_slice(&unit);
            (v, false)
        }
        _ => panic!("unknown adversarial case: {case}"),
    };
    let data: Arc<[u8]> = Arc::from(data_vec);

    // Warmup
    let warm_res = run_arch(arch, &data, workers, 2, 256);
    assert_eq!(warm_res.is_err(), expect_err);

    let (e0, _) = read_self_sched();
    let (u0, s0, mf0) = read_proc_ticks();
    let t0 = Instant::now();
    let res = run_arch(arch, &data, workers, 2, 256);
    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    let (e1, _) = read_self_sched();
    let (u1, s1, mf1) = read_proc_ticks();
    let hwm_kib = read_vm_hwm_kib();

    assert_eq!(res.is_err(), expect_err);
    let st = res.map(|(_, _, s)| s).unwrap_or_default();
    println!(
        "case={} mode={} arch={} workers={} wall_ms={:.3} sched_exec_ms={:.3} ticks={} minflt={} hwm_kib={} cands_raw={} cands_cert={} cands_rej={} fast={} rec_lvl={} rec_gap={}",
        case,
        mode,
        arch,
        workers,
        wall_ms,
        (e1.saturating_sub(e0)) as f64 / 1e6,
        (u1 - u0) + (s1 - s0),
        mf1 - mf0,
        hwm_kib,
        st.candidates_raw,
        st.candidates_certified,
        st.candidates_rejected,
        st.blocks_fast_path,
        st.blocks_reconciled_level,
        st.blocks_reconciled_gap,
    );
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: driver <discover|cert-bench|verify|run|adversarial> ...");
        std::process::exit(2);
    }
    match args[0].as_str() {
        "discover" => cmd_discover(&args[1..]),
        "cert-bench" => cmd_cert_bench(&args[1..]),
        "verify" => cmd_verify(&args[1..]),
        "run" => cmd_run(&args[1..]),
        "adversarial" => cmd_adversarial(&args[1..]),
        other => panic!("unknown subcommand: {other}"),
    }
}
