//! decoder-composition--whole-output-parallel-placement: whole-output assembly with the
//! copies (and their first-touch faults) spread over `copiers` threads, against the shipped
//! `mibz2::decode_parallel` (#3294's single-reader first-touch assembly), one binary.
//!
//! The reader takes blocks in order (`StreamDecoder::read_block`), carves each block's final
//! destination from the output's spare capacity in order (so offsets are exact by
//! construction), and hands (block, destination) to a copier. A copier writes the block and
//! returns its buffer, which the reader gives back to the decoder on a later `read_block`.
//! A block that would cross the epoch's end is copied by the reader itself (head), and the
//! rest carried into the next epoch. Every copy finishes before the epoch's `set_len` (the
//! scope joins the copiers).
//!
//! Timed region: `decode(data) -> Vec<u8>` only. Verification (length and FNV-1a-64 against
//! `mibz2::decode`'s output, computed once) is outside it, every round, every arm.
//!
//! usage: placement FILE.bz2 THREADS ROUNDS ARMS   (ARMS: shipped,p1,p2,p4 ...)
//! One JSON line per (round, arm) on stdout.

use mibz2::parallel::StreamDecoder;
use mibz2::{Error, Kernels};
use std::mem::MaybeUninit;
use std::sync::mpsc::{channel, sync_channel, Receiver};
use std::sync::Mutex;
use std::time::Instant;

fn write_into(dst: &mut [MaybeUninit<u8>], src: &[u8]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d = MaybeUninit::new(*s);
    }
}

type Job<'a> = (Vec<u8>, usize, &'a mut [MaybeUninit<u8>]);

struct Asm {
    carry: Vec<u8>,
    carry_at: usize,
    free: Vec<Vec<u8>>,
    end: Option<Result<(), Error>>,
}

/// One epoch over `spare`; returns the written prefix length (every byte of it written once
/// the scope has joined).
fn epoch(
    spare: &mut [MaybeUninit<u8>],
    dec: &StreamDecoder,
    copiers: usize,
    a: &mut Asm,
) -> usize {
    let mut written = 0usize;
    let (tx, rx) = sync_channel::<Job>(copiers * 2);
    let rx = Mutex::new(rx);
    let (ret_tx, ret_rx) = channel::<Vec<u8>>();
    let rx_ref: &Mutex<Receiver<Job>> = &rx;
    std::thread::scope(|s| {
        for _ in 0..copiers {
            let ret_tx = ret_tx.clone();
            s.spawn(move || loop {
                let job = { rx_ref.lock().unwrap().recv() };
                let Ok((b, at, dst)) = job else { return };
                write_into(dst, &b[at..at + dst.len()]);
                let _ = ret_tx.send(b);
            });
        }
        drop(ret_tx);
        let mut rest: &mut [MaybeUninit<u8>] = spare;
        loop {
            while let Ok(b) = ret_rx.try_recv() {
                a.free.push(b);
            }
            let (b, at) = if a.carry_at < a.carry.len() {
                let at = a.carry_at;
                a.carry_at = 0;
                (std::mem::take(&mut a.carry), at)
            } else {
                let spent = a.free.pop().unwrap_or_default();
                match dec.read_block(spent) {
                    Ok(Some(b)) => (b, 0),
                    Ok(None) => {
                        a.end = Some(Ok(()));
                        break;
                    }
                    Err(e) => {
                        a.end = Some(Err(e));
                        break;
                    }
                }
            };
            let n = b.len() - at;
            if n <= rest.len() {
                let (dst, r) = std::mem::take(&mut rest).split_at_mut(n);
                rest = r;
                written += n;
                if n == 0 {
                    a.free.push(b);
                } else {
                    tx.send((b, at, dst)).expect("copiers alive");
                }
            } else {
                // the epoch's end: the head here, the rest carried
                let k = rest.len();
                write_into(rest, &b[at..at + k]);
                written += k;
                a.carry = b;
                a.carry_at = at + k;
                break;
            }
        }
        drop(tx);
    });
    // (the scope joined the copiers: every carved destination is written)
    for b in ret_rx.try_iter() {
        a.free.push(b);
    }
    written
}

fn decode_placed(data: &[u8], threads: usize, copiers: usize) -> Result<Vec<u8>, Error> {
    let dec = StreamDecoder::new(threads, 4 * threads.max(1), Kernels::detect());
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
        let mut out: Vec<u8> = Vec::new();
        let mut a = Asm { carry: Vec::new(), carry_at: 0, free: Vec::new(), end: None };
        let first = data.len().saturating_mul(4).max(1 << 20);
        let res = loop {
            let want = if out.capacity() == 0 { first } else { out.capacity() };
            out.reserve(want);
            let len = out.len();
            let n = epoch(out.spare_capacity_mut(), &dec, copiers.max(1), &mut a);
            // SAFETY: `epoch` returns n only once each of the first n spare elements has
            // been written (carved in order with no gap, every copy joined by its scope).
            unsafe { out.set_len(len + n) };
            if let Some(r) = a.end.take() {
                break r;
            }
        };
        dec.cancel();
        res.map(|()| {
            out.shrink_to_fit();
            out
        })
    })
}

fn fnv(b: &[u8]) -> u64 {
    // 8-byte-word FNV-style fold: cheap, position-sensitive, outside the timed region
    let mut h: u64 = 0xcbf29ce484222325;
    let mut it = b.chunks_exact(8);
    for c in &mut it {
        h = (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x100000001b3);
    }
    for &x in it.remainder() {
        h = (h ^ x as u64).wrapping_mul(0x100000001b3);
    }
    h
}

fn cpu_ns() -> u64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    let t = |tv: libc::timeval| tv.tv_sec as u64 * 1_000_000_000 + tv.tv_usec as u64 * 1000;
    t(ru.ru_utime) + t(ru.ru_stime)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let threads: usize = args[2].parse().unwrap();
    let rounds: usize = args[3].parse().unwrap();
    let arms: Vec<String> = args[4].split(',').map(String::from).collect();
    let want = mibz2::decode_parallel(&data, threads).unwrap();
    let (wlen, wh) = (want.len(), fnv(&want));
    drop(want);
    let run = |arm: &str| -> Vec<u8> {
        if arm == "shipped" {
            mibz2::decode_parallel(&data, threads).unwrap()
        } else {
            let c: usize = arm.trim_start_matches('p').parse().unwrap();
            decode_placed(&data, threads, c).unwrap()
        }
    };
    for arm in &arms {
        let o = run(arm); // warm-up, verified
        assert!(o.len() == wlen && fnv(&o) == wh, "{arm}: output differs");
    }
    for r in 0..rounds {
        let order: Vec<&String> = if r % 2 == 0 { arms.iter().collect() } else { arms.iter().rev().collect() };
        for arm in order {
            let c0 = cpu_ns();
            let t0 = Instant::now();
            let o = run(arm);
            let wall = t0.elapsed().as_nanos() as u64;
            let cpu = cpu_ns() - c0;
            let t1 = Instant::now();
            let drop_ns;
            {
                assert!(o.len() == wlen && fnv(&o) == wh, "{arm}: output differs");
                let t2 = Instant::now();
                drop(o);
                drop_ns = t2.elapsed().as_nanos() as u64;
            }
            let verify = t1.elapsed().as_nanos() as u64 - drop_ns;
            println!(
                "{{\"round\":{r},\"arm\":\"{arm}\",\"threads\":{threads},\"wall_ns\":{wall},\"cpu_ns\":{cpu},\"verify_ns\":{verify},\"drop_ns\":{drop_ns},\"bytes\":{wlen}}}"
            );
        }
    }
}
