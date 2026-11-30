//! Stream-split oracle: how much of the serial scan does a multistream .bz2 make avoidable?
//!
//! Every bzip2 stream after the first starts on a byte boundary (the previous stream pads
//! its end to a whole byte), with `BZh` + level + the 48-bit block magic (or the end-of-stream
//! magic, for an empty stream). A plain byte search therefore finds every candidate stream
//! head without reading a single Huffman symbol. Splitting the input at candidate heads and
//! decoding the pieces independently (each with the serial `mibz2::decode`) removes the
//! single serial scanner from the critical path on such files. Exactness costs nothing extra:
//! a false candidate (the 10-byte pattern occurring inside compressed data) makes the piece
//! before it end mid-stream, which `decode` refuses, so the oracle falls back.
//!
//! This is an upper-level oracle built only on the public API, not a decoder change:
//! pieces are decoded into their own `Vec`s and stitched with one copy (timed separately).
//!
//! usage: stream_split_oracle [--rounds N] [--threads 1,2,4] [--per-thread P] [--open]
//!        [--compute-matched] [--sweep 1,2,..] [--raw PATH] FILE..
//!
//! `--open` decodes each piece with the workers' `OpenCells` kernel (`decode_with`) rather
//! than `decode`'s `Cells`; `--per-thread` sets the pieces a thread (default 4).
//!
//! `--compute-matched` pairs the split on `c` threads with `decode_parallel(c - 1)`, which
//! runs `c - 1` workers *plus* its scanner: the two then use the same number of compute
//! threads (`c` of 1 is refused). `--sweep` also times `decode_parallel(k)` for each listed
//! `k`, every round, after the paired cells, so the best shipped count can be read beside the
//! paired one. `--raw` appends one JSON line per timed sample (`kind` is `split`, `parallel`
//! or `sweep`; `round` pairs a `split` with its `parallel`), for paired-ratio intervals.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const BLOCK_MAGIC: [u8; 6] = [0x31, 0x41, 0x59, 0x26, 0x53, 0x59];
const EOS_MAGIC: [u8; 6] = [0x17, 0x72, 0x45, 0x38, 0x50, 0x90];

/// Byte offsets of every candidate stream head (`BZh[1-9]` then a block or end magic)
fn heads(data: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 10 <= data.len() {
        match data[i..data.len() - 9].iter().position(|&b| b == b'B') {
            None => break,
            Some(p) => i += p,
        }
        let w = &data[i..i + 10];
        if w[1] == b'Z'
            && w[2] == b'h'
            && (b'1'..=b'9').contains(&w[3])
            && (w[4..10] == BLOCK_MAGIC || w[4..10] == EOS_MAGIC)
        {
            out.push(i);
        }
        i += 1;
    }
    out
}

/// Contiguous groups of streams, about equal in compressed bytes, `n` at most
fn segments(data_len: usize, heads: &[usize], n: usize) -> Vec<(usize, usize)> {
    let mut segs = Vec::new();
    let target = data_len.div_ceil(n.max(1));
    let mut start = 0;
    for &h in heads.iter().skip(1) {
        if h - start >= target {
            segs.push((start, h));
            start = h;
        }
    }
    segs.push((start, data_len));
    segs
}

