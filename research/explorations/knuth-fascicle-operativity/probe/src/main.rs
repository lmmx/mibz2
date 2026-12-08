//! (research only, explore--knuth-fascicle-operativity) Does Knuth's broadword canonical code
//! length (pre-fascicle 1a, 7.1.3: sideways addition of a parallel comparison) pay as a bzip2
//! Huffman decode step, either replacing the 10-bit root table or as its > 10-bit tail path?
//!
//!     knuth-sideways-length FILE.bz2 [REPS]
//!
//! A standalone reader of the format (it shares no code with the decoder): every block's
//! tables and selectors are parsed and its symbols decoded bit by bit as libbzip2's
//! `GET_MTF_VAL` does (the reference). Then each arm decodes every block's symbols again from
//! the same bits, its output is checked symbol for symbol against the reference, and the arms
//! are timed in rotated order, REPS times.
//!
//! Arms (all decode one symbol a step, from a 20-bit peek at the bit position):
//! - `canon`: libbzip2's limit loop from the table's shortest length (control)
//! - `lut1`: a 10-bit root table of (length, symbol), the limit loop from 11 bits past it
//! - `lut2`: the same root, then an O(1) second-level table for > 10-bit codes (the shipped
//!   decoder's `SubLut` shape)
//! - `bw`: Knuth's form alone: length = shortest + popcount(peek >= J[L] for every L), with
//!   J[L] = (limit[L] + 1) << (20 - L) left-justified and monotone, as three AVX2 compares,
//!   a movemask each and one popcount, then the canonical offset into `perm`; no table
//! - `bws`: the same sideways sum written as 20 scalar comparisons added up (the compiler's
//!   choice of instructions)
//! - `hyb`: the 10-bit root, with `bw` as the > 10-bit tail path instead of the second level
//!
//! Single-symbol arms throughout: the shipped scanner's multi-symbol root (up to three codes
//! an entry, 0.4876..0.5556 lookups a symbol on this corpus) is faster than any of them, so a
//! broadword arm that loses to `lut1` loses to the shipped decoder a fortiori; `hyb` against
//! `lut2` isolates the tail path, which the shipped decoder shares.
use std::time::Instant;

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
const END_MAGIC: u64 = 0x1772_4538_5090;

struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> u32 {
        let b = (self.d[self.pos >> 3] >> (7 - (self.pos & 7))) & 1;
        self.pos += 1;
        b as u32
    }
    fn bits(&mut self, n: u32) -> u64 {
        let mut v = 0u64;
        for _ in 0..n {
            v = v << 1 | self.bit() as u64;
        }
        v
    }
}

#[derive(Clone)]
struct Table {
    mn: u32,
    mx: u32,
    limit: [i32; 23],
    base: [i32; 23],
    perm: Vec<u16>,
    /// root: `len << 16 | sym` for codes of at most 10 bits, 0 otherwise
    lut1: Vec<u32>,
    /// root with second level: as `lut1`, or `1 << 31 | offset` into `sub` for a long prefix
    lut2: Vec<u32>,
    sub: Vec<u32>,
    /// `J[L] - 1` for L = mn + k, k = 0..24 (i32::MAX past mx): length = mn + #{k: peek > it}
    jm1: [i32; 24],
}

