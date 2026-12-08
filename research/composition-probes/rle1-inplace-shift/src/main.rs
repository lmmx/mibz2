//! Does `unrle_in_place`'s up-shift cost an extra pass, and can an exact schedule avoid it?
//!
//! Arms (all share `find_runs`, the scalar copy of `src/rle.rs`'s, timed apart as `find`):
//! - `ship`: `src/rle.rs::unrle_in_place` (master a27014bc) as written, less the >4 GiB branch.
//! - `oop`: in place while `shift == 0`; otherwise RLE1 undone out of place into `stage`
//!   (the decoder's `s.ll`, already as large as the block) and the buffers swapped.
//! - `late`: in place, but the up-shift starts at the first run after which the output is
//!   ahead of the input (before it nothing needs moving), not at the first run.
//! - `best`: `late`'s in-place prefix, then whichever is fewer bytes moved: `late`'s shift
//!   of the rest, or the rest written out of place after the final prefix is copied over.
//!
//! Every arm keeps `ship`'s CRC tiling (64 KiB tiles taken as they become final).

#![allow(clippy::ptr_arg)] // every arm has the one `Arm` signature

use mibz2::{crc, Kernels};
use std::time::Instant;

type Run = (u32, u8, u8);
const TILE: usize = 64 << 10;

#[derive(Debug, PartialEq)]
struct Bad;

/// bench2: the caller found the runs already (outside the clock), so `find_runs` is a no-op
static PRE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn find_runs(rle: &[u8], runs: &mut Vec<Run>) -> Result<(), Bad> {
    if PRE.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(());
    }
    runs.clear();
    let n = rle.len();
    let mut i = 0;
    while i + 3 < n {
        let c = rle[i];
        if rle[i + 1] == c && rle[i + 2] == c && rle[i + 3] == c {
            let Some(&extra) = rle.get(i + 4) else {
                return Err(Bad);
            };
            runs.push((i as u32, c, extra));
            i += 5;
        } else {
            i += 1;
        }
    }
    Ok(())
}

/// prefix growth: (shift = max over runs, total, index of the first run after which growth > 0)
fn growth(runs: &[Run]) -> (usize, isize, Option<usize>) {
    let (mut grown, mut shift, mut first_pos) = (0isize, 0isize, None);
    for (idx, &(_, _, extra)) in runs.iter().enumerate() {
        grown += extra as isize - 1;
        if grown > 0 && first_pos.is_none() {
            first_pos = Some(idx);
        }
        shift = shift.max(grown);
    }
    (shift as usize, grown, first_pos)
}

#[inline(always)]
fn tiles(s: &mut u32, at: &mut usize, buf: &[u8], end: usize, k: Kernels) {
    while end - *at >= TILE {
        *s = crc::update_with(*s, &buf[*at..*at + TILE], k);
        *at += TILE;
    }
}

/// Forward in-place pass over `runs` with input offsets displaced by `shift`, from output
/// `dst` / input `src`; returns (dst, src)
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn forward(
    buf: &mut [u8],
    runs: &[Run],
    shift: usize,
    mut dst: usize,
    mut src: usize,
    s: &mut u32,
    at: &mut usize,
    k: Kernels,
) -> (usize, usize) {
    for &(j, c, extra) in runs {
        let from = j as usize + shift;
        if from > src {
            if dst != src {
                buf.copy_within(src..from, dst);
            }
            dst += from - src;
        }
        let run = 4 + extra as usize;
        buf[dst..dst + run].fill(c);
        dst += run;
        src = from + 5;
        tiles(s, at, buf, dst, k);
    }
    (dst, src)
}

/// Out-of-place pass: runs over `inp` (offsets unshifted) from input `src`, appended to `out`
#[inline(always)]
fn out_of_place(
    inp: &[u8],
    out: &mut Vec<u8>,
    runs: &[Run],
    mut src: usize,
    s: &mut u32,
    at: &mut usize,
    k: Kernels,
) {
    for &(j, c, extra) in runs {
        let from = j as usize;
        if from > src {
            out.extend_from_slice(&inp[src..from]);
        }
        let run = 4 + extra as usize;
        let l = out.len();
        out.resize(l + run, c);
        src = from + 5;
        tiles(s, at, out, out.len(), k);
    }
    out.extend_from_slice(&inp[src..]);
}

