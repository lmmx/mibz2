//! Open's own construction with its kept set restricted to the census-chosen interval cut
//! (`fused`), against Open with its own kept set on the same first pass (`open`), construction
//! and walk paid in the same worker threads. See ../README.md for the frozen registration.
//! `count` tallies the kept sets and words per block without timing. Research only.
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

#[path = "../../../interval-cut-residual-builder/harness/src/reference.rs"]
mod reference;

use mibz2::ideal::construction;
use mibz2::BzReader;
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const LIMIT: u32 = 16;

fn ns(t: Instant) -> u64 {
    t.elapsed().as_nanos().min(u64::MAX as u128) as u64
}

fn counts_of(records: &[u16]) -> [u32; 256] {
    let mut counts = [0u32; 256];
    for &r in records {
        counts[usize::from(r >> 8)] += u32::from(r & 255);
    }
    counts
}

/// The census grid point k/16 snapped to the nearest F-bucket boundary (ties to the lower),
/// as #2616's `snapped`.
fn snapped(counts: &[u32; 256], n: usize, k: usize) -> u32 {
    let target = (k * n / 16) as i64;
    let mut best = 0i64;
    let mut acc = 0i64;
    for &c in counts {
        if c > 0 {
            acc += i64::from(c);
            if (acc - target).abs() < (best - target).abs() {
                best = acc;
            }
        }
    }
    best as u32
}

fn cut(records: &[u16], n: u32) -> (u32, u32) {
    let counts = counts_of(records);
    (
        snapped(&counts, n as usize, 1),
        snapped(&counts, n as usize, 4),
    )
}

fn whole(_: &[u16], n: u32, _: u32) -> Option<(u32, u32)> {
    Some((0, n))
}

fn fused(records: &[u16], n: u32, _: u32) -> Option<(u32, u32)> {
    let (lo, hi) = cut(records, n);
    (lo < hi).then_some((lo, hi))
}

// ---- counting (the `count` arm): an independent model of both kept sets ----

static C: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
const BLOCKS: usize = 0;
const RUNS: usize = 1;
const OPEN_KEPT: usize = 2;
const OPEN_STRIPS: usize = 3;
const K_KEPT: usize = 4;
const K_STRIPS: usize = 5;
const K_LONG: usize = 6;
const K_LONG_BYTES: usize = 7;
const OPEN_LONG: usize = 8;
const OPEN_LONG_BYTES: usize = 9;
const S_PRIME: usize = 10;
const K_NOT_IN_S: usize = 11;
const RESIDUAL_M: usize = 12;
const BYTES: usize = 13;
const K_ABOVE_RESIDUAL: usize = 14;

fn add(i: usize, v: u64) {
    C[i].fetch_add(v, Ordering::Relaxed);
}

/// Maximal runs `(byte, pos, width)`.
fn maximal(records: &[u16]) -> Vec<(u8, u32, u32)> {
    let mut v: Vec<(u8, u32, u32)> = Vec::new();
    let mut pos = 0;
    for &r in records {
        let (c, w) = ((r >> 8) as u8, u32::from(r & 255));
        match v.last_mut() {
            Some(last) if last.0 == c => last.2 += w,
            _ => v.push((c, pos, w)),
        }
        pos += w;
    }
    v
}

/// The kept rows of Open's classification restricted to `[lo, hi)` (`Pass::take_in`), and its
/// eliminated strips.
fn kept(runs: &[(u8, u32, u32)], n: u32, p: u32, lo: u32, hi: u32) -> (Vec<bool>, u64) {
    let mut keep = vec![false; n as usize];
    let mut strips = 0u64;
    let mut piece = |x: u32, w: u32, inside: bool, keep: &mut Vec<bool>| {
        if inside && w <= LIMIT {
            for r in x..x + w {
                keep[r as usize] = true;
            }
        } else if p.wrapping_sub(x) >= w {
            strips += 1;
        } else {
            strips += u64::from(x < p) + u64::from(p + 1 < x + w);
            keep[p as usize] = true;
        }
    };
    for &(_, pos, width) in runs {
        let end = pos + width;
        let mut x = pos;
        for c in [lo, hi] {
            if x < c && c < end {
                piece(x, c - x, lo <= x && x < hi, &mut keep);
                x = c;
            }
        }
        piece(x, end - x, lo <= x && x < hi, &mut keep);
    }
    (keep, strips)
}

