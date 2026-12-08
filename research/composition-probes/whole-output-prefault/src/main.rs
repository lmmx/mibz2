//! Whole-output assembly in `decode_parallel` (#2752 follow-up 2): is the reader thread's
//! serial append into fresh pages (first-touch fault + kernel zero fill + store) on the
//! critical path, and does a helper thread that first-touches the output ahead of the
//! append take it off without raising CPU or peak memory?
//!
//! One arm, one round per process (fresh address space, so peak RSS is per arm):
//! `whole-output-prefault CORPUS REPS THREADS ARM EXPECT_LEN EXPECT_CRC`
//! prints `arm wall_ms cpu_ms vmhwm_kib len crc ok`.
//!
//! Arms
//! - `a0`: shipped `mibz2::decode_parallel`, called as is.
//! - `d`: drain only (block lengths summed, nothing kept): diagnostic ceiling.
//! - `p<piece MiB>x<ahead>`: production-shaped. The output is reserved in epochs of
//!   spare capacity (first `max(8 x input, 16 MiB)`, then doubling the total; growth is
//!   glibc mremap, not a copy). Within an epoch a helper thread first-touches the spare
//!   capacity piece by piece, at most `ahead` pieces in front of the reader, and hands
//!   each piece over a bounded channel; the reader copies each block into the pieces.
//! - `o<piece MiB>x<ahead>`: the same with the exact output size reserved in one epoch
//!   (oracle sizing; isolates the epoch policy).
#![deny(unsafe_code)]

use mibz2::{parallel::SLOTS_PER_THREAD, Error, Kernels, StreamDecoder};
use std::mem::MaybeUninit;
use std::sync::mpsc::sync_channel;
use std::time::Instant;

const PAGE: usize = 4096;

fn feed(dec: &StreamDecoder, data: &[u8]) {
    for c in data.chunks(4 << 20) {
        let mut chunk = dec.spare();
        chunk.clear();
        chunk.extend_from_slice(c);
        if dec.write(chunk).is_err() {
            return;
        }
    }
    dec.close();
}

fn new_dec(threads: usize) -> StreamDecoder {
    StreamDecoder::new(threads, SLOTS_PER_THREAD * threads.max(1), Kernels::detect())
}

fn drain(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {
    let dec = new_dec(threads);
    let n = std::thread::scope(|s| {
        s.spawn(|| feed(&dec, data));
        let mut spent = Vec::new();
        let mut n = 0usize;
        let res = loop {
            match dec.read_block(spent) {
                Ok(None) => break Ok(n),
                Ok(Some(b)) => {
                    n += b.len();
                    spent = b;
                }
                Err(e) => break Err(e),
            }
        };
        dec.cancel();
        res
    })?;
    // the length only; the caller checks it, not the bytes
    let mut v = Vec::new();
    v.extend_from_slice(&n.to_le_bytes());
    Ok(v)
}

/// Copy `src` into `out`'s spare capacity from offset 0, with a helper thread touching
/// that capacity `piece` bytes at a time, at most `ahead` pieces in front. Returns how
/// many bytes of `src` it placed (all of them, or the whole spare capacity).
fn fill_epoch<'a>(
    spare: &'a mut [MaybeUninit<u8>],
    blocks: &mut dyn FnMut(Vec<u8>) -> Option<Result<Vec<u8>, Error>>,
    carry: &mut Vec<u8>,
    carry_at: &mut usize,
    piece: usize,
    ahead: usize,
) -> (usize, Option<Result<(), Error>>) {
    let mut written = 0usize;
    let mut end: Option<Result<(), Error>> = None;
    std::thread::scope(|s| {
        let (tx, rx) = sync_channel::<&mut [MaybeUninit<u8>]>(ahead);
        s.spawn(move || {
            for p in spare.chunks_mut(piece) {
                let mut i = 0;
                while i < p.len() {
                    p[i] = MaybeUninit::new(0); // the first touch takes the fault here
                    i += PAGE;
                }
                if tx.send(p).is_err() {
                    return;
                }
            }
        });
        let mut cur: &mut [MaybeUninit<u8>] = &mut [];
        'blocks: loop {
            // the rest of the current block first, then the next one
            while *carry_at < carry.len() {
                if cur.is_empty() {
                    match rx.recv() {
                        Ok(p) => cur = p,
                        Err(_) => break 'blocks, // epoch full; carry what is left
                    }
                }
                let src = &carry[*carry_at..];
                let k = cur.len().min(src.len());
                let (dst, rest) = std::mem::take(&mut cur).split_at_mut(k);
                dst.write_copy_of_slice(&src[..k]);
                cur = rest;
                *carry_at += k;
                written += k;
            }
            // the spent block's buffer goes back to the decoder for reuse
            match blocks(std::mem::take(carry)) {
                None => {
                    end = Some(Ok(()));
                    break;
                }
                Some(Err(e)) => {
                    end = Some(Err(e));
                    break;
                }
                Some(Ok(b)) => {
                    *carry = b;
                    *carry_at = 0;
                }
            }
        }
        drop(rx); // stops the helper at its next send
    });
    (written, end)
}

