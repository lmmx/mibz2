//! `hole_replay FILE TIER ROUNDS [--depth D] [--warmup W] [--every K] [--vm-pages]`
//! (research/explorations/paid-inversion-climb/map/harness.md)
//!
//! Kernel-level timing of the direct route's program blocks. It captures every program block
//! of FILE from the shipped decoder (`mibz2::hole_replay::capture`, one worker), then each
//! round runs three arms over all of them: `shipped` and `aa` (two instances of the shipped
//! code, the A/A control) and `cand` (`hole_replay::candidate::Candidate`). The arm order is
//! rotated a step each round and reversed every other cycle of three rounds (examples/ab.rs
//! `arm_order`). Every pass writes a fresh output: one new demand-zero mapping holding all the
//! blocks' bytes, faulted in by the arm's own stores and unmapped after the pass, outside the
//! timers.
//!
//! TIER R times construct + chase + finish (`Runs -> Output`); L times chase + finish
//! (`Links -> Output`, construction untimed just before); T times finish (`Tour -> Output`,
//! construction and chase untimed). A block's finish runs D plans after its own (default 4),
//! as the direct route parks a planned buffer until its destination is known.
//! Exactness: every finish must return the block's stored CRC, every arm's output must hash
//! the same, and the run stops otherwise. One JSON line a pass; the summary at the end is the
//! geometric mean of the paired per-round ratios to `shipped`, with a 95% Student-t interval.
use mibz2::hole_replay::{self as hr, candidate::Candidate, Block, Hole, Shipped};
use std::ffi::c_void;
use std::time::Instant;

extern "C" {
    fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32;
    fn prctl(option: i32, ...) -> i32;
    fn mmap(addr: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> i32;
}

/// A new private anonymous mapping: demand-zero pages, each faulted in by its first store, and
/// unmapped on drop. Not `vec![0; len]`: below glibc's 32 MiB dynamic mmap threshold a freed
/// region comes back from the heap already faulted in (a subsampled x1 pass, 27 MB, lost 43% of
/// its finish time from the third pass on, with no faults).
struct Fresh {
    p: *mut u8,
    len: usize,
}

impl Fresh {
    fn new(len: usize) -> Fresh {
        let len = len.max(1);
        // SAFETY: asks for a new mapping (PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS)
        // of `len` bytes that nothing else refers to; MAP_FAILED is checked below
        let p = unsafe { mmap(std::ptr::null_mut(), len, 3, 0x22, -1, 0) };
        assert!(p as isize != -1, "mmap of {len} bytes failed");
        Fresh { p: p.cast(), len }
    }

    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: `p` is a live mapping of `len` readable and writable bytes owned by `self`,
        // borrowed mutably for the slice's lifetime
        unsafe { std::slice::from_raw_parts_mut(self.p, self.len) }
    }
}

impl Drop for Fresh {
    fn drop(&mut self) {
        // SAFETY: unmaps exactly the mapping `new` made; no slice of it outlives `self`
        unsafe { munmap(self.p.cast(), self.len) };
    }
}

fn minflt() -> i64 {
    let mut r = [0i64; 18];
    // SAFETY: an out-parameter of the LP64 `struct rusage` (18 longs; ru_minflt is the 9th)
    unsafe { getrusage(0, &mut r) };
    r[8]
}

