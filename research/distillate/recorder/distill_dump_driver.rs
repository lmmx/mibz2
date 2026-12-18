//! (throwaway worktree only; research/distillate/recorder) Dump Open's settled walk, on the route
//! production's workers take, for the selected blocks of a .bz2 file.
//!
//!   distill_dump FILE.bz2 DIR all|ID[,ID...]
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

fn workers(data: &[u8], k: Kernels) -> Vec<u8> {
    let dec = StreamDecoder::workers(1, 4, k, true);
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

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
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
    let w = workers(&data, k);
    eprintln!("workers(1, OpenCells): {} bytes, sha256 {}", w.len(), sha256_hex(&w));
}