fn prefault(
    data: &[u8],
    threads: usize,
    exact: Option<usize>,
    piece: usize,
    ahead: usize,
) -> Result<Vec<u8>, Error> {
    let dec = new_dec(threads);
    let mut out: Vec<u8> = Vec::new();
    std::thread::scope(|s| {
        s.spawn(|| feed(&dec, data));
        let mut carry: Vec<u8> = Vec::new();
        let mut carry_at = 0usize;
        let mut next = |give: Vec<u8>| {
            match dec.read_block(give) {
                Ok(None) => None,
                Ok(Some(b)) => Some(Ok(b)),
                Err(e) => Some(Err(e)),
            }
        };
        let res = loop {
            let want = match exact {
                Some(n) => n.max(1),
                None if out.capacity() == 0 => (8 * data.len()).max(16 << 20),
                None => out.capacity(),
            };
            out.reserve(want);
            let (n, end) = fill_epoch(
                out.spare_capacity_mut(),
                &mut next,
                &mut carry,
                &mut carry_at,
                piece,
                ahead,
            );
            #[allow(unsafe_code)]
            // SAFETY: fill_epoch initialised exactly the first `n` spare bytes
            // (write_copy_of_slice over consecutive pieces from offset 0).
            unsafe {
                out.set_len(out.len() + n)
            };
            if let Some(r) = end {
                break r;
            }
        };
        dec.cancel();
        res
    })?;
    // the over-reservation and any touched-but-unused tail go back (mremap shrink)
    out.shrink_to_fit();
    Ok(out)
}

fn proc_cpu_ms() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let after = &s[s.rfind(')').unwrap() + 2..];
    let f: Vec<&str> = after.split(' ').collect();
    // fields 14, 15 (utime, stime) are at 11, 12 after the state field (3)
    let ut: f64 = f[11].parse().unwrap();
    let st: f64 = f[12].parse().unwrap();
    (ut + st) * 10.0 // USER_HZ = 100
}

fn vmhwm_kib() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    for l in s.lines() {
        if let Some(v) = l.strip_prefix("VmHWM:") {
            return v.trim().trim_end_matches(" kB").trim().parse().unwrap();
        }
    }
    0
}

fn parse_pa(spec: &str) -> (usize, usize) {
    let (pm, ah) = spec.split_once('x').unwrap();
    (pm.parse::<usize>().unwrap() << 20, ah.parse().unwrap())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let one = std::fs::read(&a[1]).unwrap();
    let reps: usize = a[2].parse().unwrap();
    let threads: usize = a[3].parse().unwrap();
    let arm = a[4].as_str();
    let want_len: usize = a[5].parse().unwrap();
    let want_crc: u32 = a[6].parse().unwrap();
    let data: Vec<u8> = (0..reps).flat_map(|_| one.iter().copied()).collect();
    drop(one);
    let k = Kernels::detect();
    let c0 = proc_cpu_ms();
    let t = Instant::now();
    let v = match arm {
        "a0" => mibz2::decode_parallel(&data, threads),
        "d" => drain(&data, threads),
        x if x.starts_with('p') => {
            let (p, ah) = parse_pa(&x[1..]);
            prefault(&data, threads, None, p, ah)
        }
        x if x.starts_with('o') => {
            let (p, ah) = parse_pa(&x[1..]);
            prefault(&data, threads, Some(want_len), p, ah)
        }
        _ => panic!("arm {arm}"),
    }
    .unwrap();
    let wall = t.elapsed().as_secs_f64() * 1e3;
    let cpu = proc_cpu_ms() - c0;
    let hwm = vmhwm_kib();
    let (len, crc, ok) = if arm == "d" {
        let n = usize::from_le_bytes(v[..8].try_into().unwrap());
        (n, 0, n == want_len)
    } else {
        let c = mibz2::crc::crc32(&v, k);
        (v.len(), c, v.len() == want_len && c == want_crc)
    };
    println!("{arm}\t{wall:.2}\t{cpu:.0}\t{hwm}\t{len}\t{crc}\t{ok}");
    if !ok {
        std::process::exit(2);
    }
}
