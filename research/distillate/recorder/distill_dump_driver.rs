//! (throwaway worktree only; research/distillate/recorder) Dump Open's settled walk, on the route
//! production's workers take, for the selected blocks of a .bz2 file.
//!
//!   distill_dump FILE.bz2 DIR all|ID[,ID...]
//!   distill_dump FILE.bz2 OUT.bz2 extract ID     (block ID as a one-block stream)
//!   distill_dump ONE.bz2 - one                    (marker stores only, for Valgrind's Lackey)
//!   distill_dump FILE.bz2 OUT.tsv time REPS [W]   (every Open walk timed, REPS decodes, W workers)
//!
//! 1. Block by block with `decode_block` and the workers' kernel (`OpenCells`): each selected
//!    block's output to DIR/blockID.out, the reference the recorded walk is checked against.
//!    This route walks without the fused settlement, so it is an independent check of it.
//! 2. The whole file through `StreamDecoder::workers(1, .., OpenCells)`, whose worker decodes
//!    each block with `decode_owned` and so walks with `try_walk_settle`, as production's
//!    workers do; the hook dumps each selected block (by its stored CRC) to DIR/blockID.walk.
//!
//! Stdout: one TSV line a selected block (id, stored CRC, bytes out, SHA-256 of its output).
//! Stderr: the SHA-256 of both whole decodes.
//!
//!   distill_dump FILE.bz2 OUT.bz2 extract ID   block ID alone as a stream of its own
//!   distill_dump ONE.bz2 - one                  decode a one-block stream through one worker,
//!                                               marking (no dump) for an address tracer; the
//!                                               markers' addresses go to stderr
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch, StreamDecoder};
use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};

fn sha256_hex(d: &[u8]) -> String {
    let mut c = Command::new("sha256sum").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(d).unwrap();
    let o = c.wait_with_output().unwrap();
    String::from_utf8(o.stdout).unwrap().split_whitespace().next().unwrap().to_string()
}

fn workers(data: &[u8], k: Kernels, n: usize) -> Vec<u8> {
    // four slots a worker, as the single worker always had
    let dec = StreamDecoder::workers(n, 4 * n, k, true);
    let mut out = Vec::with_capacity(data.len().saturating_mul(18));
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let mut spent = Vec::new();
        while let Some(b) = dec.read_block(spent).unwrap() {
            out.extend_from_slice(&b);
            spent = b;
        }
        dec.cancel();
    });
    out
}