fn hash(b: &[u8]) -> u64 {
    let mut h = [1u64, 2, 3, 4];
    let mut it = b.chunks_exact(32);
    for c in &mut it {
        for (l, w) in h.iter_mut().zip(c.chunks_exact(8)) {
            let x = u64::from_le_bytes(w.try_into().unwrap());
            *l = (*l ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
        }
    }
    let mut t = b.len() as u64;
    for &x in it.remainder() {
        t = (t ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(13);
    }
    h.iter()
        .fold(t, |a, &l| (a ^ l).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(27))
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tier {
    R,
    L,
    T,
}

struct Pass {
    plan_ms: f64,
    finish_ms: f64,
    wall_ms: f64,
    minflt: i64,
    hash: u64,
    bad: usize,
}

fn pass<H: Hole>(
    body: &mut H,
    slots: &mut Vec<H::Slot>,
    blocks: &[Block],
    offs: &[usize],
    total: usize,
    tier: Tier,
    depth: usize,
) -> Pass {
    slots.resize_with(depth, Default::default);
    let f0 = minflt();
    let mut fresh = Fresh::new(total);
    let out = fresh.bytes();
    let (mut plan, mut fin, mut bad) = (0u128, 0u128, 0usize);
    let wall = Instant::now();
    let nb = blocks.len();
    for t in 0..nb + depth - 1 {
        if t < nb {
            let b = &blocks[t];
            let s = &mut slots[t % depth];
            let len = match tier {
                Tier::R => {
                    let c = Instant::now();
                    let len = body.construct(b, s).and_then(|()| body.chase(b, s));
                    plan += c.elapsed().as_nanos();
                    len
                }
                Tier::L => {
                    let ok = body.construct(b, s);
                    let c = Instant::now();
                    let len = ok.and_then(|()| body.chase(b, s));
                    plan += c.elapsed().as_nanos();
                    len
                }
                Tier::T => body.construct(b, s).and_then(|()| body.chase(b, s)),
            };
            bad += usize::from(len != Some(b.len));
        }
        if t + 1 >= depth {
            let j = t + 1 - depth;
            let b = &blocks[j];
            let dst = &mut out[offs[j]..offs[j] + b.len];
            let c = Instant::now();
            let crc = body.finish(&slots[j % depth], dst);
            fin += c.elapsed().as_nanos();
            bad += usize::from(crc != Some(b.crc));
        }
    }
    let wall_ms = wall.elapsed().as_secs_f64() * 1e3;
    let minflt = minflt() - f0;
    let hash = hash(&out[..total]);
    drop(fresh);
    Pass {
        plan_ms: plan as f64 * 1e-6,
        finish_ms: fin as f64 * 1e-6,
        wall_ms,
        minflt,
        hash,
        bad,
    }
}

fn arm_order(r: usize, n: usize) -> Vec<usize> {
    let mut o: Vec<usize> = (0..n).collect();
    o.rotate_left(r % n);
    if (r / n) % 2 == 1 {
        o.reverse();
    }
    o
}

const T95: [f64; 30] = [
    12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.160,
    2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086, 2.080, 2.074, 2.069, 2.064, 2.060, 2.056,
    2.052, 2.048, 2.045, 2.042,
];

/// geometric mean of paired ratios and its two-sided 95% Student-t interval
fn ratio_ci(num: &[f64], den: &[f64]) -> (f64, f64, f64) {
    let l: Vec<f64> = num.iter().zip(den).map(|(a, b)| (a / b).ln()).collect();
    let n = l.len() as f64;
    let m = l.iter().sum::<f64>() / n;
    if l.len() < 2 {
        return (m.exp(), f64::NAN, f64::NAN);
    }
    let sd = (l.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    let t = T95.get(l.len() - 2).copied().unwrap_or(1.96);
    let h = t * sd / n.sqrt();
    ((m).exp(), (m - h).exp(), (m + h).exp())
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let k = v.len();
    if k % 2 == 1 {
        v[k / 2]
    } else {
        (v[k / 2 - 1] + v[k / 2]) / 2.0
    }
}

fn opt(a: &mut Vec<String>, name: &str) -> Option<String> {
    let i = a.iter().position(|x| x == name)?;
    let v = a.remove(i + 1);
    a.remove(i);
    Some(v)
}

fn main() {
    let mut a: Vec<String> = std::env::args().collect();
    let depth: usize = opt(&mut a, "--depth").map_or(4, |x| x.parse().unwrap());
    let warmup: usize = opt(&mut a, "--warmup").map_or(1, |x| x.parse().unwrap());
    let every: usize = opt(&mut a, "--every").map_or(1, |x| x.parse().unwrap());
    let vm_pages = a.iter().position(|x| x == "--vm-pages").map(|i| a.remove(i)).is_some();
    if a.len() != 4 {
        eprintln!("usage: hole_replay FILE R|L|T ROUNDS [--depth D] [--warmup W] [--every K] [--vm-pages]");
        std::process::exit(2);
    }
    assert!(depth >= 1 && every >= 1);
    let tier = match a[2].as_str() {
        "R" => Tier::R,
        "L" => Tier::L,
        "T" => Tier::T,
        t => panic!("tier {t}: R, L or T"),
    };
    let rounds: usize = a[3].parse().unwrap();
    if !vm_pages {
        // PR_SET_THP_DISABLE: 4 KiB faults on the fresh outputs, as on the i9
        assert_eq!(unsafe { prctl(41, 1u64, 0u64, 0u64, 0u64) }, 0);
    }
    let data = std::fs::read(&a[1]).unwrap_or_else(|e| panic!("{}: {e}", a[1]));
    let c = Instant::now();
    let all = hr::capture(&data);
    let capture_ms = c.elapsed().as_secs_f64() * 1e3;
    let blocks: Vec<Block> = all.iter().step_by(every).cloned().collect();
    let mut offs = Vec::with_capacity(blocks.len());
    let mut total = 0;
    for b in &blocks {
        offs.push(total);
        total += b.len;
    }
    println!(
        "{{\"file\":\"{}\",\"tier\":\"{tier:?}\",\"depth\":{depth},\"every\":{every},\"programs\":{},\"blocks\":{},\
         \"bytes\":{total},\"n\":{},\"records\":{},\"capture_ms\":{capture_ms:.1},\"vm_pages\":{vm_pages}}}",
        a[1],
        all.len(),
        blocks.len(),
        blocks.iter().map(|b| b.n).sum::<usize>(),
        blocks.iter().map(|b| b.records.len()).sum::<usize>(),
    );
    let names = ["shipped", "aa", "cand"];
    let (mut s0, mut s1, mut c0) = (Shipped::default(), Shipped::default(), Candidate::default());
    let (mut l0, mut l1, mut lc) = (Vec::new(), Vec::new(), Vec::new());
    let mut rec: Vec<[(f64, f64, f64); 3]> = Vec::new();
    let mut reference = None;
    for r in 0..warmup + rounds {
        let timed = r >= warmup;
        let order = if timed { arm_order(r - warmup, 3) } else { vec![0, 1, 2] };
        let mut row = [(0.0, 0.0, 0.0); 3];
        for &i in &order {
            let p = match i {
                0 => pass(&mut s0, &mut l0, &blocks, &offs, total, tier, depth),
                1 => pass(&mut s1, &mut l1, &blocks, &offs, total, tier, depth),
                _ => pass(&mut c0, &mut lc, &blocks, &offs, total, tier, depth),
            };
            println!(
                "{{\"round\":{},\"arm\":\"{}\",\"warmup\":{},\"timed_ms\":{:.4},\"plan_ms\":{:.4},\"finish_ms\":{:.4},\
                 \"wall_ms\":{:.4},\"minflt\":{},\"hash\":\"{:016x}\",\"bad\":{}}}",
                r as isize - warmup as isize,
                names[i],
                !timed,
                p.plan_ms + p.finish_ms,
                p.plan_ms,
                p.finish_ms,
                p.wall_ms,
                p.minflt,
                p.hash,
                p.bad
            );
            assert_eq!(p.bad, 0, "{}: a block's length or CRC differs", names[i]);
            assert_eq!(*reference.get_or_insert(p.hash), p.hash, "{}: the output differs", names[i]);
            row[i] = (p.plan_ms + p.finish_ms, p.plan_ms, p.finish_ms);
        }
        if timed {
            rec.push(row);
        }
    }
    let col = |i: usize, k: usize| -> Vec<f64> {
        rec.iter()
            .map(|x| match k {
                0 => x[i].0,
                1 => x[i].1,
                _ => x[i].2,
            })
            .collect()
    };
    for (i, name) in names.iter().enumerate() {
        let mut line = format!(
            "# {name:8} timed {:9.3} ms (plan {:9.3}, finish {:9.3}) median of {}",
            median(col(i, 0)),
            median(col(i, 1)),
            median(col(i, 2)),
            rec.len()
        );
        if i > 0 {
            let (g, lo, hi) = ratio_ci(&col(i, 0), &col(0, 0));
            line += &format!("  ratio {g:.4} [{lo:.4}, {hi:.4}]");
            if tier != Tier::T {
                let (g, lo, hi) = ratio_ci(&col(i, 1), &col(0, 1));
                line += &format!("  plan {g:.4} [{lo:.4}, {hi:.4}]");
            }
            let (g, lo, hi) = ratio_ci(&col(i, 2), &col(0, 2));
            line += &format!("  finish {g:.4} [{lo:.4}, {hi:.4}]");
        }
        println!("{line}");
    }
}
