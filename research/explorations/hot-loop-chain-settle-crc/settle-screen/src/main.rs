//! hot-loop-chain-settle-crc: copied-kernel screen of Open's page settlement (RLE1 check,
//! expansion and CRC-32) on every `PageSettlement::<true>::settle` call of the 233 Open blocks
//! of Wikidata x4, replayed from a capture (`../capture.patch`, env SETTLE_DUMP).
//!
//!   settle-screen stats DUMP
//!   settle-screen screen DUMP ROUNDS ARMS          (ARMS comma-separated, first is the baseline A)
//!   settle-screen crc FILE.bz2-decoded ROUNDS      (text_x4: CRC update kernels over 64 KiB tiles)
//!
//! Arm A: verbatim `settle` (src/open/out_tail_tour.rs at a3dff72abe, FUSED = true) over the
//! verbatim kernels (`verbatim.rs`). Variants change the kernels only, except `prefix` arms,
//! whose `settle` starts the fallback CRC from the register the fused kernel handed back.
#![allow(clippy::too_many_arguments)]

mod variants;
mod verbatim;

use std::arch::x86_64::{__rdtscp, _mm_lfence};
use verbatim::{find_runs, Kernels, Run};

const INLINE: usize = 16;

pub trait Ck {
    const NAME: &'static str;
    fn clean(s: u32, data: &[u8], k: Kernels) -> Result<u32, Option<(u32, usize)>>;
    fn upd(s: u32, data: &[u8], k: Kernels) -> u32;
}

/// Arm A: the verbatim kernels
pub struct A;
impl Ck for A {
    const NAME: &'static str = "A";
    #[inline(always)]
    fn clean(s: u32, data: &[u8], k: Kernels) -> Result<u32, Option<(u32, usize)>> {
        verbatim::try_update_clean_rle1_with(s, data, k).ok_or(None)
    }
    #[inline(always)]
    fn upd(s: u32, data: &[u8], k: Kernels) -> u32 {
        verbatim::update_with(s, data, k)
    }
}

macro_rules! arm {
    ($t:ident, $name:literal, $clean:expr, $upd:expr) => {
        pub struct $t;
        impl Ck for $t {
            const NAME: &'static str = $name;
            #[inline(always)]
            fn clean(s: u32, data: &[u8], k: Kernels) -> Result<u32, Option<(u32, usize)>> {
                if data.len() >= 129 {
                    unsafe { $clean(s, data) }
                } else {
                    verbatim::try_update_clean_rle1_with(s, data, k).ok_or(None)
                }
            }
            #[inline(always)]
            fn upd(s: u32, data: &[u8], k: Kernels) -> u32 {
                if data.len() >= 128 {
                    unsafe { $upd(s, data) }
                } else {
                    verbatim::update_with(s, data, k)
                }
            }
        }
    };
}

// V0: the kernels re-expressed through the parameterised copy with nothing changed (control)
arm!(
    V0,
    "V0",
    variants::fused::<false, false, false>,
    variants::clmul_update::<false>
);
// V1: 256-bit byte reversal
arm!(
    V1,
    "V1",
    variants::fused::<true, false, false>,
    variants::clmul_update::<false>
);
// V2: clmul finish (fused and update)
arm!(
    V2,
    "V2",
    variants::fused::<false, true, false>,
    variants::clmul_update::<true>
);
// V3: V1 + V2
arm!(
    V3,
    "V3",
    variants::fused::<true, true, false>,
    variants::clmul_update::<true>
);
// V4: V3 + prefix reuse on a hit
arm!(
    V4,
    "V4",
    variants::fused::<true, true, true>,
    variants::clmul_update::<true>
);
// V5: VPCLMULQDQ ymm + clmul finish + prefix reuse (feature-detected; not on Comet Lake)
arm!(V5, "V5", variants::fused_ymm::<true>, variants::ymm_update);
// V6: V2 + prefix (128-bit reversal kept)
arm!(
    V6,
    "V6",
    variants::fused::<false, true, true>,
    variants::clmul_update::<true>
);

/// Verbatim `PageSettlement` state and `settle` (FUSED = true), kernels through `C`
struct St<'a> {
    k: Kernels,
    runs: &'a mut Vec<Run>,
    at: usize,
    raw: usize,
    dest: usize,
    crc: u32,
}

