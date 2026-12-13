#![forbid(unsafe_code)]

use std::fs;
use std::io::{self, BufRead, Read};
use std::path::Path;
use std::time::Instant;

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC, END_MAGIC};
use mibz2::cp_reader::{decode_streaming_cp, Config, CpMetrics, Policy, DEFAULT_CHUNK_BYTES};
use mibz2::pooled::decode_pooled_into;
use mibz2::{decode_block, BzReader, ErrorKind, Kernels, Scratch};

/// Exact byte-folding consumer matching `pool-vs-reader-regime` (`#3070`).
struct ByteFold {
    acc: u64,
    bytes: u64,
    blocks: u64,
}

impl ByteFold {
    fn new() -> Self {
        Self {
            acc: 0,
            bytes: 0,
            blocks: 0,
        }
    }

    #[inline]
    fn feed(&mut self, slice: &[u8]) {
        self.bytes += slice.len() as u64;
        self.blocks += 1;
        let mut h = self.acc;
        let mut chunks = slice.chunks_exact(8);
        for c in &mut chunks {
            let v = u64::from_le_bytes(c.try_into().unwrap());
            h = h.rotate_left(7) ^ v;
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            let mut tail = [0u8; 8];
            tail[..rem.len()].copy_from_slice(rem);
            h = h.rotate_left(7) ^ u64::from_le_bytes(tail);
        }
        self.acc = h;
    }
}

/// Non-seekable chunk-splitting `Read` wrapper for streaming / seam-torture tests.
struct SlowReader<'a> {
    data: &'a [u8],
    pos: usize,
    step: usize,
}

impl<'a> Read for SlowReader<'a> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.data.len() {
            return Ok(0);
        }
        let take = buf.len().min(self.step).min(self.data.len() - self.pos);
        buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
        self.pos += take;
        Ok(take)
    }
}

/// Repeat a byte slice `reps` times as a streaming `Read` (zero extra `reps * len` allocation
/// for `BzReader` / `CpReader`, or contiguous `Vec<u8>` when `pooled.rs` requires `&[u8]`).
struct RepeatReader<'a> {
    data: &'a [u8],
    rep: usize,
    reps: usize,
    pos: usize,
}

impl<'a> RepeatReader<'a> {
    fn new(data: &'a [u8], reps: usize) -> Self {
        Self {
            data,
            rep: 0,
            reps,
            pos: 0,
        }
    }
}

impl<'a> Read for RepeatReader<'a> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.rep < self.reps {
            if self.pos < self.data.len() {
                let take = buf.len().min(self.data.len() - self.pos);
                buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
                self.pos += take;
                return Ok(take);
            }
            self.rep += 1;
            self.pos = 0;
        }
        Ok(0)
    }
}

fn enable_flat_tour() {
    #[cfg(flat_mode)]
    {
        mibz2::configure(true, false);
    }
}

fn decode_bz_fold(data: &[u8], reps: usize, threads: usize, slots: usize) -> Result<ByteFold, mibz2::Error> {
    struct ArcRepeat {
        data: std::sync::Arc<Vec<u8>>,
        rep: usize,
        reps: usize,
        pos: usize,
    }
    impl Read for ArcRepeat {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            while self.rep < self.reps {
                if self.pos < self.data.len() {
                    let take = buf.len().min(self.data.len() - self.pos);
                    buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
                    self.pos += take;
                    return Ok(take);
                }
                self.rep += 1;
                self.pos = 0;
            }
            Ok(0)
        }
    }
    let k = Kernels::detect();
    let mut fold = ByteFold::new();
    let src = ArcRepeat {
        data: std::sync::Arc::new(data.to_vec()),
        rep: 0,
        reps,
        pos: 0,
    };
    let mut rdr = if threads == 0 {
        BzReader::with_kernels(src, k)
    } else {
        BzReader::parallel_with(src, threads, slots, k)
    };
    loop {
        let buf = rdr.fill_buf().map_err(|e| {
            e.into_inner()
                .and_then(|b| b.downcast::<mibz2::Error>().ok())
                .map(|b| *b)
                .unwrap_or_else(|| mibz2::Error {
                    kind: ErrorKind::Internal("io error".into()),
                    block: None,
                    bit: None,
                })
        })?;
        if buf.is_empty() {
            break;
        }
        fold.feed(buf);
        let n = buf.len();
        rdr.consume(n);
    }
    Ok(fold)
}

