//! Production-kernel ablation probe for the LONG visit (research; lives in a scratch worktree of
//! origin/master built by `setup_worktree.py`, never in src/).
//!
//! Input: prog.dump (the real `Program` of every Open block, captured on the public route).
//! Every stream edits only the CODE TAPE or the per-code tables; the kernel that runs is the
//! production `spell_program_page` (build A) or the pre-P6 `Program::spell` (build B).
//!
//! usage: lv_probe prog.dump MODE [reps]
//!   MODE = verify | warm | fresh | cold | crc | dump
use mibz2::open::out_tail_tour::program::{lv_build, lv_emit, lv_finish, LvProg};
use std::time::Instant;

const LONG: u8 = 255;
extern "C" {
    fn mmap(a: *mut u8, l: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut u8;
    fn munmap(a: *mut u8, l: usize) -> i32;
}

struct Blk {
    scratch: Vec<u8>,
    segs: Vec<(u16, u16, u16)>,
    next: Vec<u16>,
    slots: Vec<[u8; 16]>,
    widths: Vec<u8>,
    long: Vec<u8>,
    len: usize,
}
fn u32at(d: &[u8], i: &mut usize) -> usize {
    let v = u32::from_le_bytes(d[*i..*i + 4].try_into().unwrap());
    *i += 4;
    v as usize
}
fn u16at(d: &[u8], i: &mut usize) -> u16 {
    let v = u16::from_le_bytes(d[*i..*i + 2].try_into().unwrap());
    *i += 2;
    v
}
fn load(path: &str) -> Vec<Blk> {
    let d = std::fs::read(path).unwrap();
    let (mut i, mut out) = (0, vec![]);
    while i < d.len() {
        let len = u32at(&d, &mut i);
        let sl = u32at(&d, &mut i);
        let scratch = d[i..i + sl].to_vec();
        i += sl;
        let ns = u32at(&d, &mut i);
        let segs = (0..ns).map(|_| (u16at(&d, &mut i), u16at(&d, &mut i), u16at(&d, &mut i))).collect();
        let np = u32at(&d, &mut i);
        let next = (0..np).map(|_| u16at(&d, &mut i)).collect();
        let nsl = u32at(&d, &mut i);
        let slots = (0..nsl).map(|k| d[i + 16 * k..i + 16 * k + 16].try_into().unwrap()).collect();
        i += 16 * nsl;
        let nw = u32at(&d, &mut i);
        let widths = d[i..i + nw].to_vec();
        i += nw;
        let nl = u32at(&d, &mut i);
        let long = d[i..i + nl].to_vec();
        i += nl;
        out.push(Blk { scratch, segs, next, slots, widths, long, len });
    }
    out
}
fn codes(b: &Blk) -> Vec<u16> {
    let mut v = vec![];
    for &(first, last, count) in &b.segs {
        let mut p = first;
        loop {
            let words = if p == last { count as usize } else { 256 };
            let s = b.scratch.len() - (usize::from(p) + 1) * 512;
            for k in 0..words {
                v.push(u16::from_le_bytes([b.scratch[s + 2 * k], b.scratch[s + 2 * k + 1]]));
            }
            if p == last {
                break;
            }
            p = b.next[usize::from(p)];
        }
    }
    v
}
/// flat tape: page p at scratch.len()-(p+1)*512, single segment
fn tape(c: &[u16]) -> (Vec<u8>, Vec<(u16, u16, u16)>, Vec<u16>) {
    let pages = (c.len() + 255) / 256;
    let mut s = vec![0u8; pages * 512];
    for (p, ch) in c.chunks(256).enumerate() {
        let st = s.len() - (p + 1) * 512;
        for (k, &w) in ch.iter().enumerate() {
            s[st + 2 * k..st + 2 * k + 2].copy_from_slice(&w.to_le_bytes());
        }
    }
    let last = (c.len() - 1) % 256 + 1;
    let mut next: Vec<u16> = (1..=pages as u16).collect();
    *next.last_mut().unwrap() = u16::MAX;
    (s, vec![(0, (pages - 1) as u16, last as u16)], next)
}
fn lenof(b: &Blk, w: u16) -> usize {
    let wd = b.widths[usize::from(w)];
    if wd == LONG {
        let s = &b.slots[usize::from(w)];
        (u32::from_le_bytes(s[4..8].try_into().unwrap()) - u32::from_le_bytes(s[..4].try_into().unwrap())) as usize
    } else {
        usize::from(wd)
    }
}
/// Candidate (research only): one-pass uniform 64 B dispatch. Every code copies 64 B from
/// `buf[off..]` (short words: their 16 B slot, long words: the tape) and advances by `len`;
/// only len > 64 takes a (rare, cold) extension loop. No LONG test, no width load, no slot/tape fork.
#[target_feature(enable = "avx2")]
unsafe fn spell_u64(codes: &[u16], tab: &[(u32, u32)], buf: *const u8, dst0: *mut u8) -> usize {
    use std::arch::x86_64::*;
    let mut d = dst0;
    for &w in codes {
        let (o, l) = *tab.get_unchecked(usize::from(w));
        let s = buf.add(o as usize);
        let v0 = _mm256_loadu_si256(s as *const __m256i);
        let v1 = _mm256_loadu_si256(s.add(32) as *const __m256i);
        _mm256_storeu_si256(d as *mut __m256i, v0);
        _mm256_storeu_si256(d.add(32) as *mut __m256i, v1);
        if l > 64 {
            let mut i = 64usize;
            while i < l as usize {
                let v = _mm256_loadu_si256(s.add(i) as *const __m256i);
                _mm256_storeu_si256(d.add(i) as *mut __m256i, v);
                i += 32;
            }
        }
        d = d.add(l as usize);
    }
    d.offset_from(dst0) as usize
}
struct Stream {
    name: &'static str,
    prog: LvProg,
    scratch: Vec<u8>,
    out: usize,
    visits: usize,
    codes: usize,
}
fn mk(name: &'static str, b: &Blk, c: &[u16], slots: Vec<[u8; 16]>, widths: Vec<u8>) -> Stream {
    let (scratch, segs, next) = tape(c);
    let bb = Blk { scratch: vec![], segs: vec![], next: vec![], slots: slots.clone(), widths: widths.clone(), long: vec![], len: 0 };
    let out: usize = c.iter().map(|&w| lenof(&bb, w)).sum();
    let visits = c.iter().filter(|&&w| widths[usize::from(w)] == LONG).count();
    let _ = b;
    Stream { name, prog: lv_build(segs, next, slots, widths, b.long.clone(), out), scratch, out, visits, codes: c.len() }
}
fn streams(b: &Blk, all: bool) -> Vec<Stream> {
    let c = codes(b);
    let is_long = |w: u16| b.widths[usize::from(w)] == LONG;
    let mut v = vec![mk("real", b, &c, b.slots.clone(), b.widths.clone())];
    if !all {
        return v;
    }
    let sh: Vec<u16> = c.iter().copied().filter(|&w| !is_long(w)).collect();
    let lg: Vec<u16> = c.iter().copied().filter(|&w| is_long(w)).collect();
    v.push(mk("short", b, &sh, b.slots.clone(), b.widths.clone()));
    v.push(mk("long", b, &lg, b.slots.clone(), b.widths.clone()));
    let mut so = vec![];
    for ch in c.chunks(256) {
        so.extend(ch.iter().copied().filter(|&w| !is_long(w)));
        so.extend(ch.iter().copied().filter(|&w| is_long(w)));
    }
    v.push(mk("sorted", b, &so, b.slots.clone(), b.widths.clone()));
    // hot: every LONG word re-pointed at the tape prefix, same length
    let mut hs = b.slots.clone();
    for (w, s) in hs.iter_mut().enumerate() {
        if b.widths[w] == LONG {
            let l = u32::from_le_bytes(s[4..8].try_into().unwrap()) - u32::from_le_bytes(s[..4].try_into().unwrap());
            s[..4].copy_from_slice(&0u32.to_le_bytes());
            s[4..8].copy_from_slice(&l.to_le_bytes());
        }
    }
    v.push(mk("hot", b, &c, hs, b.widths.clone()));
    // exact16: every LONG word clamped to its first 16 B (still the LONG path, 16 B copy)
    let mut es = b.slots.clone();
    for (w, s) in es.iter_mut().enumerate() {
        if b.widths[w] == LONG {
            let st = u32::from_le_bytes(s[..4].try_into().unwrap());
            s[4..8].copy_from_slice(&(st + 16).to_le_bytes());
        }
    }
    v.push(mk("clamp16", b, &c, es, b.widths.clone()));
    // same-length control for the clamp: every LONG word 64 B
    let mut e64 = b.slots.clone();
    for (w, s) in e64.iter_mut().enumerate() {
        if b.widths[w] == LONG {
            let st = u32::from_le_bytes(s[..4].try_into().unwrap()).min(b.long.len() as u32 - 64);
            s[..4].copy_from_slice(&st.to_le_bytes());
            s[4..8].copy_from_slice(&(st + 64).to_le_bytes());
        }
    }
    v.push(mk("fix64", b, &c, e64, b.widths.clone()));
    // sorted64 / per / per64: the lower bound with no data-dependent branch at all, and the entry
    // branch alone (LONGs at evenly spaced positions: a period-~16 pattern a history predictor learns)
    let mut e64b = b.slots.clone();
    for (w, s) in e64b.iter_mut().enumerate() {
        if b.widths[w] == LONG {
            let st = u32::from_le_bytes(s[..4].try_into().unwrap()).min(b.long.len() as u32 - 64);
            s[..4].copy_from_slice(&st.to_le_bytes());
            s[4..8].copy_from_slice(&(st + 64).to_le_bytes());
        }
    }
    v.push(mk("sorted64", b, &so, e64b.clone(), b.widths.clone()));
    let (mut pe, mut si, mut li, mut acc) = (vec![], 0usize, 0usize, 0usize);
    let tot = sh.len() + lg.len();
    for _ in 0..tot {
        acc += lg.len();
        if acc >= tot && li < lg.len() {
            acc -= tot;
            pe.push(lg[li]);
            li += 1;
        } else if si < sh.len() {
            pe.push(sh[si]);
            si += 1;
        } else {
            pe.push(lg[li]);
            li += 1;
        }
    }
    v.push(mk("per", b, &pe, b.slots.clone(), b.widths.clone()));
    v.push(mk("per64", b, &pe, e64b, b.widths.clone()));
    // head of the shorts with advance 1 vs 16 (stores: excess + line splits vs aligned exact)
    let hd: Vec<u16> = sh.iter().copied().take(30_000).collect();
    v.push(mk("sh_head", b, &hd, b.slots.clone(), b.widths.clone()));
    let w16: Vec<u8> = b.widths.iter().map(|&x| if x == LONG { x } else { 16 }).collect();
    v.push(mk("sh16_head", b, &hd, b.slots.clone(), w16));
    v
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut blocks = load(&a[1]);
    if let Ok(n) = std::env::var("LV_MAX") {
        // evenly strided sample of n blocks (distinct chunks hold ~600 Open blocks)
        let n: usize = n.parse().unwrap();
        let stride = (blocks.len() / n).max(1);
        blocks = blocks.into_iter().enumerate().filter(|(i, _)| i % stride == 0).map(|(_, b)| b).take(n).collect();
    }
    let mode = a[2].as_str();
    let reps: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(15);
    let tag = |s: &Stream| s.name;
    if mode == "u64" {
        let mut sums = [0u64; 4];
        for (bi, b) in blocks.iter().enumerate() {
            let c = codes(b);
            let mut buf = b.long.clone();
            let base = buf.len();
            for s in &b.slots {
                buf.extend_from_slice(s);
            }
            buf.extend_from_slice(&[0u8; 128]);
            let tab: Vec<(u32, u32)> = (0..b.widths.len())
                .map(|w| {
                    if b.widths[w] == LONG {
                        let st = u32::from_le_bytes(b.slots[w][..4].try_into().unwrap());
                        let en = u32::from_le_bytes(b.slots[w][4..8].try_into().unwrap());
                        (st, en - st)
                    } else {
                        ((base + 16 * w) as u32, u32::from(b.widths[w]))
                    }
                })
                .collect();
            let s = &streams(b, false)[0];
            let mut dp = vec![0u8; s.out + 8192];
            let mut du = vec![0u8; s.out + 8192];
            let n = lv_emit(&s.prog, &s.scratch, &mut dp, false).unwrap();
            let nu = unsafe { spell_u64(&c, &tab, buf.as_ptr(), du.as_mut_ptr()) };
            assert_eq!(n, nu);
            assert_eq!(&dp[..n], &du[..n], "u64 bytes block {bi}");
            let (mut mp, mut mu) = (u64::MAX, u64::MAX);
            let (mut fp, mut fu) = (u64::MAX, u64::MAX);
            for rep in 0..reps {
                let t = Instant::now();
                std::hint::black_box(lv_emit(&s.prog, &s.scratch, &mut dp, false));
                mp = mp.min(t.elapsed().as_nanos() as u64);
                let t = Instant::now();
                std::hint::black_box(unsafe { spell_u64(&c, &tab, buf.as_ptr(), du.as_mut_ptr()) });
                mu = mu.min(t.elapsed().as_nanos() as u64);
                unsafe {
                    let len = (s.out + 8192 + 4095) & !4095;
                    let swap = std::env::var("LV_SWAP").is_ok() || rep % 2 == 1; // ABBA: both kernels get both positions
                    for pass in 0..2 {
                        let prod = (pass == 0) != swap;
                        let p = mmap(std::ptr::null_mut(), len, 3, 0x22, -1, 0);
                        let t = Instant::now();
                        if prod {
                            std::hint::black_box(lv_emit(&s.prog, &s.scratch, std::slice::from_raw_parts_mut(p, len), false));
                            fp = fp.min(t.elapsed().as_nanos() as u64);
                        } else {
                            std::hint::black_box(spell_u64(&c, &tab, buf.as_ptr(), p));
                            fu = fu.min(t.elapsed().as_nanos() as u64);
                        }
                        munmap(p, len);
                    }
                }
            }
            sums[0] += mp; sums[1] += mu; sums[2] += fp; sums[3] += fu;
        }
        println!("u64\twarm production {:.2} ms\twarm u64 {:.2} ms\tfresh production {:.2} ms\tfresh u64 {:.2} ms", sums[0] as f64 / 1e6, sums[1] as f64 / 1e6, sums[2] as f64 / 1e6, sums[3] as f64 / 1e6);
        return;
    }
    if mode == "mt" {
        // 4 threads, ONE fresh contiguous mapping (decode_parallel's shape): production vs uniform-64
        struct Job { s: Stream, c: Vec<u16>, tab: Vec<(u32, u32)>, buf: Vec<u8>, off: usize }
        let mut jobs: Vec<Job> = vec![];
        let mut off = 0usize;
        for b in &blocks {
            let c = codes(b);
            let mut buf = b.long.clone();
            let base = buf.len();
            for s in &b.slots { buf.extend_from_slice(s); }
            buf.extend_from_slice(&[0u8; 128]);
            let tab: Vec<(u32, u32)> = (0..b.widths.len()).map(|w| if b.widths[w] == LONG {
                let st = u32::from_le_bytes(b.slots[w][..4].try_into().unwrap());
                let en = u32::from_le_bytes(b.slots[w][4..8].try_into().unwrap());
                (st, en - st) } else { ((base + 16 * w) as u32, u32::from(b.widths[w])) }).collect();
            let s = streams(b, false).remove(0);
            let o = off; off += s.out;
            jobs.push(Job { s, c, tab, buf, off: o });
        }
        let total = off + 1_000_000;
        let nt = 4usize;
        let run = |kernel_u64: bool, fresh_map: Option<*mut u8>| -> u64 {
            let p = match fresh_map { Some(p) => p, None => unsafe { mmap(std::ptr::null_mut(), total, 3, 0x22, -1, 0) } };
            let pa = p as usize;
            let t0 = Instant::now();
            std::thread::scope(|sc| {
                for t in 0..nt {
                    let jobs = &jobs;
                    sc.spawn(move || {
                        let mut i = t;
                        while i < jobs.len() {
                            let j = &jobs[i];
                            let base = (pa + j.off) as *mut u8;
                            if kernel_u64 {
                                std::hint::black_box(unsafe { spell_u64(&j.c, &j.tab, j.buf.as_ptr(), base) });
                            } else {
                                let dst = unsafe { std::slice::from_raw_parts_mut(base, total - j.off) };
                                std::hint::black_box(lv_emit(&j.s.prog, &j.s.scratch, dst, false));
                            }
                            i += nt;
                        }
                    });
                }
            });
            let e = t0.elapsed().as_nanos() as u64;
            if fresh_map.is_none() { unsafe { munmap(p, total); } }
            e
        };
        let (mut fp, mut fu, mut wp, mut wu) = (u64::MAX, u64::MAX, u64::MAX, u64::MAX);
        let warm_map = unsafe { mmap(std::ptr::null_mut(), total, 3, 0x22, -1, 0) };
        unsafe { std::ptr::write_bytes(warm_map, 1, total); }
        for rep in 0..reps {
            for pass in 0..2 {
                let u = (pass == 0) == (rep % 2 == 1);
                let e = run(u, None);
                if u { fu = fu.min(e) } else { fp = fp.min(e) }
                let e = run(u, Some(warm_map));
                if u { wu = wu.min(e) } else { wp = wp.min(e) }
            }
        }
        println!("mt{nt}\tfresh production {:.2} ms\tfresh u64 {:.2} ms\twarm production {:.2} ms\twarm u64 {:.2} ms", fp as f64 / 1e6, fu as f64 / 1e6, wp as f64 / 1e6, wu as f64 / 1e6);
        return;
    }
    if mode == "once" {
        // one block, one stream, one spell: for callgrind (instructions / simulated mispredicts)
        let (bi, want) = (a[3].parse::<usize>().unwrap(), a[4].as_str());
        let ss = streams(&blocks[bi], true);
        let s = ss.iter().find(|s| s.name == want).unwrap();
        let mut dst = vec![0u8; s.out + 8192];
        std::hint::black_box(lv_emit(&s.prog, &s.scratch, &mut dst, false));
        println!("once {bi} {want} codes {} visits {} out {}", s.codes, s.visits, s.out);
        return;
    }
    let mut sweep = vec![1u8; 64 << 20];
    let mut tot: std::collections::BTreeMap<&'static str, (u64, u64, u64, u64)> = Default::default();
    for (bi, b) in blocks.iter().enumerate() {
        let mut ss = streams(b, mode != "verify" && mode != "crc");
        if let Ok(only) = std::env::var("LV_ONLY") {
            // one stream per process, for `perf stat` (counter deltas between streams = per-visit counters)
            ss.retain(|s| s.name == only);
        }
        if mode == "verify" {
            // production finish() on the original layout vs my rebuilt flat tape: same bytes, same CRC
            let orig = lv_build(b.segs.clone(), b.next.clone(), b.slots.clone(), b.widths.clone(), b.long.clone(), b.len);
            let mut d0 = vec![0u8; b.len];
            let c0 = lv_finish(&orig, &b.scratch, &mut d0).unwrap();
            let s = &ss[0];
            let mut d1 = vec![0u8; s.out + 8192];
            let n = lv_emit(&s.prog, &s.scratch, &mut d1, true).unwrap();
            assert_eq!(n, b.len, "block {bi}");
            assert_eq!(&d1[..n], &d0[..], "block {bi} bytes");
            println!("{bi}\tlen {}\tcrc {c0:08x}\tcodes {}\tvisits {}", b.len, s.codes, s.visits);
            continue;
        }
        // interleave the streams inside each rep so slow drift of the (shared) VM hits all alike
        let mut dsts: Vec<Vec<u8>> = ss.iter().map(|s| vec![0u8; s.out + 8192]).collect();
        let mut mins = vec![u64::MAX; ss.len()];
        let mut minf = vec![u64::MAX; ss.len()];
        for (s, d) in ss.iter().zip(dsts.iter_mut()) {
            let _ = lv_emit(&s.prog, &s.scratch, d, mode == "crc");
        }
        for _ in 0..reps {
            for (k, s) in ss.iter().enumerate() {
                let dst = &mut dsts[k];
                let ns = match mode {
                    "pair" => {
                        let t = Instant::now();
                        std::hint::black_box(lv_emit(&s.prog, &s.scratch, dst, false));
                        let w = t.elapsed().as_nanos() as u64;
                        unsafe {
                            let len = (s.out + 8192 + 4095) & !4095;
                            let p = mmap(std::ptr::null_mut(), len, 3, 0x22, -1, 0);
                            let sl = std::slice::from_raw_parts_mut(p, len);
                            let t = Instant::now();
                            std::hint::black_box(lv_emit(&s.prog, &s.scratch, sl, false));
                            minf[k] = minf[k].min(t.elapsed().as_nanos() as u64);
                            munmap(p, len);
                        }
                        w
                    }
                    "crc" => {
                        let t = Instant::now();
                        std::hint::black_box(lv_emit(&s.prog, &s.scratch, dst, true));
                        minf[k] = minf[k].min(t.elapsed().as_nanos() as u64);
                        let t = Instant::now();
                        std::hint::black_box(lv_emit(&s.prog, &s.scratch, dst, false));
                        t.elapsed().as_nanos() as u64
                    }
                    "warm" => {
                        let t = Instant::now();
                        std::hint::black_box(lv_emit(&s.prog, &s.scratch, dst, false));
                        t.elapsed().as_nanos() as u64
                    }
                    "cold" => {
                        let mut x = 0u8;
                        for q in (0..sweep.len()).step_by(64) {
                            sweep[q] = sweep[q].wrapping_add(1);
                            x ^= sweep[q];
                        }
                        std::hint::black_box(x);
                        let t = Instant::now();
                        std::hint::black_box(lv_emit(&s.prog, &s.scratch, dst, false));
                        let c = t.elapsed().as_nanos() as u64;
                        let t = Instant::now(); // immediately again: warm, same process, same moment
                        std::hint::black_box(lv_emit(&s.prog, &s.scratch, dst, false));
                        minf[k] = minf[k].min(t.elapsed().as_nanos() as u64);
                        c
                    }
                    "fresh" => unsafe {
                        let len = (s.out + 8192 + 4095) & !4095;
                        let p = mmap(std::ptr::null_mut(), len, 3, 0x22, -1, 0);
                        assert!(!p.is_null() && p as isize != -1);
                        let sl = std::slice::from_raw_parts_mut(p, len);
                        let t = Instant::now();
                        std::hint::black_box(lv_emit(&s.prog, &s.scratch, sl, false));
                        let e = t.elapsed().as_nanos() as u64;
                        munmap(p, len);
                        e
                    },
                    _ => panic!("mode"),
                };
                mins[k] = mins[k].min(ns);
            }
        }
        for (k, s) in ss.iter().enumerate() {
            println!("B\t{bi}\t{}\t{}\t{}\t{}\t{}", s.name, mins[k], s.codes, s.visits, s.out);
            if mode == "pair" || mode == "crc" || mode == "cold" {
                println!("B\t{bi}\t{}@fresh\t{}\t{}\t{}\t{}", s.name, minf[k], s.codes, s.visits, s.out);
            }
            let e = tot.entry(tag(s)).or_default();
            e.0 += mins[k];
            e.1 += s.codes as u64;
            e.2 += s.visits as u64;
            e.3 += s.out as u64;
        }
        if bi % 40 == 0 {
            eprintln!("block {bi}");
        }
    }
    if mode == "verify" {
        return;
    }
    println!("# mode={mode} reps={reps} blocks={} (sums over blocks of min-of-reps)", blocks.len());
    println!("stream\tns_total\tcodes\tlong_visits\tout_bytes");
    for (k, v) in &tot {
        println!("{k}\t{}\t{}\t{}\t{}", v.0, v.1, v.2, v.3);
    }
}
