//! Registered i9 PMU split of the LONG visit on the production spelling kernel (research only).
//!
//! Built by `run.sh` inside a throwaway worktree of the v0.5.35 source, after the research hooks of
//! `../setup_worktree.py` are applied (they expose `Program` and `Program::emit` without touching
//! the repository's `src/`). The kernel that runs is the production `spell_program_page`
//! (default build) or the 0.5.34 `Program::spell` (build without `spell-inline-long`); only the
//! CODE TAPE or the per-code tables are edited to make the streams below.
//!
//!   lv_pmu DUMP count-warm  STREAM REPS   per-block back-to-back reps on a pre-touched buffer
//!   lv_pmu DUMP count-fresh STREAM REPS   a new mmap per block-rep, first touch inside the bracket
//!   lv_pmu DUMP time        -      REPS   interleaved per-block minima, warm and fresh, all streams
//!   lv_pmu DUMP verify      -      -      the flat tape reproduces the production bytes and CRC
//!
//! The `count-*` modes bracket the measured region with `perf stat --delay=-1 --control fifo`
//! (env LV_PERF_CTL / LV_PERF_ACK), so loading the dump and building the streams are never counted.
//! Env LV_MAX=N takes an evenly strided sample of N blocks.
use mibz2::open::out_tail_tour::program::{lv_build, lv_emit, lv_finish, LvProg};
use std::io::{BufRead, Write};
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
/// flat tape: page p at scratch.len()-(p+1)*512, one segment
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
fn slot_range(s: &[u8; 16]) -> (u32, u32) {
    (u32::from_le_bytes(s[..4].try_into().unwrap()), u32::from_le_bytes(s[4..8].try_into().unwrap()))
}
struct Stream {
    name: &'static str,
    prog: LvProg,
    scratch: Vec<u8>,
    out: usize,
    long_out: usize,
    visits: usize,
    codes: usize,
}
fn mk(name: &'static str, b: &Blk, c: &[u16], slots: Vec<[u8; 16]>, widths: Vec<u8>) -> Stream {
    let (scratch, segs, next) = tape(c);
    let (mut out, mut long_out, mut visits) = (0usize, 0usize, 0usize);
    for &w in c {
        let w = usize::from(w);
        if widths[w] == LONG {
            let (s, e) = slot_range(&slots[w]);
            out += (e - s) as usize;
            long_out += (e - s) as usize;
            visits += 1;
        } else {
            out += usize::from(widths[w]);
        }
    }
    Stream { name, prog: lv_build(segs, next, slots, widths, b.long.clone(), out), scratch, out, long_out, visits, codes: c.len() }
}
const ALL: [&str; 8] = ["short", "real", "long", "sorted", "sorted64", "hot", "per", "fix64"];
/// the streams named in `want` (all if empty), each built by editing only the tape or the tables
fn streams(b: &Blk, want: &[&str]) -> Vec<Stream> {
    let c = codes(b);
    let is_long = |w: u16| b.widths[usize::from(w)] == LONG;
    let on = |n: &str| want.is_empty() || want.contains(&n);
    let sh: Vec<u16> = c.iter().copied().filter(|&w| !is_long(w)).collect();
    let lg: Vec<u16> = c.iter().copied().filter(|&w| is_long(w)).collect();
    let fixed = |len: u32, to_prefix: bool| {
        let mut s = b.slots.clone();
        for (w, sl) in s.iter_mut().enumerate() {
            if b.widths[w] == LONG {
                let (st, en) = slot_range(sl);
                let st = if to_prefix { 0 } else { st.min(b.long.len() as u32 - len.max(en - st)) };
                let l = if len == 0 { en - st.min(en) } else { len };
                let (st, l) = if to_prefix && len == 0 { (0, en - slot_range(sl).0) } else { (st, l) };
                sl[..4].copy_from_slice(&st.to_le_bytes());
                sl[4..8].copy_from_slice(&(st + l).to_le_bytes());
            }
        }
        s
    };
    let mut v = vec![];
    for &n in &ALL {
        if !on(n) {
            continue;
        }
        v.push(match n {
            "short" => mk(n, b, &sh, b.slots.clone(), b.widths.clone()),
            "real" => mk(n, b, &c, b.slots.clone(), b.widths.clone()),
            "long" => mk(n, b, &lg, b.slots.clone(), b.widths.clone()),
            "sorted" | "sorted64" => {
                let mut so = vec![];
                for ch in c.chunks(256) {
                    so.extend(ch.iter().copied().filter(|&w| !is_long(w)));
                    so.extend(ch.iter().copied().filter(|&w| is_long(w)));
                }
                mk(n, b, &so, if n == "sorted" { b.slots.clone() } else { fixed(64, false) }, b.widths.clone())
            }
            "hot" => mk(n, b, &c, fixed(0, true), b.widths.clone()),
            "fix64" => mk(n, b, &c, fixed(64, false), b.widths.clone()),
            "per" => {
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
                mk(n, b, &pe, b.slots.clone(), b.widths.clone())
            }
            _ => unreachable!(),
        });
    }
    v
}

struct Ctl {
    ctl: Option<std::fs::File>,
    ack: Option<std::io::BufReader<std::fs::File>>,
}
impl Ctl {
    fn open() -> Self {
        match (std::env::var("LV_PERF_CTL"), std::env::var("LV_PERF_ACK")) {
            (Ok(c), Ok(a)) => Ctl {
                ctl: Some(std::fs::OpenOptions::new().write(true).open(c).expect("open ctl fifo")),
                ack: Some(std::io::BufReader::new(std::fs::File::open(a).expect("open ack fifo"))),
            },
            _ => Ctl { ctl: None, ack: None },
        }
    }
    fn send(&mut self, cmd: &[u8]) {
        if let (Some(c), Some(a)) = (&mut self.ctl, &mut self.ack) {
            c.write_all(cmd).expect("write ctl");
            c.flush().expect("flush ctl");
            let mut line = String::new();
            let _ = a.read_line(&mut line);
        }
    }
}

