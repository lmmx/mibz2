// Insert as a child of runs.rs in a disposable copy. No production changes.
use super::{front_compact, front_scalar_compact_with_syms, second, Runs, STEPS};
use crate::{
    bits::Bits,
    block::{read_item_compact, CompactItem, CompactSymbols as Block, SymBuf},
    ErrorKind, Kernels,
};
use std::{arch::x86_64::*, hint::black_box, ptr, time::Instant};
const M: usize = 900100;
#[repr(C, align(32))]
#[derive(Copy, Clone)]
struct Map {
    take: u64,
    a: u64,
    b: u64,
    high: u32,
    first: u8,
    fifth: u8,
    count: u8,
}
const fn maps() -> [Map; 256] {
    let mut r = [Map {
        take: 0,
        a: 0,
        b: 0,
        high: 0,
        first: 0,
        fifth: 0,
        count: 0,
    }; 256];
    let mut i = 1usize;
    while i < 256 {
        let mut m = i;
        let mut k = 0;
        while m != 0 {
            let p = m.trailing_zeros();
            let x = &mut r[i];
            x.take |= 255u64 << (8 * p);
            m &= m - 1;
            let d = if m == 0 { 16 } else { m.trailing_zeros() - p };
            if k == 0 {
                x.first = p as u8
            }
            if k == 4 {
                x.fifth = p as u8
            }
            if k < 4 {
                x.a |= ((1u64 << d) - 1) << (16 * k)
            } else {
                x.b |= ((1u64 << d) - 1) << (16 * (k - 4))
            }
            if m == 0 {
                x.high = u32::MAX << (p + 16)
            }
            k += 1;
            x.count = k;
        }
        i += 1;
    }
    r
}
static MAP: [Map; 256] = maps();
#[repr(C, align(32))]
#[derive(Copy, Clone)]
struct Weave([u8; 16], [u8; 16]);
const fn weaves() -> [Weave; 1024] {
    let mut r = [Weave([0; 16], [0; 16]); 1024];
    let mut i = 0;
    while i < 1024 {
        let mut a = [0u8; 32];
        let mut j = 0;
        while j < 32 {
            a[j] = j as u8;
            j += 1
        }
        let mut v = i;
        let mut n = 0;
        while n < 2 {
            let mut k = v & 31;
            v >>= 5;
            let t = a[k];
            while k > 0 {
                a[k] = a[k - 1];
                k -= 1
            }
            a[0] = t;
            n += 1
        }
        j = 0;
        while j < 16 {
            r[i].0[j] = (a[j] & 15) | ((a[j] & 16) << 3);
            r[i].1[j] = (a[j + 16] & 15) | ((a[j + 16] & 16) << 3);
            j += 1
        }
        i += 1;
    }
    r
}
static WEAVE: [Weave; 1024] = weaves();
pub struct Scratch {
    rank: Vec<u8>,
    w: Vec<u16>,
    masks: Vec<[u32; 2]>,
}
impl Scratch {
    pub fn new() -> Self {
        Self {
            rank: vec![0; M + 64],
            w: vec![0; M + 64],
            masks: vec![[0; 2]; M / 32 + 4],
        }
    }
}
#[inline(always)]
unsafe fn signs(p: *const u8) -> [u32; 2] {
    let z = _mm256_setzero_si256();
    let v = _mm256_loadu_si256(p.cast());
    let l = _mm256_andnot_si256(_mm256_set1_epi8(1), v);
    [
        !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(z, l)) as u32),
        !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(z, v)) as u32),
    ]
}
// Process one octet with 24 symbols of right context. Only the final gap
// ever reads outside that octet. All stores fit before padding.
#[inline(always)]
unsafe fn octet(p: *const u8, t: u32, o: u32, rank: *mut u8, w: *mut u16, fail: &mut u32) -> usize {
    let e = MAP.get_unchecked(t as u8 as usize);
    let close = _blsmsk_u32(t & !255);
    *fail |= ((t >> 8) == 0) as u32;
    let v = (o & close) >> 1;
    *fail |= v & e.high;
    let s = _pext_u64(p.cast::<u64>().read_unaligned(), e.take);
    rank.cast::<u64>()
        .write_unaligned(s.wrapping_sub(0x0101010101010101));
    w.cast::<u64>()
        .write_unaligned(_pdep_u64((v >> e.first) as u64, e.a));
    w.add(4)
        .cast::<u64>()
        .write_unaligned(_pdep_u64((v >> e.fifth) as u64, e.b));
    e.count as usize
}
#[inline(never)]
unsafe fn acquire(b: &Block, u: &mut Scratch) -> Option<(usize, u32)> {
    let s = &b.syms.bytes;
    let m = s.len();
    if m > M || !b.syms.pos256.is_empty() || b.max_len > 900000 {
        return None;
    }
    let p = s.as_ptr();
    let full = m / 32;
    let r = u.masks.as_mut_ptr();
    for i in 0..full {
        *r.add(i) = signs(p.add(32 * i));
    }
    let mut tail = [2u8; 64];
    ptr::copy_nonoverlapping(p.add(32 * full), tail.as_mut_ptr(), m % 32);
    *r.add(full) = signs(tail.as_ptr());
    *r.add(full + 1) = [!0; 2];
    let [t, o] = *r;
    let first = t.trailing_zeros();
    if first > 21 {
        return None;
    }
    let open = _bzhi_u32(o, first + 1) - 1;
    let mut n = 0;
    let mut fail = 0;
    let rank = u.rank.as_mut_ptr();
    let w = u.w.as_mut_ptr();
    for i in 0..full {
        let [ta, oa] = *r.add(i);
        let [tb, ob] = *r.add(i + 1);
        let t = (ta as u64) | ((tb as u64) << 32);
        let o = (oa as u64) | ((ob as u64) << 32);
        for j in [0, 8, 16, 24] {
            n += octet(
                p.add(i * 32 + j),
                (t >> j) as u32,
                (o >> j) as u32,
                rank.add(n),
                w.add(n),
                &mut fail,
            );
        }
    }
    let p = tail.as_ptr();
    let [ta, oa] = *r.add(full);
    let t = (ta as u64) | (!0u64 << 32);
    let o = (oa as u64) | (!0u64 << 32);
    for j in [0, 8, 16, 24] {
        n += octet(
            p.add(j),
            (t >> j) as u32,
            (o >> j) as u32,
            rank.add(n),
            w.add(n),
            &mut fail,
        );
    }
    n -= 32 - m % 32;
    if fail != 0 {
        None
    } else {
        Some((n, open))
    }
}
#[inline(always)]
unsafe fn single(f: &mut __m128i, g: &mut __m128i, tail: *mut u8, t: usize, idx: __m256i) -> u8 {
    if t < 32 {
        let s = STEPS.get_unchecked(t);
        let x = _mm_or_si128(
            _mm_shuffle_epi8(*f, _mm_load_si128(s.a.as_ptr().cast())),
            _mm_shuffle_epi8(*g, _mm_load_si128(s.b.as_ptr().cast())),
        );
        *g = _mm_or_si128(
            _mm_shuffle_epi8(*g, _mm_load_si128(s.c.as_ptr().cast())),
            _mm_shuffle_epi8(*f, _mm_load_si128(s.d.as_ptr().cast())),
        );
        *f = x;
    } else {
        let v = second(tail, t - 32, *g, idx);
        *g = _mm_alignr_epi8::<15>(*g, *f);
        *f = _mm_or_si128(_mm_slli_si128::<1>(*f), _mm_cvtsi32_si128(v as i32));
    }
    _mm_cvtsi128_si32(*f) as u8
}
#[inline(never)]
unsafe fn consume<const PAIR: bool>(
    b: &Block,
    u: &Scratch,
    n: usize,
    open: u32,
    r: &mut Runs,
) -> Option<usize> {
    let s = &b.seq_to_unseq;
    #[repr(align(64))]
    struct Rows([u8; 224]);
    let mut rows = Rows([0; 224]);
    let tail = rows.0.as_mut_ptr();
    ptr::copy_nonoverlapping(s.as_ptr().add(32), tail, 224);
    let mut f = _mm_loadu_si128(s.as_ptr().cast());
    let mut g = _mm_loadu_si128(s.as_ptr().add(16).cast());
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let mut cnt = [0u32; 256];
    let mut slack = b.max_len / 127 + 1;
    r.trusted = false;
    r.len = 0;
    r.runs.clear();
    r.runs.reserve(n + slack + 2);
    let out0 = r.runs.as_mut_ptr();
    let mut out = out0;
    let w = u.w.as_ptr();
    let rank = u.rank.as_ptr();
    macro_rules! emit {
        ($c:expr,$d:expr) => {{
            let c = $c;
            let mut d = $d as u32;
            cnt[c as usize] += d;
            if d > 127 {
                let more = ((d - 1) / 127) as usize;
                if more > slack {
                    return None;
                }
                slack -= more;
                while d > 127 {
                    *out = ((c as u16) << 8) | 127;
                    out = out.add(1);
                    d -= 127;
                }
            }
            *out = ((c as u16) << 8) | d as u16;
            out = out.add(1);
        }};
    }
    if open != 0 {
        emit!(s[0], open)
    }
    let mut i = 0;
    if PAIR {
        while i + 1 < n {
            let t = rank.add(i).cast::<u16>().read_unaligned() as u32;
            let d = w.add(i).cast::<u32>().read_unaligned();
            if ((t & 0xe0e0) | (d & 0xff80ff80)) == 0 {
                let key = _pext_u32(t, 0x1f1f);
                let e = WEAVE.get_unchecked(key as usize);
                let a = _mm_load_si128(e.0.as_ptr().cast());
                let b = _mm_load_si128(e.1.as_ptr().cast());
                let sign = _mm_set1_epi8(-128);
                let x = _mm_or_si128(
                    _mm_shuffle_epi8(f, a),
                    _mm_shuffle_epi8(g, _mm_xor_si128(a, sign)),
                );
                g = _mm_or_si128(
                    _mm_shuffle_epi8(f, b),
                    _mm_shuffle_epi8(g, _mm_xor_si128(b, sign)),
                );
                f = x;
                let cs = _mm_cvtsi128_si32(f) as u32;
                let c0 = (cs >> 8) & 255;
                let c1 = cs & 255;
                let lo = d & 127;
                let hi = d >> 16;
                *out.cast::<u8>() = lo as u8;
                *out.cast::<u8>().add(1) = c0 as u8;
                *out.cast::<u8>().add(2) = hi as u8;
                *out.cast::<u8>().add(3) = c1 as u8;
                out = out.add(2);
                cnt[c0 as usize] += lo;
                cnt[c1 as usize] += hi;
            } else {
                let c = single(&mut f, &mut g, tail, t as u8 as usize, idx);
                emit!(c, d as u16);
                let c = single(&mut f, &mut g, tail, (t >> 8) as usize, idx);
                emit!(c, d >> 16);
            }
            i += 2;
        }
    }
    while i < n {
        let c = single(&mut f, &mut g, tail, *rank.add(i) as usize, idx);
        emit!(c, *w.add(i));
        i += 1;
    }
    let len: u64 = cnt.iter().map(|&c| c as u64).sum();
    if len > b.max_len as u64 {
        return None;
    }
    r.runs.set_len(out.offset_from(out0) as usize);
    r.counts = cnt;
    r.len = len as usize;
    r.trusted = true;
    Some(r.len)
}