#[inline(never)]
fn settle<C: Ck>(
    this: &mut St<'_>,
    out: &mut Vec<u8>,
    d: &mut usize,
    top: Option<usize>,
    raw_n: usize,
    last: bool,
) -> bool {
    let raw = this.raw + (*d - this.dest);
    if raw > raw_n {
        return false;
    }
    let at = this.at;
    let data = &out[at..*d];
    let carry_default = if last { 0 } else { data.len().min(4) };
    let mut prefix: Option<(u32, usize)> = None;

    {
        let commit_len = data.len() - carry_default;
        let seam_start = commit_len.saturating_sub(3);
        if !verbatim::has_rle1_quartet(&data[seam_start..]) {
            match C::clean(this.crc, &data[..commit_len], this.k) {
                Ok(new_crc) => {
                    this.raw = raw;
                    this.dest = *d;
                    this.at = *d - carry_default;
                    this.crc = new_crc;
                    return true;
                }
                Err(p) => prefix = p,
            }
        }
    }

    let runs = &mut *this.runs;
    if find_runs(data, runs, this.k).is_err() && last {
        return false;
    }
    this.raw = raw;
    this.dest = *d;
    let mut carry = carry_default;
    if let Some(&(first, _, _)) = runs.first() {
        let (mut excess, mut shift) = (0isize, 0isize);
        for &(_, _, e) in runs.iter() {
            excess += e as isize - 1;
            shift = shift.max(excess);
        }
        let shift = shift as usize;
        let end = *d + shift;
        if top.is_some_and(|limit| end > limit) {
            return true;
        }
        if end + (raw_n - raw) > 2 * raw_n {
            return false;
        }
        let first = at + first as usize;
        if shift != 0 {
            if out.len() < end + INLINE {
                let need = end + INLINE - out.len();
                out.reserve_exact(need);
                out.resize(end + INLINE, 0);
            }
            out.copy_within(first..*d, first + shift);
        }
        let (mut src, mut dst) = (first + shift, first);
        for &(j, b, c) in runs.iter() {
            let next = at + shift + j as usize;
            if src != dst && src < next {
                out.copy_within(src..next, dst);
            }
            dst += next - src;
            let len = c as usize + 4;
            out[dst..dst + len].fill(b);
            src = next + 5;
            dst += len;
        }
        if src != dst && src < end {
            out.copy_within(src..end, dst);
        }
        carry = carry.min(end - src);
        *d = dst + (end - src);
        this.dest = *d;
    }
    this.at = *d - carry;
    this.crc = match prefix {
        Some((s, p)) if at + p <= this.at => C::upd(s, &out[at + p..this.at], this.k),
        _ => C::upd(this.crc, &out[at..this.at], this.k),
    };
    true
}

struct Call {
    crc: u32,
    raw: usize,
    dest: usize,
    len: usize,
    top: Option<usize>,
    raw_n: usize,
    last: bool,
    head: usize,
    off: usize, // into the data arena
}