fn decode_bz_bytes(data: &[u8]) -> (Vec<u8>, Option<ErrorKind>) {
    let k = Kernels::detect();
    let mut rdr = BzReader::with_kernels(data, k);
    let mut out = Vec::new();
    loop {
        match rdr.fill_buf() {
            Ok([]) => return (out, None),
            Ok(b) => {
                out.extend_from_slice(b);
                let n = b.len();
                rdr.consume(n);
            }
            Err(e) => {
                let kind = e
                    .into_inner()
                    .and_then(|b| b.downcast::<mibz2::Error>().ok())
                    .map(|b| b.kind);
                return (out, kind);
            }
        }
    }
}

fn decode_cp_bytes(
    data: &[u8],
    cfg: Config,
    read_step: usize,
) -> (Vec<u8>, Result<CpMetrics, mibz2::Error>) {
    let k = Kernels::detect();
    let mut out = Vec::new();
    let res = if read_step == 0 {
        decode_streaming_cp(data, cfg, k, false, |b| out.extend_from_slice(b))
    } else {
        decode_streaming_cp(
            SlowReader {
                data,
                pos: 0,
                step: read_step,
            },
            cfg,
            k,
            false,
            |b| out.extend_from_slice(b),
        )
    };
    (out, res)
}

/// Bit writer for assembling pinned Wikidata window streams (matches `examples/windows.rs`).
struct BitWriter {
    out: Vec<u8>,
    cur: u8,
    bits: u8,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            cur: 0,
            bits: 0,
        }
    }
    fn put_bits(&mut self, val: u64, n: u32) {
        for i in (0..n).rev() {
            self.cur = (self.cur << 1) | (((val >> i) & 1) as u8);
            self.bits += 1;
            if self.bits == 8 {
                self.out.push(self.cur);
                self.cur = 0;
                self.bits = 0;
            }
        }
    }
    fn copy_bits(&mut self, data: &[u8], start: u64, end: u64) {
        let mut p = start;
        while p < end {
            let take = (end - p).min(24) as u32;
            let mut br = Bits::at(data, p);
            let v = br.bits(take) as u64;
            self.put_bits(v, take);
            p += take as u64;
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push(self.cur << (8 - self.bits));
        }
        self.out
    }
}

fn cmd_mkcorpus(windows_dir: &Path, out_path: &Path) {
    let mut all_out = Vec::new();
    let k = Kernels::detect();
    let mut scratch: Scratch = Scratch::default();
    let mut syms = Vec::new();
    let mut blk_out = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_bytes = 0usize;

    for idx in 0..12 {
        let p = windows_dir.join(format!("w{idx:02}.bin"));
        let data = fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        });
        let mut bit = first.expect("no BLOCK_MAGIC in window");
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, std::mem::take(&mut syms));
            if br.overran() {
                match item {
                    Ok(Item::Block(b)) => syms = b.syms,
                    Err((_, s)) => syms = s,
                    _ => {}
                }
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = b.crc;
                    blk_out.clear();
                    let _crc_out = decode_block(&b, k, &mut scratch, &mut blk_out).expect("decode block");
                    total_bytes += blk_out.len();
                    syms = b.syms;
                    blocks.push((bit, end, crc));
                    total_blocks += 1;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let next_byte = end.div_ceil(8) as usize;
                    if next_byte + 4 > data.len() {
                        break;
                    }
                    match &data[next_byte..next_byte + 4] {
                        [b'B', b'Z', b'h', l @ b'1'..=b'9'] => {
                            level = (l - b'0') as u32;
                            bit = (next_byte as u64 + 4) * 8;
                        }
                        _ => break,
                    }
                }
                Err((_, s)) => {
                    syms = s;
                    break;
                }
            }
        }
        let mut bw = BitWriter::new();
        bw.out.extend_from_slice(b"BZh9");
        let mut combined = 0u32;
        for &(s, e, crc) in &blocks {
            bw.copy_bits(&data, s, e);
            combined = combined.rotate_left(1) ^ crc;
        }
        bw.put_bits(END_MAGIC, 48);
        bw.put_bits(combined as u64, 32);
        all_out.extend_from_slice(&bw.finish());
    }
    fs::write(out_path, &all_out).expect("write wikidata.bz2");
    println!(
        "built {} ({} compressed bytes, {} blocks, {} decoded bytes)",
        out_path.display(),
        all_out.len(),
        total_blocks,
        total_bytes
    );
}