impl Table {
    fn new(lens: &[u8]) -> Table {
        let mn = *lens.iter().min().unwrap() as u32;
        let mx = *lens.iter().max().unwrap() as u32;
        let mut perm = Vec::new();
        for len in mn..=mx {
            for (s, &x) in lens.iter().enumerate() {
                if x as u32 == len {
                    perm.push(s as u16);
                }
            }
        }
        let mut base = [0i32; 23];
        for &x in lens {
            base[x as usize + 1] += 1;
        }
        for i in 1..23 {
            base[i] += base[i - 1];
        }
        let mut limit = [0i32; 23];
        let mut vec = 0i32;
        for i in mn as usize..=mx as usize {
            vec += base[i + 1] - base[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        for i in mn as usize + 1..=mx as usize {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        // canonical codes: by length, then symbol (libbzip2's assignment)
        let mut code = vec![0u32; lens.len()];
        let mut c = 0u32;
        for len in mn..=mx {
            for (s, &x) in lens.iter().enumerate() {
                if x as u32 == len {
                    code[s] = c;
                    c += 1;
                }
            }
            c <<= 1;
        }
        let mut lut1 = vec![0u32; 1024];
        for (s, &l) in lens.iter().enumerate() {
            let l = l as u32;
            if l <= 10 {
                let lo = (code[s] << (10 - l)) as usize;
                for e in &mut lut1[lo..lo + (1 << (10 - l))] {
                    *e = l << 16 | s as u32;
                }
            }
        }
        let mut lut2 = lut1.clone();
        let mut sub = Vec::new();
        if mx > 10 {
            let w = mx - 10;
            for (s, &l) in lens.iter().enumerate() {
                let l = l as u32;
                if l > 10 {
                    let prefix = (code[s] >> (l - 10)) as usize;
                    if lut2[prefix] == 0 {
                        lut2[prefix] = 1 << 31 | sub.len() as u32;
                        sub.resize(sub.len() + (1 << w), 0);
                    }
                    let off = (lut2[prefix] & !(1 << 31)) as usize;
                    let rest = code[s] & ((1 << (l - 10)) - 1);
                    let lo = off + ((rest << (mx - l)) as usize);
                    for e in &mut sub[lo..lo + (1 << (mx - l))] {
                        *e = l << 16 | s as u32;
                    }
                }
            }
        }
        let mut jm1 = [i32::MAX; 24];
        for k in 0..24u32 {
            let l = mn + k;
            if l <= mx {
                jm1[k as usize] = ((limit[l as usize] + 1) << (20 - l)) - 1;
            }
        }
        Table {
            mn,
            mx,
            limit,
            base,
            perm,
            lut1,
            lut2,
            sub,
            jm1,
        }
    }
}

struct Block {
    tabs: Vec<Table>,
    sel: Vec<u8>,
    start: usize,
    eob: u16,
    syms: Vec<u16>,
}

#[inline(always)]
fn peek20(d: &[u8], pos: usize) -> u32 {
    let p = pos >> 3;
    let w = u64::from_be_bytes(d[p..p + 8].try_into().unwrap());
    ((w << (pos & 7)) >> 44) as u32
}

#[inline(always)]
fn canon_from(t: &Table, peek: u32, from: u32) -> (u32, u16) {
    let mut zn = from;
    let mut zvec = (peek >> (20 - zn)) as i32;
    while zvec > t.limit[zn as usize] {
        zn += 1;
        zvec = (peek >> (20 - zn)) as i32;
    }
    (zn, t.perm[(zvec - t.base[zn as usize]) as usize])
}

#[inline(always)]
fn canonical_sym(t: &Table, peek: u32, len: u32) -> u16 {
    t.perm[((peek >> (20 - len)) as i32 - t.base[len as usize]) as usize]
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bw_len(t: &Table, peek: u32) -> u32 {
    use std::arch::x86_64::*;
    // SAFETY: built with -C target-cpu=haswell (AVX2, POPCNT), checked in main
    unsafe {
        let p = _mm256_set1_epi32(peek as i32);
        let a = _mm256_loadu_si256(t.jm1.as_ptr() as *const __m256i);
        let b = _mm256_loadu_si256(t.jm1.as_ptr().add(8) as *const __m256i);
        let c = _mm256_loadu_si256(t.jm1.as_ptr().add(16) as *const __m256i);
        let ma = _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpgt_epi32(p, a))) as u32;
        let mb = _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpgt_epi32(p, b))) as u32;
        let mc = _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpgt_epi32(p, c))) as u32;
        t.mn + (ma | mb << 8 | mc << 16).count_ones()
    }
}