/// block `id` of `data` as a bzip2 stream of its own: header, the block's bits, the end marker
/// and the combined CRC (the block's own)
fn extract(data: &[u8], id: usize) -> Vec<u8> {
    let mut sc = Scanner::new(SliceSource(data));
    let mut syms = Vec::new();
    let mut k = 0;
    while let Event::Block { bit, end, level, symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        if k == id {
            let mut bits: Vec<bool> = Vec::new();
            let put = |v: u64, n: u32, bits: &mut Vec<bool>| (0..n).rev().for_each(|i| bits.push((v >> i) & 1 == 1));
            for c in [b'B', b'Z', b'h', b'0' + level as u8] {
                put(u64::from(c), 8, &mut bits);
            }
            for i in bit..end {
                bits.push((data[(i / 8) as usize] >> (7 - i % 8)) & 1 == 1);
            }
            put(0x1772_4538_5090, 48, &mut bits);
            put(u64::from(b.crc), 32, &mut bits);
            let mut out = vec![0u8; bits.len().div_ceil(8)];
            for (i, &x) in bits.iter().enumerate() {
                out[i / 8] |= (x as u8) << (7 - i % 8);
            }
            return out;
        }
        syms = b.syms;
        k += 1;
    }
    panic!("no block {id}");
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    if a[3] == "extract" {
        std::fs::write(&a[2], extract(&data, a[4].parse().unwrap())).unwrap();
        return;
    }
    if a[3] == "one" {
        let k = Kernels::detect();
        let mut sc = Scanner::new(SliceSource(&data));
        let Event::Block { symbols: b, .. } = sc.next(Vec::new()).unwrap() else { panic!("no block") };
        mibz2::distill_dump::MARK_ONLY.store(true, std::sync::atomic::Ordering::Relaxed);
        mibz2::distill_dump::set_targets(HashMap::from([(b.crc, std::path::PathBuf::from("-"))]));
        eprintln!("marks {:#x} {:#x} {:#x}", mibz2::distill_dump::mark_addr(0), mibz2::distill_dump::mark_addr(1), mibz2::distill_dump::mark_addr(2));
        let w = workers(&data, k, 1);
        eprintln!("one: {} bytes, sha256 {}", w.len(), sha256_hex(&w));
        return;
    }
    if a[3] == "time" {
        // distill_dump FILE.bz2 OUT.tsv time REPS [W]: every Open walk timed, REPS whole decodes
        // through W workers (default 1); per block (in file order) each repetition's nanoseconds
        let reps: usize = a[4].parse().unwrap();
        let n: usize = a.get(5).map_or(1, |x| x.parse().unwrap());
        let k = Kernels::detect();
        let mut sc = Scanner::new(SliceSource(&data));
        let mut crcs = Vec::new();
        let mut syms = Vec::new();
        while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
            crcs.push(b.crc);
            syms = b.syms;
        }
        mibz2::distill_dump::TIMING.store(true, std::sync::atomic::Ordering::Relaxed);
        mibz2::distill_dump::set_targets(crcs.iter().map(|&c| (c, std::path::PathBuf::from("-"))).collect());
        let mut per: HashMap<u32, Vec<u64>> = HashMap::new();
        for r in 0..reps {
            mibz2::distill_dump::TIMES.lock().unwrap().clear();
            let w = workers(&data, k, n);
            let t = std::mem::take(&mut *mibz2::distill_dump::TIMES.lock().unwrap());
            eprintln!("rep {r} ({n} workers): {} bytes, sha256 {}, {} walks timed", w.len(), sha256_hex(&w), t.len());
            for (c, ns) in t {
                per.entry(c).or_default().push(ns);
            }
        }
        let mut s = String::from("block\tcrc\tns...\n");
        for (id, c) in crcs.iter().enumerate() {
            if let Some(v) = per.get(c) {
                s += &format!("{id}\t{c:08x}");
                for ns in v {
                    s += &format!("\t{ns}");
                }
                s += "\n";
            }
        }
        std::fs::write(&a[2], s).unwrap();
        return;
    }
    let dir = std::path::PathBuf::from(&a[2]);
    std::fs::create_dir_all(&dir).unwrap();
    let all = a[3] == "all";
    let ids: Vec<usize> = if all { vec![] } else { a[3].split(',').map(|x| x.parse().unwrap()).collect() };
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut s = Scratch::<mibz2::bwt::OpenCells>::default();
    let (mut out, mut syms) = (Vec::new(), Vec::new());
    let mut whole = Vec::new();
    let mut targets = HashMap::new();
    let mut id = 0usize;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        out.clear();
        decode_block(&b, k, &mut s, &mut out).unwrap();
        if all || ids.contains(&id) {
            std::fs::write(dir.join(format!("block{id}.out")), &out).unwrap();
            let walk = dir.join(format!("block{id}.walk"));
            let _ = std::fs::remove_file(&walk);
            assert!(targets.insert(b.crc, walk).is_none(), "two selected blocks share a CRC");
            println!("{id}\t{:08x}\t{}\t{}", b.crc, out.len(), sha256_hex(&out));
        }
        whole.extend_from_slice(&out);
        syms = b.syms;
        id += 1;
    }
    eprintln!("decode_block: {id} blocks, {} bytes, sha256 {}", whole.len(), sha256_hex(&whole));
    mibz2::distill_dump::set_targets(targets);
    let w = workers(&data, k, 1);
    eprintln!("workers(1, OpenCells): {} bytes, sha256 {}", w.len(), sha256_hex(&w));
}