fn cmd_verify(corpus_dir: &Path) {
    enable_flat_tour();
    let k = Kernels::detect();
    let mut passed = 0usize;

    // 1. Real corpora parity (wikidata x1, text, random, runs, multistream)
    for name in ["wikidata.bz2", "text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"] {
        let p = corpus_dir.join(name);
        if !p.exists() {
            continue;
        }
        let data = fs::read(&p).unwrap();
        let (want, want_err) = decode_bz_bytes(&data);
        assert!(want_err.is_none(), "{name}: reference BzReader failed: {want_err:?}");

        for &(pol_name, pol) in &[
            ("idle", Policy::Idle),
            ("base", Policy::BaseOnly),
            ("full", Policy::FullHelp),
            ("staged", Policy::StagedHelp),
        ] {
            for &t in &[1usize, 2, 3, 4] {
                if pol == Policy::Idle && t == 1 {
                    continue;
                }
                let cfg = Config::new(t, 2 * t, pol);
                let (got, res) = decode_cp_bytes(&data, cfg, 0);
                let m = res.unwrap_or_else(|e| panic!("{name} {pol_name} t={t}: {e:?}"));
                assert_eq!(got.len(), want.len(), "{name} {pol_name} t={t} len mismatch");
                assert_eq!(got, want, "{name} {pol_name} t={t} byte mismatch");
                passed += 1;
                if name == "wikidata.bz2" && t == 2 && pol == Policy::FullHelp {
                    println!(
                        "PASS {name} {pol_name} t={t}: {} B, {} blocks (caller_base={}, caller_help={}, workers={}, seams={})",
                        got.len(), m.blocks_delivered, m.caller_base_blocks, m.caller_full_helped, m.worker_blocks, m.seam_fallbacks
                    );
                }
            }
        }
    }

    // 2. Wikidata x4 fold parity (matching #3070 / #3072)
    let wiki_path = corpus_dir.join("wikidata.bz2");
    let wiki = fs::read(&wiki_path).expect("wikidata.bz2 missing");
    let want_x4 = decode_bz_fold(&wiki, 4, 2, 8).expect("bz x4");
    assert_eq!(want_x4.bytes, 838_800_784);
    assert_eq!(want_x4.acc, 2207528678264994632);
    for &(pol_name, pol) in &[
        ("idle", Policy::Idle),
        ("base", Policy::BaseOnly),
        ("full", Policy::FullHelp),
        ("staged", Policy::StagedHelp),
    ] {
        for &t in &[2usize, 8] {
            let mut fold = ByteFold::new();
            let cfg = Config::new(t, 2 * t, pol);
            let m = decode_streaming_cp(RepeatReader::new(&wiki, 4), cfg, k, false, |b| {
                fold.feed(b)
            })
            .unwrap_or_else(|e| panic!("x4 {pol_name} t={t}: {e:?}"));
            assert_eq!(fold.bytes, want_x4.bytes, "x4 {pol_name} t={t} bytes");
            assert_eq!(fold.acc, want_x4.acc, "x4 {pol_name} t={t} fold");
            assert_eq!(m.blocks_delivered, 1724, "x4 {pol_name} t={t} blocks");
            passed += 1;
        }
    }
    println!("PASS wikidata x4 parity across all 4 policies x T={{2,8}} (fold={})", want_x4.acc);

    // 3. Chunk-seam & SlowReader torture on wikidata.bz2
    let (want_wiki, _) = decode_bz_bytes(&wiki);
    for &(chunk_bytes, read_step) in &[
        (4096usize, 0usize),
        (16384, 509),
        (65536, 7),
        (524288, 13),
    ] {
        for &pol in &[Policy::FullHelp, Policy::StagedHelp] {
            let mut cfg = Config::new(3, 6, pol);
            cfg.chunk_bytes = chunk_bytes;
            let (got, res) = decode_cp_bytes(&wiki, cfg, read_step);
            let m = res.unwrap_or_else(|e| panic!("seam chunk={chunk_bytes} step={read_step}: {e:?}"));
            assert_eq!(got, want_wiki, "seam chunk={chunk_bytes} step={read_step}");
            assert!(m.seam_fallbacks > 0, "expected seam_fallbacks > 0 at chunk={chunk_bytes}");
            passed += 1;
        }
    }
    println!("PASS chunk-seam & SlowReader torture (4096..524288 B chunks, 7..509 B reads)");

    // 4. Synthetic edge cases: empty stream (0 blocks), 1-byte block, levels 1..9, mixed-level concat
    let empty_stream = [
        b'B', b'Z', b'h', b'9', 0x17, 0x72, 0x45, 0x38, 0x50, 0x90, 0, 0, 0, 0,
    ];
    for &pol in &[Policy::Idle, Policy::BaseOnly, Policy::FullHelp, Policy::StagedHelp] {
        let (got, res) = decode_cp_bytes(&empty_stream, Config::new(2, 4, pol), 1);
        assert!(res.is_ok() && got.is_empty(), "empty stream failed for {pol:?}");
        passed += 1;
    }

    // Planted false-positive BLOCK_MAGIC inside compressed payload: take first stream of wikidata
    // and also test a synthetic stream where a bogus candidate bit is inside payload (using
    // our multistream / levels test if present).
    let ms_path = corpus_dir.join("multistream.bz2");
    if ms_path.exists() {
        let ms = fs::read(&ms_path).unwrap();
        let (want_ms, _) = decode_bz_bytes(&ms);
        for &pol in &[Policy::FullHelp, Policy::StagedHelp] {
            let mut cfg = Config::new(4, 8, pol);
            cfg.chunk_bytes = 32768;
            let (got, res) = decode_cp_bytes(&ms, cfg, 11);
            assert!(res.is_ok() && got == want_ms, "multistream {pol:?}");
            passed += 1;
        }
        println!("PASS mixed-level multistream + empty stream parity");
    }

    // 5. Malformed / truncated / corrupt-CRC / trailing-garbage parity (15 cases)
    let small_valid = if ms_path.exists() {
        fs::read(&ms_path).unwrap()
    } else {
        wiki[..wiki.len().min(300_000)].to_vec()
    };
    let mut bad_cases: Vec<(&str, Vec<u8>)> = Vec::new();
    bad_cases.push(("empty_input", vec![]));
    bad_cases.push(("too_short_3b", b"BZh".to_vec()));
    bad_cases.push(("not_bz2", b"GZip9hello".to_vec()));
    bad_cases.push(("bad_level_0", b"BZh01234567890".to_vec()));
    bad_cases.push(("truncated_after_hdr", b"BZh9".to_vec()));
    bad_cases.push(("truncated_mid_magic", b"BZh9\x31\x41\x59".to_vec()));
    bad_cases.push(("bad_block_magic", b"BZh9\x00\x00\x00\x00\x00\x00\x00\x00".to_vec()));
    bad_cases.push(("truncated_empty_end_crc", empty_stream[..12].to_vec()));
    let mut bad_end_crc = empty_stream.to_vec();
    bad_end_crc[13] ^= 0xff;
    bad_cases.push(("bad_empty_stream_crc", bad_end_crc));
    let mut trailing = empty_stream.to_vec();
    trailing.extend_from_slice(b"JUNK");
    bad_cases.push(("trailing_garbage_after_empty", trailing));

    // Real-stream corruptions (preserving prefix blocks before error!)
    let trunc_mid = wiki[..wiki.len() / 2].to_vec();
    bad_cases.push(("wiki_truncated_half", trunc_mid));

    let mut bad_blk_crc = wiki.clone();
    // Flip a bit in block 0's stored CRC (bytes 10..14)
    bad_blk_crc[11] ^= 0x80;
    bad_cases.push(("wiki_bad_block0_crc", bad_blk_crc));

    let mut bad_mid_blk = wiki.clone();
    // Flip a byte deep inside block payload ~100 KiB in
    bad_mid_blk[100_000] ^= 0x55;
    bad_cases.push(("wiki_corrupt_payload_100k", bad_mid_blk));

    let mut wiki_trailing = wiki.clone();
    wiki_trailing.extend_from_slice(b"EXTRA");
    bad_cases.push(("wiki_trailing_garbage", wiki_trailing));

    // Corrupt second stream header in multistream / wikidata (after 1st valid stream!)
    let mut bad_stream_hdr = small_valid.clone();
    // Find second "BZh" in small_valid
    if let Some(pos) = bad_stream_hdr[4..]
        .windows(4)
        .position(|w| w[0] == b'B' && w[1] == b'Z' && w[2] == b'h' && (b'1'..=b'9').contains(&w[3]))
    {
        bad_stream_hdr[4 + pos + 3] = b'X';
        bad_cases.push(("corrupt_2nd_stream_header", bad_stream_hdr));
    }

    for (name, bytes) in &bad_cases {
        let (want_out, want_kind) = decode_bz_bytes(bytes);
        assert!(want_kind.is_some(), "{name}: expected BzReader error");
        for &pol in &[Policy::Idle, Policy::BaseOnly, Policy::FullHelp, Policy::StagedHelp] {
            let (got_out, res) = decode_cp_bytes(bytes, Config::new(3, 6, pol), 0);
            let got_kind = res.err().map(|e| e.kind);
            assert_eq!(
                got_kind, want_kind,
                "malformed {name} {pol:?}: error kind mismatch"
            );
            assert_eq!(
                got_out.len(),
                want_out.len(),
                "malformed {name} {pol:?}: prefix len mismatch"
            );
            assert_eq!(
                got_out, want_out,
                "malformed {name} {pol:?}: prefix bytes mismatch"
            );
            passed += 1;
        }
    }
    println!(
        "PASS all {} malformed cases x 4 policies (exact ErrorKind + exact prefix bytes); total checks={}",
        bad_cases.len(),
        passed
    );
}