fn column(records: &[u16]) -> Vec<u8> {
    let mut l = Vec::new();
    for &r in records {
        l.extend(std::iter::repeat((r >> 8) as u8).take(usize::from(r & 255)));
    }
    l
}

fn lf_of(l: &[u8]) -> Vec<u32> {
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut next = [0u32; 256];
    let mut acc = 0;
    for c in 0..256 {
        next[c] = acc;
        acc += counts[c];
    }
    l.iter()
        .map(|&b| {
            let t = next[usize::from(b)];
            next[usize::from(b)] += 1;
            t
        })
        .collect()
}

/// Lengths of the first-return words on `keep` (one per kept row): LONG edges and their bytes.
fn words(lf: &[u32], keep: &[bool]) -> (u64, u64) {
    let (mut long, mut long_bytes) = (0u64, 0u64);
    for (x, &k) in keep.iter().enumerate() {
        if !k {
            continue;
        }
        let mut y = lf[x] as usize;
        let mut len = 1u64;
        while !keep[y] {
            y = lf[y] as usize;
            len += 1;
        }
        if len > 16 {
            long += 1;
            long_bytes += len;
        }
    }
    (long, long_bytes)
}

/// `S'`: the rows of `I` in runs of the derived column (equal return words to `I`) at most
/// `LIMIT` wide; adjacent rows share a run iff their return paths agree byte for byte and
/// re-enter `I` at the same step.
fn s_prime(l: &[u8], lf: &[u32], lo: u32, hi: u32) -> Vec<bool> {
    let n = l.len();
    let inside = |x: usize| (lo as usize) <= x && x < (hi as usize);
    let same = |a: usize, b: usize| -> bool {
        let (mut a, mut b) = (a, b);
        loop {
            if l[a] != l[b] {
                return false;
            }
            let (na, nb) = (lf[a] as usize, lf[b] as usize);
            match (inside(na), inside(nb)) {
                (true, true) => return true,
                (false, false) => {
                    a = na;
                    b = nb;
                }
                _ => return false,
            }
        }
    };
    let mut out = vec![false; n];
    let mut start = lo as usize;
    while start < hi as usize {
        let mut end = start + 1;
        while end < hi as usize && same(end - 1, end) {
            end += 1;
        }
        if end - start <= LIMIT as usize {
            for r in start..end {
                out[r] = true;
            }
        }
        start = end;
    }
    out
}

fn count(records: &[u16], n: u32, p: u32) -> Option<(u32, u32)> {
    let (lo, hi) = cut(records, n);
    let runs = maximal(records);
    let (open_keep, open_strips) = kept(&runs, n, p, 0, n);
    let (k_keep, k_strips) = kept(&runs, n, p, lo, hi);
    let l = column(records);
    let lf = lf_of(&l);
    let (ol, olb) = words(&lf, &open_keep);
    let (kl, klb) = words(&lf, &k_keep);
    let sp = s_prime(&l, &lf, lo, hi);
    let not_in = k_keep
        .iter()
        .zip(&sp)
        .enumerate()
        .filter(|&(x, (&k, &s))| k && !s && x as u32 != p)
        .count();
    let km = k_keep.iter().filter(|&&k| k).count() as u64;
    let rm = reference::residual(records, n, p).map_or(0, |s| u64::from(s.m));
    add(BLOCKS, 1);
    add(RUNS, runs.len() as u64);
    add(OPEN_KEPT, open_keep.iter().filter(|&&k| k).count() as u64);
    add(OPEN_STRIPS, open_strips);
    add(K_KEPT, km);
    add(K_STRIPS, k_strips);
    add(K_LONG, kl);
    add(K_LONG_BYTES, klb);
    add(OPEN_LONG, ol);
    add(OPEN_LONG_BYTES, olb);
    add(S_PRIME, sp.iter().filter(|&&s| s).count() as u64);
    add(K_NOT_IN_S, not_in as u64);
    add(RESIDUAL_M, rm);
    add(BYTES, u64::from(n));
    add(K_ABOVE_RESIDUAL, u64::from(rm > 0 && km > rm + 1));
    (lo < hi).then_some((lo, hi))
}