fn load(path: &str) -> (Vec<Call>, Vec<u8>) {
    let d = std::fs::read(path).unwrap();
    let mut i = 0;
    let mut calls = Vec::new();
    let mut arena = Vec::new();
    while i < d.len() {
        let mut h = [0u64; 10];
        for v in h.iter_mut() {
            *v = u64::from_le_bytes(d[i..i + 8].try_into().unwrap());
            i += 8;
        }
        let len = h[3] as usize;
        assert_eq!(h[7], 1, "FUSED settle only");
        calls.push(Call {
            crc: h[0] as u32,
            raw: h[1] as usize,
            dest: h[2] as usize,
            len,
            top: (h[4] != u64::MAX).then_some(h[4] as usize),
            raw_n: h[5] as usize,
            last: h[6] != 0,
            head: (h[8] as usize).min(1 << 16),
            off: arena.len(),
        });
        arena.extend_from_slice(&d[i..i + len]);
        i += len;
    }
    (calls, arena)
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
struct Res {
    ok: bool,
    at: usize,
    raw: usize,
    dest: usize,
    crc: u32,
    d: usize,
    hash: u64,
}

fn fnv(b: &[u8]) -> u64 {
    // 8 bytes at a time FNV-style mix: an exactness fingerprint, not a security hash
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut c = b.chunks_exact(8);
    for w in &mut c {
        h = (h ^ u64::from_le_bytes(w.try_into().unwrap())).wrapping_mul(0x100_0000_01b3);
    }
    for &x in c.remainder() {
        h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
    }
    h
}

#[inline(always)]
fn tsc() -> u64 {
    unsafe {
        let mut a = 0;
        let t = __rdtscp(&mut a);
        _mm_lfence();
        t
    }
}

/// Replays every call through arm `C`; returns (cycles in settle, results if `keep`)
fn run<C: Ck>(calls: &[Call], arena: &[u8], k: Kernels, keep: bool) -> (u64, Vec<Res>) {
    let mut out: Vec<u8> = Vec::with_capacity(64 << 10);
    let mut runs: Vec<Run> = Vec::with_capacity(4096);
    let mut cyc = 0u64;
    let mut res = Vec::with_capacity(if keep { calls.len() } else { 0 });
    for c in calls {
        out.clear();
        out.extend_from_slice(&arena[c.off..c.off + c.len]);
        out.resize(c.len + c.head, 0);
        let mut st = St {
            k,
            runs: &mut runs,
            at: 0,
            raw: c.raw,
            dest: c.dest,
            crc: c.crc,
        };
        let mut d = c.len;
        let top = c.top.map(|t| t + d);
        let t0 = tsc();
        let ok = settle::<C>(&mut st, &mut out, &mut d, top, c.raw_n, c.last);
        cyc += tsc() - t0;
        if keep {
            res.push(Res {
                ok,
                at: st.at,
                raw: st.raw,
                dest: st.dest,
                crc: st.crc,
                d,
                hash: fnv(&out[..d]),
            });
        }
    }
    (cyc, res)
}

type ArmFn = fn(&[Call], &[u8], Kernels, bool) -> (u64, Vec<Res>);

fn arm_fn(name: &str) -> ArmFn {
    match name {
        "A" => run::<A>,
        "V0" => run::<V0>,
        "V1" => run::<V1>,
        "V2" => run::<V2>,
        "V3" => run::<V3>,
        "V4" => run::<V4>,
        "V5" => run::<V5>,
        "V6" => run::<V6>,
        _ => panic!("unknown arm {name}"),
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn tsc_ghz() -> f64 {
    let t0 = std::time::Instant::now();
    let c0 = tsc();
    std::thread::sleep(std::time::Duration::from_millis(200));
    (tsc() - c0) as f64 / t0.elapsed().as_nanos() as f64
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let k = Kernels {
        avx2: is_x86_feature_detected!("avx2"),
        clmul: is_x86_feature_detected!("pclmulqdq")
            && is_x86_feature_detected!("sse4.1")
            && is_x86_feature_detected!("ssse3"),
    };
    assert!(
        k.avx2 && k.clmul,
        "screen needs the AVX2 + PCLMULQDQ kernels"
    );
    match a[1].as_str() {
        "stats" => stats(&a[2], k),
        "screen" => screen(&a[2], a[3].parse().unwrap(), &a[4], k),
        "crc" => crc_screen(&a[2], a[3].parse().unwrap(), k),
        x => panic!("unknown mode {x}"),
    }
}

fn stats(path: &str, k: Kernels) {
    let (calls, arena) = load(path);
    let (mut fused_ok, mut fused_hit, mut seam, mut short) = (0usize, 0usize, 0usize, 0usize);
    let (mut ok_bytes, mut hit_bytes, mut hit_prefix) = (0usize, 0usize, 0usize);
    let mut runs_total = 0usize;
    let mut runs = Vec::new();
    for c in &calls {
        let data = &arena[c.off..c.off + c.len];
        let carry = if c.last { 0 } else { data.len().min(4) };
        let commit = data.len() - carry;
        if verbatim::has_rle1_quartet(&data[commit.saturating_sub(3)..]) {
            seam += 1;
        } else if commit < 129 {
            short += 1;
        } else {
            match unsafe { variants::fused::<false, false, true>(c.crc, &data[..commit]) } {
                Ok(_) => {
                    fused_ok += 1;
                    ok_bytes += commit;
                }
                Err(p) => {
                    fused_hit += 1;
                    hit_bytes += commit;
                    hit_prefix += p.map_or(0, |x| x.1);
                }
            }
        }
        let _ = find_runs(data, &mut runs, k);
        runs_total += runs.len();
    }
    let total: usize = calls.iter().map(|c| c.len).sum();
    println!(
        "calls {} bytes {} last {} | clean (fused Ok) {} ({:.1}% of calls, {:.1}% of bytes) | fused hit {} ({:.1}% calls, {:.1}% bytes; reusable prefix {:.1}% of hit bytes) | seam quartet {} | short {} | runs found {}",
        calls.len(),
        total,
        calls.iter().filter(|c| c.last).count(),
        fused_ok,
        100.0 * fused_ok as f64 / calls.len() as f64,
        100.0 * ok_bytes as f64 / total as f64,
        fused_hit,
        100.0 * fused_hit as f64 / calls.len() as f64,
        100.0 * hit_bytes as f64 / total as f64,
        100.0 * hit_prefix as f64 / hit_bytes.max(1) as f64,
        seam,
        short,
        runs_total
    );
}

fn screen(path: &str, rounds: usize, arms: &str, k: Kernels) {
    let (calls, arena) = load(path);
    let arms: Vec<&str> = arms.split(',').collect();
    let ghz = tsc_ghz();
    let bytes: usize = calls.iter().map(|c| c.len).sum();
    eprintln!("calls {} bytes {} tsc {:.3} GHz", calls.len(), bytes, ghz);
    // exactness first: every arm against the first (A)
    let (_, base) = arm_fn(arms[0])(&calls, &arena, k, true);
    for &name in &arms[1..] {
        let (_, r) = arm_fn(name)(&calls, &arena, k, true);
        let bad = r.iter().zip(&base).filter(|(x, y)| x != y).count();
        println!(
            "exact {name} vs {}: {} of {} calls differ",
            arms[0],
            bad,
            r.len()
        );
        assert_eq!(bad, 0, "arm {name} is not exact: void");
    }
    // warm-up
    for &name in &arms {
        arm_fn(name)(&calls, &arena, k, false);
    }
    let mut t: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    for r in 0..rounds {
        let order: Vec<usize> = (0..arms.len()).map(|i| (i + r) % arms.len()).collect();
        for &i in &order {
            let (cyc, _) = arm_fn(arms[i])(&calls, &arena, k, false);
            t[i].push(cyc as f64 / ghz / 1e6);
        }
        println!(
            "round {r} {}",
            arms.iter()
                .zip(&t)
                .map(|(n, v)| format!("{n}={:.3}", v[r]))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    println!("arm\tmedian_ms\tGB/s\tpaired_vs_{}\tmin\tmax", arms[0]);
    for (i, &name) in arms.iter().enumerate() {
        let mut ratios: Vec<f64> = (0..rounds).map(|r| t[i][r] / t[0][r]).collect();
        let lo = ratios.iter().cloned().fold(f64::MAX, f64::min);
        let hi = ratios.iter().cloned().fold(0.0, f64::max);
        let med = median(&mut t[i].clone());
        println!(
            "{name}\t{:.3}\t{:.2}\t{:.4}\t{:.4}\t{:.4}",
            med,
            bytes as f64 / med / 1e6,
            median(&mut ratios),
            lo,
            hi
        );
    }
}

/// text_x4: the stock path's CRC over a decoded block, in 64 KiB tiles (rle::unrle_in_place),
/// by `update_with` (A) and the variant update kernels
fn crc_screen(path: &str, rounds: usize, k: Kernels) {
    let data = std::fs::read(path).unwrap();
    let ghz = tsc_ghz();
    let tiles: Vec<&[u8]> = data.chunks(1 << 16).collect();
    type U = fn(u32, &[u8], Kernels) -> u32;
    let arms: [(&str, U); 4] = [
        ("A", A::upd),
        ("V2", V2::upd),
        ("V0", V0::upd),
        ("V5", V5::upd),
    ];
    let want: Vec<u32> = tiles
        .iter()
        .map(|t| verbatim::update_bytewise(!0, t))
        .collect();
    for (name, f) in arms {
        let got: Vec<u32> = tiles.iter().map(|t| f(!0, t, k)).collect();
        assert_eq!(got, want, "{name} not exact");
        println!("exact {name}: {} tiles", tiles.len());
    }
    let mut t: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    for r in 0..rounds {
        for j in 0..arms.len() {
            let i = (j + r) % arms.len();
            let c0 = tsc();
            let mut s = 0u32;
            for tile in &tiles {
                s ^= arms[i].1(!0, tile, k);
            }
            std::hint::black_box(s);
            t[i].push((tsc() - c0) as f64 / ghz / 1e6);
        }
    }
    for (i, (name, _)) in arms.iter().enumerate() {
        let mut ratios: Vec<f64> = (0..rounds).map(|r| t[i][r] / t[0][r]).collect();
        let med = median(&mut t[i].clone());
        println!(
            "crc {name}\t{:.3} ms\t{:.2} GB/s\tpaired vs A {:.4}",
            med,
            data.len() as f64 / med / 1e6,
            median(&mut ratios)
        );
    }
}