#[inline(never)]
fn calc(
    b: &Block,
    u: &mut Scratch,
    r: &mut Runs,
    k: Kernels,
    mode: usize,
) -> Result<usize, ErrorKind> {
    if mode == 0 {
        return front_compact(b, r, k);
    }
    unsafe {
        if let Some((n, open)) = acquire(b, u) {
            let got = if mode == 1 {
                consume::<false>(b, u, n, open, r)
            } else {
                consume::<true>(b, u, n, open, r)
            };
            if let Some(z) = got {
                return Ok(z);
            }
        }
    }
    front_scalar_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, r)
}
fn equal(b: &Block, k: Kernels, u: &mut Scratch, r: &mut Runs, q: &mut Runs) {
    let ok = front_scalar_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, q);
    for mode in [0, 1, 2] {
        let got = calc(b, u, r, k, mode);
        assert_eq!(
            got,
            ok,
            "mode {} input {:?}",
            mode,
            &b.syms.bytes[..b.syms.bytes.len().min(72)]
        );
        if ok.is_ok() {
            assert!(
                r.counts == q.counts
                    && r.runs == q.runs
                    && r.len == q.len
                    && r.trusted == q.trusted,
                "mode {} failed, len {}, input {:?}, first {:?} {:?}",
                mode,
                b.syms.bytes.len(),
                &b.syms.bytes[..b.syms.bytes.len().min(72)],
                &r.runs[..r.runs.len().min(40)],
                &q.runs[..q.runs.len().min(40)]
            );
        }
    }
}
fn checks(k: Kernels, u: &mut Scratch, r: &mut Runs, q: &mut Runs) {
    let mut b = Block {
        crc: 0,
        orig_ptr: 0,
        seq_to_unseq: std::array::from_fn(|j| (j * 157 + 71) as u8),
        syms: SymBuf::default(),
        eob: 257,
        max_len: 900000,
    };
    let mut tests = 0;
    for n in 0..=8 {
        for t in 0..4usize.pow(n) {
            b.syms.bytes = (0..n).map(|j| [0, 1, 2, 32][(t >> (2 * j)) & 3]).collect();
            equal(&b, k, u, r, q);
            tests += 1;
        }
    }
    for p in 0..64 {
        for n in 0..=65 {
            for d in [0, 1] {
                for last in [false, true] {
                    b.syms.bytes = (0..p).map(|i| (i * 47 % 254 + 2) as u8).collect();
                    b.syms.bytes.resize(p + n, d);
                    if last {
                        b.syms.bytes.extend([33, 255, 2]);
                    }
                    equal(&b, k, u, r, q);
                    tests += 1;
                }
            }
        }
    }
    for i in 1..32 {
        for j in 1..32 {
            b.syms.bytes = vec![i + 1, j + 1];
            b.syms.bytes.extend((2..=33).rev());
            equal(&b, k, u, r, q);
            tests += 1;
        }
    }
    b.syms.bytes = vec![255, 2, 3, 0, 1];
    b.syms.pos256 = vec![0];
    equal(&b, k, u, r, q);
    b.syms.pos256.clear();
    for d in [0, 1, 2, 255] {
        b.syms.bytes = vec![d; M];
        equal(&b, k, u, r, q);
        tests += 1
    }
    println!("checked {} artificial inputs incl long spans, position 256, pair actions and length errors",tests+1);
}
fn text(b: &Block, r: &Runs, k: Kernels, out: &mut Vec<u8>) {
    let mut p = [0usize; 256];
    for i in 1..256 {
        p[i] = p[i - 1] + r.counts[i - 1] as usize
    }
    let mut lf = Vec::with_capacity(r.len);
    for &a in &r.runs {
        let c = a as usize >> 8;
        for _ in 0..a as u8 {
            lf.push((p[c] << 8) | c);
            p[c] += 1;
        }
    }
    let mut i = b.orig_ptr as usize;
    let mut raw = vec![0u8; r.len];
    for x in raw.iter_mut().rev() {
        let a = lf[i];
        *x = a as u8;
        i = a >> 8
    }
    let z = out.len();
    crate::rle::unrle_scalar(&raw, out, 0).unwrap();
    assert_eq!(crate::crc::crc32(&out[z..], k), b.crc);
}
fn load(data: &[u8]) -> Vec<Block> {
    let mut a = vec![];
    let mut pos = 0;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let mut br = Bits::at(data, (8 * (pos + 4)) as u64);
        let level = (data[pos + 3] - b'0') as u32;
        let mut crc = 0u32;
        loop {
            match read_item_compact(&mut br, level, SymBuf::default())
                .unwrap()
                .0
            {
                CompactItem::Block(mut b) => {
                    b.syms.bytes.shrink_to_fit();
                    crc = crc.rotate_left(1) ^ b.crc;
                    a.push(b);
                }
                CompactItem::End(c) => {
                    assert_eq!(crc, c);
                    break;
                }
            }
        }
        pos = (br.bit_pos() as usize + 7) / 8;
    }
    a
}
pub fn entry() {
    let k = Kernels::detect();
    assert!(super::front_fast(k));
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let reps = args[2].parse::<usize>().unwrap();
    let mut u = Scratch::new();
    let mut r = Runs::default();
    let mut q = Runs::default();
    checks(k, &mut u, &mut r, &mut q);
    let blocks = load(&data);
    let mut out = Vec::new();
    let mut rows = 0usize;
    let mut runs = 0usize;
    let mut fall = 0;
    for b in &blocks {
        equal(b, k, &mut u, &mut r, &mut q);
        if unsafe { acquire(b, &mut u) }.is_none() {
            fall += 1;
        }
        rows += r.len;
        runs += r.runs.len();
        text(b, &r, k, &mut out);
    }
    if let Some(p) = args.get(3) {
        assert!(out == std::fs::read(p).unwrap());
    }
    assert!(out == crate::decode(&data).unwrap());
    println!(
        "{} blocks, {} acquire fallbacks, {} records, {} rows, {} bytes, CRC and output OK",
        blocks.len(),
        fall,
        runs,
        rows,
        out.len()
    );
    for t in 0..reps {
        for &mode in &[
            [0, 1, 2],
            [2, 1, 0],
            [1, 2, 0],
            [0, 2, 1],
            [2, 0, 1],
            [1, 0, 2],
        ][t % 6]
        {
            let start = Instant::now();
            let mut sum = 0;
            for b in &blocks {
                sum += calc(black_box(b), &mut u, &mut r, k, mode).unwrap();
                black_box((&r.runs, &r.counts));
            }
            let ms = start.elapsed().as_secs_f64() * 1e3;
            assert_eq!(sum, rows);
            println!("timing {t} {mode} {ms:.4}");
        }
    }
}