// ---- decoding ----

fn decode(data: &'static [u8], threads: usize, sink: &mut impl Write) -> io::Result<u64> {
    let mut reader = BzReader::parallel(data, threads);
    let mut bytes = 0;
    let mut buf = vec![0; 256 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(k) => {
                sink.write_all(&buf[..k])?;
                bytes += k as u64;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(bytes)
}

fn hashed(data: &'static [u8], threads: usize) -> io::Result<String> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let r = decode(data, threads, &mut child.stdin.take().unwrap());
    let out = child.wait_with_output()?;
    r?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 6 {
        eprintln!("usage: fused-interval-cut ARM(open|fused|shipped|count) CORPUS THREADS REPS EXPECTED_SHA256");
        std::process::exit(2);
    }
    let (arm, threads, reps, expected) = (
        a[1].as_str(),
        a[3].parse::<usize>()?,
        a[4].parse::<usize>()?,
        a[5].clone(),
    );
    let data: &'static [u8] = std::fs::read(&a[2])?.leak();
    let rule: Option<construction::KeepIntervalFn> = match arm {
        "open" => Some(whole),
        "fused" => Some(fused),
        "shipped" => None,
        "count" => Some(count),
        _ => return Err("unknown arm".into()),
    };
    construction::set_keep_interval(rule);
    for rep in 0..reps {
        let _ = construction::take_phase_stats();
        let t = Instant::now();
        let h = hashed(data, threads)?;
        let wall = ns(t);
        let ok = h == expected;
        let s = construction::take_phase_stats();
        println!(
            "{{\"arm\":\"{arm}\",\"rep\":{rep},\"threads\":{threads},\"sha_ok\":{ok},\"wall_ns\":{wall},\"admitted\":{},\"refused\":{},\"construct_ns\":{},\"walk_ns\":{},\"walk_lanes\":{},\"walk_fallback\":{},\"p_ns\":{}}}",
            s.construct_admitted,
            s.construct_refused,
            s.construct_admitted_ns,
            s.walk_ns,
            s.walk_lanes,
            s.walk_fallback,
            s.construct_admitted_ns + s.walk_ns,
        );
        if !ok {
            eprintln!("output hash {h} differs from {expected}: VOID");
            std::process::exit(1);
        }
    }
    if arm == "count" {
        let v: Vec<u64> = C.iter().map(|a| a.load(Ordering::SeqCst)).collect();
        println!(
            "{{\"blocks\":{},\"runs\":{},\"open_kept\":{},\"open_strips\":{},\"k_kept\":{},\"k_strips\":{},\"k_long\":{},\"k_long_bytes\":{},\"open_long\":{},\"open_long_bytes\":{},\"s_prime\":{},\"k_not_in_s_prime\":{},\"residual_m\":{},\"bytes\":{},\"blocks_k_above_residual\":{}}}",
            v[BLOCKS], v[RUNS], v[OPEN_KEPT], v[OPEN_STRIPS], v[K_KEPT], v[K_STRIPS], v[K_LONG],
            v[K_LONG_BYTES], v[OPEN_LONG], v[OPEN_LONG_BYTES], v[S_PRIME], v[K_NOT_IN_S],
            v[RESIDUAL_M], v[BYTES], v[K_ABOVE_RESIDUAL]
        );
    }
    Ok(())
}