#[inline(always)]
fn bws_len(t: &Table, peek: u32) -> u32 {
    let p = peek as i32;
    let mut n = 0u32;
    for k in 0..20 {
        n += (p > t.jm1[k]) as u32;
    }
    t.mn + n
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Arm {
    Canon,
    Lut1,
    Lut2,
    Bw,
    Bws,
    Hyb,
}

#[inline(always)]
fn step(arm: Arm, t: &Table, peek: u32) -> (u32, u16) {
    match arm {
        Arm::Canon => canon_from(t, peek, t.mn),
        Arm::Lut1 => {
            let e = t.lut1[(peek >> 10) as usize];
            if e != 0 {
                (e >> 16, e as u16)
            } else {
                canon_from(t, peek, 11)
            }
        }
        Arm::Lut2 => {
            let e = t.lut2[(peek >> 10) as usize];
            if e >> 31 == 0 {
                (e >> 16, e as u16)
            } else {
                let off = (e & !(1 << 31)) as usize;
                let i = ((peek & 1023) >> (20 - t.mx)) as usize;
                let s = t.sub[off + i];
                (s >> 16, s as u16)
            }
        }
        Arm::Bw => {
            let len = bw_len(t, peek);
            (len, canonical_sym(t, peek, len))
        }
        Arm::Bws => {
            let len = bws_len(t, peek);
            (len, canonical_sym(t, peek, len))
        }
        Arm::Hyb => {
            let e = t.lut1[(peek >> 10) as usize];
            if e != 0 {
                (e >> 16, e as u16)
            } else {
                let len = bw_len(t, peek);
                (len, canonical_sym(t, peek, len))
            }
        }
    }
}

/// One block's symbols with `ARM`, appended to `out`
#[inline(never)]
fn decode_block<const ARM: u8>(b: &Block, d: &[u8], out: &mut Vec<u16>) {
    let arm = match ARM {
        0 => Arm::Canon,
        1 => Arm::Lut1,
        2 => Arm::Lut2,
        3 => Arm::Bw,
        4 => Arm::Bws,
        _ => Arm::Hyb,
    };
    let mut pos = b.start;
    for &g in &b.sel {
        let t = &b.tabs[g as usize];
        for _ in 0..50 {
            let (len, sym) = step(arm, t, peek20(d, pos));
            pos += len as usize;
            out.push(sym);
            if sym == b.eob {
                return;
            }
        }
    }
}

fn run(arm: Arm, blocks: &[Block], d: &[u8], out: &mut Vec<u16>) {
    for b in blocks {
        match arm {
            Arm::Canon => decode_block::<0>(b, d, out),
            Arm::Lut1 => decode_block::<1>(b, d, out),
            Arm::Lut2 => decode_block::<2>(b, d, out),
            Arm::Bw => decode_block::<3>(b, d, out),
            Arm::Bws => decode_block::<4>(b, d, out),
            Arm::Hyb => decode_block::<5>(b, d, out),
        }
    }
}

fn main() {
    #[cfg(target_arch = "x86_64")]
    assert!(
        is_x86_feature_detected!("avx2") && is_x86_feature_detected!("popcnt"),
        "needs AVX2 and POPCNT"
    );
    let args: Vec<String> = std::env::args().collect();
    let mut d = std::fs::read(&args[1]).expect("read");
    let reps: usize = args.get(2).map_or(7, |s| s.parse().unwrap());
    let n_bytes = d.len();
    let mut br = Bits { d: &d, pos: 0 };
    let mut blocks = Vec::new();
    while br.pos + 32 <= n_bytes * 8 {
        assert_eq!(br.bits(24), 0x425a68, "stream header");
        br.bits(8);
        loop {
            let magic = br.bits(48);
            if magic == END_MAGIC {
                br.bits(32);
                br.pos = br.pos.div_ceil(8) * 8;
                break;
            }
            assert_eq!(magic, BLOCK_MAGIC);
            br.bits(32 + 1 + 24);
            let used16 = br.bits(16);
            let mut in_use = 0;
            for i in 0..16 {
                if used16 >> (15 - i) & 1 == 1 {
                    in_use += br.bits(16).count_ones();
                }
            }
            let alpha = in_use as usize + 2;
            let n_groups = br.bits(3) as usize;
            let n_sel = br.bits(15) as usize;
            let mut mtf: Vec<u8> = (0..n_groups as u8).collect();
            let mut sel = Vec::with_capacity(n_sel);
            for _ in 0..n_sel {
                let mut j = 0;
                while br.bit() == 1 {
                    j += 1;
                }
                let v = mtf.remove(j);
                mtf.insert(0, v);
                sel.push(v);
            }
            let mut tabs = Vec::new();
            for _ in 0..n_groups {
                let mut l = vec![0u8; alpha];
                let mut c = br.bits(5) as i32;
                for x in l.iter_mut() {
                    while br.bit() == 1 {
                        c += if br.bit() == 0 { 1 } else { -1 };
                    }
                    *x = c as u8;
                }
                tabs.push(Table::new(&l));
            }
            let eob = (alpha - 1) as u16;
            let start = br.pos;
            let mut syms = Vec::new();
            'g: for &g in &sel {
                let t = &tabs[g as usize];
                for _ in 0..50 {
                    let mut zn = t.mn;
                    let mut zvec = br.bits(zn) as i32;
                    while zvec > t.limit[zn as usize] {
                        zn += 1;
                        zvec = zvec << 1 | br.bit() as i32;
                    }
                    let s = t.perm[(zvec - t.base[zn as usize]) as usize];
                    syms.push(s);
                    if s == eob {
                        break 'g;
                    }
                }
            }
            blocks.push(Block {
                tabs,
                sel,
                start,
                eob,
                syms,
            });
        }
    }
    d.extend_from_slice(&[0; 16]);
    let total: usize = blocks.iter().map(|b| b.syms.len()).sum();
    // codes past 10 bits: the steps whose root entry is empty
    let mut long = 0usize;
    for b in &blocks {
        let mut pos = b.start;
        let mut i = 0;
        'b: for &g in &b.sel {
            let t = &b.tabs[g as usize];
            for _ in 0..50 {
                let peek = peek20(&d, pos);
                if t.lut1[(peek >> 10) as usize] == 0 {
                    long += 1;
                }
                let (len, _) = canon_from(t, peek, t.mn);
                pos += len as usize;
                i += 1;
                if i == b.syms.len() {
                    break 'b;
                }
            }
        }
    }
    let arms = [
        Arm::Canon,
        Arm::Lut1,
        Arm::Lut2,
        Arm::Bw,
        Arm::Bws,
        Arm::Hyb,
    ];
    let mut out: Vec<u16> = Vec::with_capacity(total + 64);
    // exactness first: every arm, every block, every symbol
    for &arm in &arms {
        out.clear();
        run(arm, &blocks, &d, &mut out);
        let mut i = 0;
        for (bi, b) in blocks.iter().enumerate() {
            assert_eq!(
                &out[i..i + b.syms.len()],
                &b.syms[..],
                "{arm:?} differs in block {bi}"
            );
            i += b.syms.len();
        }
        assert_eq!(i, out.len());
    }
    println!(
        "codes past 10 bits: {long} ({:.4}%)",
        100.0 * long as f64 / total as f64
    );
    println!(
        "blocks {} symbols {} file {} bytes; exact: {} arms x {} blocks symbol for symbol",
        blocks.len(),
        total,
        n_bytes,
        arms.len(),
        blocks.len()
    );
    let mut ns: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    for r in 0..reps {
        for k in 0..arms.len() {
            let a = (k + r) % arms.len();
            out.clear();
            let t0 = Instant::now();
            run(arms[a], &blocks, &d, &mut out);
            let dt = t0.elapsed().as_secs_f64();
            std::hint::black_box(&out);
            ns[a].push(dt * 1e9 / total as f64);
        }
    }
    println!("arm\tmedian_ns_per_sym\tmin\tmax\tratio_vs_lut1\tratio_vs_lut2\traw");
    let med = |v: &Vec<f64>| {
        let mut s = v.clone();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        s[s.len() / 2]
    };
    let l1 = med(&ns[1]);
    let l2 = med(&ns[2]);
    for (a, v) in arms.iter().zip(&ns) {
        let m = med(v);
        let mn = v.iter().cloned().fold(f64::MAX, f64::min);
        let mx = v.iter().cloned().fold(0.0, f64::max);
        let raw: Vec<String> = v.iter().map(|x| format!("{x:.4}")).collect();
        println!(
            "{a:?}\t{m:.4}\t{mn:.4}\t{mx:.4}\t{:.4}\t{:.4}\t{}",
            m / l1,
            m / l2,
            raw.join(",")
        );
    }
}