fn ship(
    buf: &mut Vec<u8>,
    runs: &mut Vec<Run>,
    stage: &mut Vec<u8>,
    k: Kernels,
) -> Result<u32, Bad> {
    let n = buf.len();
    find_runs(buf, runs)?;
    let Some(&(first, _, _)) = runs.first() else {
        return Ok(crc::crc32(buf, k));
    };
    let (shift, grown, _) = growth(runs);
    let len = (n as isize + grown) as usize;
    if shift > n {
        std::mem::swap(buf, stage);
        buf.clear();
        mibz2::rle::unrle(stage, buf, k).map_err(|_| Bad)?;
        return Ok(crc::crc32(buf, k));
    }
    let first = first as usize;
    if shift > 0 {
        buf.reserve_exact(shift);
        buf.resize(n + shift, 0);
        buf.copy_within(first..n, first + shift);
    }
    let (mut s, mut at) = (!0u32, 0usize);
    tiles(&mut s, &mut at, buf, first, k);
    let (dst, src) = forward(buf, runs, shift, first, first + shift, &mut s, &mut at, k);
    if n + shift > src && dst != src {
        buf.copy_within(src..n + shift, dst);
    }
    buf.truncate(len);
    s = crc::update_with(s, &buf[at..], k);
    Ok(!s)
}

fn oop(
    buf: &mut Vec<u8>,
    runs: &mut Vec<Run>,
    stage: &mut Vec<u8>,
    k: Kernels,
) -> Result<u32, Bad> {
    let n = buf.len();
    find_runs(buf, runs)?;
    let Some(&(first, _, _)) = runs.first() else {
        return Ok(crc::crc32(buf, k));
    };
    let (shift, grown, _) = growth(runs);
    let len = (n as isize + grown) as usize;
    let first = first as usize;
    let (mut s, mut at) = (!0u32, 0usize);
    if shift > 0 {
        stage.clear();
        stage.reserve(len);
        out_of_place(buf, stage, runs, 0, &mut s, &mut at, k);
        std::mem::swap(buf, stage);
        s = crc::update_with(s, &buf[at..], k);
        return Ok(!s);
    }
    tiles(&mut s, &mut at, buf, first, k);
    let (dst, src) = forward(buf, runs, 0, first, first, &mut s, &mut at, k);
    if n > src && dst != src {
        buf.copy_within(src..n, dst);
    }
    buf.truncate(len);
    s = crc::update_with(s, &buf[at..], k);
    Ok(!s)
}

/// `late` (`allow_oop = false`) and `best` (`true`)
fn split(
    buf: &mut Vec<u8>,
    runs: &mut Vec<Run>,
    stage: &mut Vec<u8>,
    k: Kernels,
    allow_oop: bool,
) -> Result<u32, Bad> {
    let n = buf.len();
    find_runs(buf, runs)?;
    let Some(&(first, _, _)) = runs.first() else {
        return Ok(crc::crc32(buf, k));
    };
    let (shift, grown, ahead) = growth(runs);
    let len = (n as isize + grown) as usize;
    let first = first as usize;
    let (mut s, mut at) = (!0u32, 0usize);
    tiles(&mut s, &mut at, buf, first, k);
    // phase 1: runs before the first that puts the output ahead, in place, unshifted
    let p1 = ahead.unwrap_or(runs.len());
    let (mut dst, mut src) = forward(buf, &runs[..p1], 0, first, first, &mut s, &mut at, k);
    if p1 < runs.len() {
        // the literal stretch up to run p1 (output stays at or behind input: growth <= 0)
        let pos = runs[p1].0 as usize;
        if pos > src {
            if dst != src {
                buf.copy_within(src..pos, dst);
            }
            dst += pos - src;
        }
        src = pos;
        let rest = n - pos;
        if allow_oop && dst < rest {
            // copy the final prefix to `stage`, then the rest out of place after it
            stage.clear();
            stage.reserve(len);
            stage.extend_from_slice(&buf[..dst]);
            let mut s2 = s;
            out_of_place(buf, stage, &runs[p1..], src, &mut s2, &mut at, k);
            std::mem::swap(buf, stage);
            s2 = crc::update_with(s2, &buf[at..], k);
            return Ok(!s2);
        }
        buf.reserve_exact(shift);
        buf.resize(n + shift, 0);
        buf.copy_within(pos..n, pos + shift);
        let (d, sr) = forward(
            buf,
            &runs[p1..],
            shift,
            dst,
            pos + shift,
            &mut s,
            &mut at,
            k,
        );
        dst = d;
        src = sr;
        if n + shift > src && dst != src {
            buf.copy_within(src..n + shift, dst);
        }
    } else if n > src && dst != src {
        buf.copy_within(src..n, dst);
    }
    buf.truncate(len);
    s = crc::update_with(s, &buf[at..], k);
    Ok(!s)
}