fn fresh<R>(len: usize, f: impl FnOnce(&mut [u8]) -> R) -> R {
    let len = (len + 4095) & !4095;
    // SAFETY: anonymous private mapping of `len` bytes, owned here, unmapped before return;
    // the slice does not escape `f`.
    unsafe {
        let p = mmap(std::ptr::null_mut(), len, 3, 0x22, -1, 0);
        assert!(p as isize != -1, "mmap failed");
        let r = f(std::slice::from_raw_parts_mut(p, len));
        munmap(p, len);
        r
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut blocks = load(&a[1]);
    if let Ok(n) = std::env::var("LV_MAX") {
        let n: usize = n.parse().unwrap();
        let stride = (blocks.len() / n).max(1);
        blocks = blocks.into_iter().enumerate().filter(|(i, _)| i % stride == 0).map(|(_, b)| b).take(n).collect();
    }
    let mode = a[2].as_str();
    let reps: usize = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(5);
    match mode {
        "verify" => {
            for (bi, b) in blocks.iter().enumerate() {
                let orig = lv_build(b.segs.clone(), b.next.clone(), b.slots.clone(), b.widths.clone(), b.long.clone(), b.len);
                let mut d0 = vec![0u8; b.len];
                let crc = lv_finish(&orig, &b.scratch, &mut d0).unwrap();
                let s = &streams(b, &["real"])[0];
                let mut d1 = vec![0u8; s.out + 8192];
                let n = lv_emit(&s.prog, &s.scratch, &mut d1, true).unwrap();
                assert_eq!(n, b.len, "block {bi}");
                assert_eq!(&d1[..n], &d0[..], "block {bi} bytes");
                println!("{bi}\t{}\t{crc:08x}\t{}\t{}", b.len, s.codes, s.visits);
            }
        }
        "count-warm" | "count-fresh" => {
            let want = a[3].as_str();
            let ss: Vec<Stream> = blocks.iter().map(|b| streams(b, &[want]).remove(0)).collect();
            let mut dsts: Vec<Vec<u8>> = ss.iter().map(|s| vec![1u8; s.out + 8192]).collect();
            for (s, d) in ss.iter().zip(dsts.iter_mut()) {
                let _ = lv_emit(&s.prog, &s.scratch, d, false);
            }
            let mut ctl = Ctl::open();
            let t0 = Instant::now();
            if mode == "count-warm" {
                ctl.send(b"enable\n");
                for (s, d) in ss.iter().zip(dsts.iter_mut()) {
                    for _ in 0..reps {
                        std::hint::black_box(lv_emit(&s.prog, &s.scratch, d, false));
                    }
                }
                ctl.send(b"disable\n");
            } else {
                for s in &ss {
                    for _ in 0..reps {
                        fresh(s.out + 8192, |d| {
                            ctl.send(b"enable\n");
                            std::hint::black_box(lv_emit(&s.prog, &s.scratch, d, false));
                            ctl.send(b"disable\n");
                        });
                    }
                }
            }
            let sec = t0.elapsed().as_secs_f64();
            let tot = |f: fn(&Stream) -> usize| ss.iter().map(f).sum::<usize>();
            println!(
                "{{\"mode\":\"{mode}\",\"stream\":\"{want}\",\"reps\":{reps},\"blocks\":{},\"codes\":{},\"visits\":{},\"out_bytes\":{},\"long_bytes\":{},\"region_s\":{sec:.4}}}",
                ss.len(), tot(|s| s.codes), tot(|s| s.visits), tot(|s| s.out), tot(|s| s.long_out)
            );
        }
        "time" => {
            // interleaved per rep so slow drift hits every stream alike; min per block and stream
            println!("block\tstream\twarm_ns\tfresh_ns\tcodes\tvisits\tout_bytes\tlong_bytes");
            for (bi, b) in blocks.iter().enumerate() {
                let ss = streams(b, &[]);
                let mut dsts: Vec<Vec<u8>> = ss.iter().map(|s| vec![1u8; s.out + 8192]).collect();
                let (mut w, mut f) = (vec![u64::MAX; ss.len()], vec![u64::MAX; ss.len()]);
                for (s, d) in ss.iter().zip(dsts.iter_mut()) {
                    let _ = lv_emit(&s.prog, &s.scratch, d, false);
                }
                for rep in 0..reps {
                    for k in 0..ss.len() {
                        let k = if rep % 2 == 0 { k } else { ss.len() - 1 - k };
                        let s = &ss[k];
                        let t = Instant::now();
                        std::hint::black_box(lv_emit(&s.prog, &s.scratch, &mut dsts[k], false));
                        w[k] = w[k].min(t.elapsed().as_nanos() as u64);
                        let e = fresh(s.out + 8192, |d| {
                            let t = Instant::now();
                            std::hint::black_box(lv_emit(&s.prog, &s.scratch, d, false));
                            t.elapsed().as_nanos() as u64
                        });
                        f[k] = f[k].min(e);
                    }
                }
                for (k, s) in ss.iter().enumerate() {
                    println!("{bi}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", s.name, w[k], f[k], s.codes, s.visits, s.out, s.long_out);
                }
            }
        }
        _ => panic!("mode"),
    }
}