/// Pieces decoded on `threads` threads, each appended in order by this thread as soon as
/// it and every piece before it are done (as `decode_parallel`'s reader appends blocks), into
/// an output reserved as `decode_parallel` reserves it. Returns the output, the time at which
/// the last piece finished decoding and the whole time.
fn split_decode(
    data: &[u8],
    segs: &[(usize, usize)],
    threads: usize,
    open: bool,
) -> Option<(Vec<u8>, f64, f64)> {
    let t0 = Instant::now();
    let next = AtomicUsize::new(0);
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Result<Vec<u8>, mibz2::Error>, f64)>();
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let mut last_decoded = 0f64;
    let ok = std::thread::scope(|s| {
        for _ in 0..threads {
            let tx = tx.clone();
            let next = &next;
            s.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= segs.len() {
                    break;
                }
                let (a, b) = segs[i];
                let r = if open {
                    mibz2::decode_with::<mibz2::bwt::OpenCells>(
                        &data[a..b],
                        mibz2::Kernels::detect(),
                    )
                } else {
                    mibz2::decode(&data[a..b])
                };
                if tx.send((i, r, t0.elapsed().as_secs_f64())).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        let mut pending = std::collections::BTreeMap::new();
        let mut want = 0;
        for (i, r, at) in rx {
            last_decoded = f64::max(last_decoded, at);
            match r {
                Ok(v) => {
                    pending.insert(i, v);
                }
                Err(_) => {
                    next.store(usize::MAX / 2, Ordering::Relaxed);
                    return false;
                }
            }
            while let Some(v) = pending.remove(&want) {
                out.extend_from_slice(&v);
                want += 1;
            }
        }
        want == segs.len()
    });
    ok.then(|| (out, last_decoded, t0.elapsed().as_secs_f64()))
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut rounds = 5;
    let mut per_thread = 4;
    let mut open = false;
    let mut threads = vec![1, 2, 4];
    let mut matched = false;
    let mut sweep: Vec<usize> = Vec::new();
    let mut raw: Option<std::fs::File> = None;
    while let Some(a) = args.first().cloned() {
        match a.as_str() {
            "--compute-matched" => {
                matched = true;
                args.drain(..1);
            }
            "--sweep" => {
                sweep = args[1].split(',').map(|t| t.parse().unwrap()).collect();
                args.drain(..2);
            }
            "--raw" => {
                raw = Some(
                    std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&args[1])
                        .unwrap(),
                );
                args.drain(..2);
            }
            "--rounds" => {
                rounds = args[1].parse().unwrap();
                args.drain(..2);
            }
            "--open" => {
                open = true;
                args.drain(..1);
            }
            "--per-thread" => {
                per_thread = args[1].parse().unwrap();
                args.drain(..2);
            }
            "--threads" => {
                threads = args[1].split(',').map(|t| t.parse().unwrap()).collect();
                args.drain(..2);
            }
            _ => break,
        }
    }
    assert!(
        !matched || threads.iter().all(|&k| k >= 2),
        "--compute-matched needs every thread count >= 2"
    );
    let mut record = |name: &str, kind: &str, k: usize, reference: usize, round: usize, s: f64| {
        if let Some(f) = raw.as_mut() {
            use std::io::Write as _;
            writeln!(
                f,
                "{{\"file\":\"{name}\",\"kind\":\"{kind}\",\"threads\":{k},\"parallel_threads\":{reference},\"round\":{round},\"ms\":{:.4}}}",
                s * 1e3
            )
            .unwrap();
        }
    };
    println!("file\tthreads\tstreams\tsegments\thead_search_ms\tparallel_ms\tsplit_ms\tlast_piece_ms\tcopy_tail_ms\tsplit/parallel");
    for path in &args {
        let data = std::fs::read(path).unwrap();
        let reference = mibz2::decode(&data).unwrap();
        let t = Instant::now();
        let hs = heads(&data);
        let search_ms = t.elapsed().as_secs_f64() * 1e3;
        let name = std::path::Path::new(path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        for &k in &threads {
            let segs = segments(data.len(), &hs, k * per_thread);
            let pk = if matched { k - 1 } else { k };
            let (mut par, mut spl, mut dec, mut sti) = (vec![], vec![], vec![], vec![]);
            for round in 0..rounds {
                let t = Instant::now();
                let p = mibz2::decode_parallel(&data, pk).unwrap();
                par.push(t.elapsed().as_secs_f64());
                record(&name, "parallel", k, pk, round, *par.last().unwrap());
                assert!(p == reference, "decode_parallel output differs");
                drop(p);
                let t = Instant::now();
                let hs2 = heads(&data);
                let segs2 = segments(data.len(), &hs2, k * per_thread);
                match split_decode(&data, &segs2, k, open) {
                    Some((out, d, w)) => {
                        spl.push(t.elapsed().as_secs_f64());
                        record(&name, "split", k, pk, round, *spl.last().unwrap());
                        dec.push(d);
                        // the tail after the last piece decoded: what in-order copying adds
                        sti.push(w - d);
                        assert!(out == reference, "split output differs");
                    }
                    None => {
                        println!("{name}\t{k}\tfalse head: fallback");
                        break;
                    }
                }
            }
            if spl.is_empty() {
                continue;
            }
            let (p, s) = (median(&mut par), median(&mut spl));
            println!(
                "{name}\t{k}\t{}\t{}\t{search_ms:.2}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.3}",
                hs.len(),
                segs.len(),
                p * 1e3,
                s * 1e3,
                median(&mut dec) * 1e3,
                median(&mut sti) * 1e3,
                s / p
            );
        }
        if !sweep.is_empty() {
            let mut times: Vec<Vec<f64>> = vec![Vec::new(); sweep.len()];
            for round in 0..rounds {
                for (i, &k) in sweep.iter().enumerate() {
                    let t = Instant::now();
                    let p = mibz2::decode_parallel(&data, k).unwrap();
                    let s = t.elapsed().as_secs_f64();
                    assert!(p == reference, "decode_parallel output differs");
                    times[i].push(s);
                    record(&name, "sweep", k, k, round, s);
                }
            }
            for (i, &k) in sweep.iter().enumerate() {
                println!("{name}\tsweep\t{k}\t{:.1}", median(&mut times[i]) * 1e3);
            }
        }
    }
}