fn rle1_encode(out: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(out.len() + out.len() / 4);
    let mut i = 0;
    while i < out.len() {
        let c = out[i];
        let mut l = 1;
        while i + l < out.len() && out[i + l] == c && l < 255 {
            l += 1;
        }
        if l >= 4 {
            v.extend_from_slice(&[c, c, c, c, (l - 4) as u8]);
        } else {
            v.extend(std::iter::repeat_n(c, l));
        }
        i += l;
    }
    v
}

/// each block's decoded bytes and stored CRC, stream by stream
fn blocks(data: &[u8], k: Kernels) -> Vec<(Vec<u8>, u32)> {
    let mut res = Vec::new();
    let mut byte = 0usize;
    while byte + 4 <= data.len() && &data[byte..byte + 3] == b"BZh" {
        let level = (data[byte + 3] - b'0') as u32;
        let start = (byte as u64 + 4) * 8;
        let mut all = Vec::new();
        let r = mibz2::decode_blocks(data, start, u64::MAX, level, k, &mut all).expect("stream");
        for &(b0, b1, crc) in &r.blocks {
            let mut out = Vec::new();
            let rr = mibz2::decode_blocks(data, b0, b1, level, k, &mut out).expect("block");
            assert_eq!(rr.blocks.len(), 1);
            res.push((out, crc));
        }
        byte = r.end.div_ceil(8) as usize;
    }
    res
}

type Arm = fn(&mut Vec<u8>, &mut Vec<Run>, &mut Vec<u8>, Kernels) -> Result<u32, Bad>;

fn late(b: &mut Vec<u8>, r: &mut Vec<Run>, s: &mut Vec<u8>, k: Kernels) -> Result<u32, Bad> {
    split(b, r, s, k, false)
}
fn best(b: &mut Vec<u8>, r: &mut Vec<Run>, s: &mut Vec<u8>, k: Kernels) -> Result<u32, Bad> {
    split(b, r, s, k, true)
}
/// the worker's share if RLE1 were left to the delivery copy: find the runs and take the
/// output's CRC over the input's literal stretches and the runs' fills, moving nothing
fn crc_only(b: &mut Vec<u8>, r: &mut Vec<Run>, _s: &mut Vec<u8>, k: Kernels) -> Result<u32, Bad> {
    find_runs(b, r)?;
    let mut s = !0u32;
    let mut src = 0usize;
    let fill = [0u8; 260];
    let mut fb = fill;
    for &(j, c, extra) in r.iter() {
        let j = j as usize;
        if j > src {
            s = crc::update_with(s, &b[src..j], k);
        }
        let run = 4 + extra as usize;
        fb[..run].fill(c);
        s = crc::update_with(s, &fb[..run], k);
        src = j + 5;
    }
    s = crc::update_with(s, &b[src..], k);
    Ok(!s)
}
fn find_only(b: &mut Vec<u8>, r: &mut Vec<Run>, _s: &mut Vec<u8>, _k: Kernels) -> Result<u32, Bad> {
    find_runs(b, r)?;
    Ok(r.len() as u32)
}