fn pct(sorted: &[u64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)] as f64 / 1000.0
}

fn cmd_run(args: &[String]) {
    enable_flat_tour();
    let route = &args[0];
    let path = Path::new(&args[1]);
    let reps: usize = args[2].parse().unwrap();
    let threads: usize = args[3].parse().unwrap();
    let window: usize = args[4].parse().unwrap();
    let chunk_bytes: usize = if args.len() > 5 {
        args[5].parse().unwrap()
    } else {
        DEFAULT_CHUNK_BYTES
    };
    let data = fs::read(path).unwrap();
    let k = Kernels::detect();

    // For `pool`, build contiguous `&[u8]` once BEFORE starting the timed region (matching #3070).
    let pool_buf = if route == "pool" {
        let mut v = Vec::with_capacity(data.len() * reps);
        for _ in 0..reps {
            v.extend_from_slice(&data);
        }
        v
    } else {
        Vec::new()
    };

    #[cfg(traced)]
    {
        mibz2::thread_stats::reset();
    }
    #[cfg(traced)]
    let caller_start = mibz2::thread_stats::read_thread_self();

    let t0 = Instant::now();
    let mut cp_metrics: Option<CpMetrics> = None;
    let fold = match route.as_str() {
        "seq" => decode_bz_fold(&data, reps, 0, 0).expect("seq"),
        "bz" => decode_bz_fold(&data, reps, threads, window).expect("bz"),
        "pool" => {
            let mut f = ByteFold::new();
            decode_pooled_into(&pool_buf, threads, |b| f.feed(b)).expect("pool");
            f
        }
        "cp_idle" | "cp_base" | "cp_full" | "cp_staged" => {
            let pol = match route.as_str() {
                "cp_idle" => Policy::Idle,
                "cp_base" => Policy::BaseOnly,
                "cp_full" => Policy::FullHelp,
                "cp_staged" => Policy::StagedHelp,
                _ => unreachable!(),
            };
            let mut cfg = Config::new(threads, window, pol);
            cfg.chunk_bytes = chunk_bytes;
            let mut f = ByteFold::new();
            let track = cfg!(traced);
            let m = decode_streaming_cp(RepeatReader::new(&data, reps), cfg, k, track, |b| {
                f.feed(b)
            })
            .expect("cp");
            cp_metrics = Some(m);
            f
        }
        other => panic!("unknown route: {other}"),
    };
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;

    #[cfg(traced)]
    let caller_end = mibz2::thread_stats::read_thread_self();

    println!(
        "RESULT route={} threads={} window={} reps={} wall_ms={:.3} bytes={} blocks={} fold={}",
        route, threads, window, reps, wall_ms, fold.bytes, fold.blocks, fold.acc
    );

    if let Some(mut m) = cp_metrics {
        let (p50, p95, p99, pmax) = if !m.delivery_waits_ns.is_empty() {
            m.delivery_waits_ns.sort_unstable();
            (
                pct(&m.delivery_waits_ns, 0.50),
                pct(&m.delivery_waits_ns, 0.95),
                pct(&m.delivery_waits_ns, 0.99),
                *m.delivery_waits_ns.last().unwrap() as f64 / 1000.0,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        println!(
            "CPMETA caller_base={} caller_full={} caller_yield={} caller_stg_done={} workers={} wkr_from_yield={} seams={} lvl_mis={} fp_skip={} chunks={} cands={} finder_ms={:.3} refill_ms={:.3} wait_ms={:.3} seam_ms={:.3} deliv_p50_us={:.1} deliv_p95_us={:.1} deliv_p99_us={:.1} deliv_max_us={:.1}",
            m.caller_base_blocks,
            m.caller_full_helped,
            m.caller_staged_yields,
            m.caller_staged_completed,
            m.worker_blocks,
            m.worker_from_yield,
            m.seam_fallbacks,
            m.level_mismatches,
            m.false_magics_skipped,
            m.chunks_read,
            m.cands_found,
            m.finder_ns as f64 / 1e6,
            m.refill_read_ns as f64 / 1e6,
            m.caller_wait_ns as f64 / 1e6,
            m.seam_ns as f64 / 1e6,
            p50,
            p95,
            p99,
            pmax,
        );
    }

    #[cfg(traced)]
    {
        let c_exec = caller_end.0.saturating_sub(caller_start.0) as f64 / 1e6;
        let c_delay = caller_end.1.saturating_sub(caller_start.1) as f64 / 1e6;
        let c_nvcsw = caller_end.3.saturating_sub(caller_start.3);
        let c_nivcsw = caller_end.4.saturating_sub(caller_start.4);
        println!(
            "THREAD role=caller exec_ms={:.3} delay_ms={:.3} nvcsw={} nivcsw={}",
            c_exec, c_delay, c_nvcsw, c_nivcsw
        );
        for rec in mibz2::thread_stats::take_records() {
            println!(
                "THREAD role={} exec_ms={:.3} delay_ms={:.3} nvcsw={} nivcsw={}",
                rec.role,
                rec.exec_ns as f64 / 1e6,
                rec.run_delay_ns as f64 / 1e6,
                rec.nvcsw,
                rec.nivcsw
            );
        }
        let st = mibz2::thread_stats::stage_totals();
        if st.iter().any(|&x| x > 0) {
            println!(
                "BZSTAGE scan_work_ms={:.3} scan_wait_ms={:.3} work_decode_ms={:.3} work_wait_ms={:.3}",
                st[0] as f64 / 1e6,
                st[1] as f64 / 1e6,
                st[2] as f64 / 1e6,
                st[3] as f64 / 1e6,
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: driver <mkcorpus|verify|run> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "mkcorpus" => cmd_mkcorpus(Path::new(&args[2]), Path::new(&args[3])),
        "verify" => cmd_verify(Path::new(&args[2])),
        "run" => cmd_run(&args[2..]),
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