const ARMS: [(&str, Arm); 6] = [
    ("ship", ship),
    ("oop", oop),
    ("late", late),
    ("best", best),
    ("find", find_only),
    ("crconly", crc_only),
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("census");
    let k = Kernels::detect();
    if mode == "decode" {
        // context only: whole single-thread decode time of each input (median of 7)
        for path in &args[2..] {
            let data = std::fs::read(path).expect("read");
            let mut t: Vec<u128> = (0..7)
                .map(|_| {
                    let s = Instant::now();
                    std::hint::black_box(mibz2::decode(&data).expect("decode"));
                    s.elapsed().as_nanos()
                })
                .collect();
            t.sort();
            println!("{path}\tdecode_1t_median_ms\t{:.3}", t[3] as f64 / 1e6);
        }
        return;
    }
    let mut inputs: Vec<(String, Vec<u8>, Vec<u8>, u32)> = Vec::new(); // name, rle, out, crc
    for path in &args[2..] {
        let data = std::fs::read(path).expect("read");
        let name = std::path::Path::new(path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        for (out, crc) in blocks(&data, k) {
            let rle = rle1_encode(&out);
            let mut chk = Vec::new();
            mibz2::rle::unrle(&rle, &mut chk, k).expect("unrle");
            assert!(
                chk == out && crc::crc32(&out, k) == crc,
                "re-encoding not exact"
            );
            inputs.push((name.clone(), rle, out, crc));
        }
    }
    match mode {
        "census" => census(&inputs),
        "exact" => exact(&inputs, k),
        "bench2" => {
            let reps: usize = std::env::var("REPS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(21);
            bench2(&inputs, k, reps)
        }
        "bench" => {
            let reps: usize = std::env::var("REPS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(11);
            bench(&inputs, k, reps)
        }
        _ => panic!("mode: census | exact | bench | bench2"),
    }
}

fn census(inputs: &[(String, Vec<u8>, Vec<u8>, u32)]) {
    println!(
        "corpus\tblock\tn\tlen\truns\tfirst\tshift\tahead_pos\tship_moved\tlate_moved\tbest_moved"
    );
    let mut runs = Vec::new();
    for (bi, (name, rle, out, _)) in inputs.iter().enumerate() {
        find_runs(rle, &mut runs).unwrap();
        let n = rle.len();
        let (shift, _, ahead) = growth(&runs);
        let first = runs.first().map(|r| r.0 as usize).unwrap_or(n);
        let apos = ahead.map(|i| runs[i].0 as usize);
        // bytes moved by the extra up-shift only (the compaction copies are common)
        let ship_m = if shift > 0 { n - first } else { 0 };
        let late_m = apos.map(|p| n - p).unwrap_or(0);
        // best: min(rest shifted, prefix copied); prefix length ~ the output before apos
        let best_m = apos.map(|p| (n - p).min(p)).unwrap_or(0);
        println!(
            "{name}\t{bi}\t{n}\t{}\t{}\t{first}\t{shift}\t{}\t{ship_m}\t{late_m}\t{best_m}",
            out.len(),
            runs.len(),
            apos.map(|p| p.to_string()).unwrap_or("-".into())
        );
    }
}

fn exact(inputs: &[(String, Vec<u8>, Vec<u8>, u32)], k: Kernels) {
    let (mut runs, mut stage) = (Vec::new(), Vec::new());
    let mut fails = 0;
    for (name, rle, out, crc) in inputs {
        let mut b = rle.clone();
        if crc_only(&mut b, &mut runs, &mut stage, k) != Ok(*crc) {
            fails += 1;
            eprintln!("FAIL crconly {name}");
        }
        for (an, arm) in ARMS.iter().take(4) {
            let mut b = rle.clone();
            let got = arm(&mut b, &mut runs, &mut stage, k).expect("arm");
            if got != *crc || b != *out {
                fails += 1;
                eprintln!("FAIL {an} {name}");
            }
        }
    }
    // synthetic: random run structures, including growth patterns up/down, and bad tails
    let mut seed = 0x9e3779b97f4a7c15u64;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut cases = 0;
    for _ in 0..20000 {
        let len = (rnd() % 3000) as usize;
        let mut o = Vec::with_capacity(len);
        while o.len() < len {
            let c = (rnd() % 4) as u8;
            let l = match rnd() % 6 {
                0 => 4,
                1 => 5,
                2 => (rnd() % 300) as usize,
                3 => 255 + (rnd() % 10) as usize,
                _ => 1 + (rnd() % 3) as usize,
            };
            o.extend(std::iter::repeat_n(c, l));
        }
        let rle = rle1_encode(&o);
        let want = crc::crc32(&o, k);
        for (an, arm) in ARMS.iter().take(4) {
            let mut b = rle.clone();
            let got = arm(&mut b, &mut runs, &mut stage, k).expect("arm");
            if got != want || b != o {
                fails += 1;
                eprintln!("FAIL {an} synthetic len {len}");
            }
        }
        // a run's 4 bytes at the end with no count must be refused by every arm
        let mut badv = rle.clone();
        badv.extend_from_slice(&[7, 7, 7, 7]);
        for (an, arm) in ARMS.iter().take(4) {
            let mut b = badv.clone();
            if arm(&mut b, &mut runs, &mut stage, k).is_ok() {
                fails += 1;
                eprintln!("FAIL {an} accepted unfinished run");
            }
        }
        cases += 1;
    }
    println!("exact: {} real blocks x 4 arms, {cases} synthetic x 4 arms (+ unfinished-run refusal): {fails} failures", inputs.len());
    assert_eq!(fails, 0);
}

fn bench(inputs: &[(String, Vec<u8>, Vec<u8>, u32)], k: Kernels, reps: usize) {
    // per corpus, per arm: total ns over the corpus's blocks, `reps` rotating repeats
    let mut corpora: Vec<&str> = inputs.iter().map(|x| x.0.as_str()).collect();
    corpora.dedup();
    let (mut runs, mut stage) = (Vec::new(), Vec::new());
    let mut b: Vec<u8> = Vec::new();
    println!("corpus\trep\tarm\tns");
    for rep in 0..reps {
        for ai in 0..ARMS.len() {
            let ai = (ai + rep) % ARMS.len();
            let (an, arm) = ARMS[ai];
            for c in &corpora {
                let mut tot = 0u128;
                for (_, rle, _, _) in inputs.iter().filter(|x| x.0 == *c) {
                    b.clear();
                    b.extend_from_slice(rle);
                    // stage as the decoder leaves `s.ll`: at least as large as the block
                    if stage.capacity() < rle.len() * 2 {
                        stage.reserve(rle.len() * 2);
                    }
                    let t = Instant::now();
                    let r = arm(&mut b, &mut runs, &mut stage, k).expect("arm");
                    tot += t.elapsed().as_nanos();
                    std::hint::black_box(r);
                }
                println!("{c}\t{rep}\t{an}\t{tot}");
            }
        }
    }
}

/// v2 instrument: runs found outside the clock; per block, every arm in rotating order on a
/// fresh copy, so drift and order fall on all arms alike; per repeat, per corpus, per arm totals
fn bench2(inputs: &[(String, Vec<u8>, Vec<u8>, u32)], k: Kernels, reps: usize) {
    let mut corpora: Vec<&str> = inputs.iter().map(|x| x.0.as_str()).collect();
    corpora.dedup();
    let pre: Vec<Vec<Run>> = inputs
        .iter()
        .map(|x| {
            let mut r = Vec::new();
            find_runs(&x.1, &mut r).unwrap();
            r
        })
        .collect();
    PRE.store(true, std::sync::atomic::Ordering::Relaxed);
    let arms: Vec<(&str, Arm)> = ARMS.iter().copied().filter(|a| a.0 != "find").collect();
    let mut stage: Vec<u8> = Vec::new();
    let mut b: Vec<u8> = Vec::new();
    let mut runs: Vec<Run> = Vec::new();
    println!("corpus\trep\tarm\tns");
    for rep in 0..reps {
        let mut tot = vec![vec![0u128; arms.len()]; corpora.len()];
        for (bi, (name, rle, out, crc)) in inputs.iter().enumerate() {
            let ci = corpora.iter().position(|c| c == name).unwrap();
            for o in 0..arms.len() {
                let ai = (o + rep + bi) % arms.len();
                b.clear();
                b.reserve(rle.len() + 4096);
                b.extend_from_slice(rle);
                if stage.capacity() < out.len().max(rle.len()) + 4096 {
                    stage.reserve(out.len().max(rle.len()) + 4096);
                }
                runs.clear();
                runs.extend_from_slice(&pre[bi]);
                let t = Instant::now();
                let r = arms[ai].1(&mut b, &mut runs, &mut stage, k).expect("arm");
                tot[ci][ai] += t.elapsed().as_nanos();
                assert_eq!(r, *crc);
            }
        }
        for (ci, c) in corpora.iter().enumerate() {
            for (ai, a) in arms.iter().enumerate() {
                println!("{c}\t{rep}\t{}\t{}", a.0, tot[ci][ai]);
            }
        }
    }
}
