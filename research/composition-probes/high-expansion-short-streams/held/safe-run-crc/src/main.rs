#![forbid(unsafe_code)]
const POLY: u32 = 0x04c11db7;
const fn tabs() -> [[u32; 256]; 4] {
    let mut t = [[0u32; 256]; 4];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 8 {
            c = if c >> 31 == 1 {
                (c << 1) ^ POLY
            } else {
                c << 1
            };
            k += 1
        }
        t[0][i] = c;
        i += 1
    }
    let mut j = 1;
    while j < 4 {
        let mut i = 0;
        while i < 256 {
            let p = t[j - 1][i];
            t[j][i] = (p << 8) ^ t[0][(p >> 24) as usize];
            i += 1
        }
        j += 1
    }
    t
}
static TABLES: [[u32; 256]; 4] = tabs();
const fn gf2_mul_mod_p(mut a: u32, mut b: u32) -> u32 {
    let mut res = 0u32;
    let mut i = 0;
    while i < 32 {
        let mask = 0u32.wrapping_sub(b & 1);
        res ^= a & mask;
        let carry = 0u32.wrapping_sub(a >> 31);
        a = (a << 1) ^ (POLY & carry);
        b >>= 1;
        i += 1;
    }
    res
}

/// Precomputed GF(2) run-CRC tables (4.4 KiB total, L1-resident):
/// - `lo`: `(x^(8*L) mod P, sum_{j=0..L-1} x^(8*j) mod P)` for `L = 0..256`
/// - `hi`: same for `L = 256 * k`, `k = 0..256`
/// - `pow2`: same for `L = 2^(16 + bit)`, `bit = 0..48`
struct RunCrcTables {
    lo_p: [u32; 256],
    lo_u: [u32; 256],
    hi_p: [u32; 256],
    hi_u: [u32; 256],
    pow2_p: [u32; 48],
    pow2_u: [u32; 48],
}

const fn run_crc_tables() -> RunCrcTables {
    const X8: u32 = 1 << 8;
    let mut lo_p = [0u32; 256];
    let mut lo_u = [0u32; 256];
    let mut p = 1u32;
    let mut u = 0u32;
    let mut i = 0;
    while i < 256 {
        lo_p[i] = p;
        lo_u[i] = u;
        u = gf2_mul_mod_p(u, X8) ^ 1;
        p = gf2_mul_mod_p(p, X8);
        i += 1;
    }
    let step_p = p;
    let step_u = u;

    let mut hi_p = [0u32; 256];
    let mut hi_u = [0u32; 256];
    p = 1;
    u = 0;
    i = 0;
    while i < 256 {
        hi_p[i] = p;
        hi_u[i] = u;
        u = gf2_mul_mod_p(u, step_p) ^ step_u;
        p = gf2_mul_mod_p(p, step_p);
        i += 1;
    }

    let mut pow2_p = [0u32; 48];
    let mut pow2_u = [0u32; 48];
    i = 0;
    while i < 48 {
        pow2_p[i] = p;
        pow2_u[i] = u;
        u = gf2_mul_mod_p(u, p ^ 1);
        p = gf2_mul_mod_p(p, p);
        i += 1;
    }

    RunCrcTables {
        lo_p,
        lo_u,
        hi_p,
        hi_u,
        pow2_p,
        pow2_u,
    }
}

static RUN_CRC: RunCrcTables = run_crc_tables();

#[inline]
fn apply_repeat_scalar(s: u32, t0: u32, p: u32, u: u32) -> u32 {
    gf2_mul_mod_p(s, p) ^ gf2_mul_mod_p(t0, u)
}

#[inline]
pub fn update_repeat(mut s: u32, byte: u8, len: usize) -> u32 {
    let t0 = TABLES[0][byte as usize];
    let lo = len & 0xff;
    if lo != 0 {
        s = apply_repeat_scalar(s, t0, RUN_CRC.lo_p[lo], RUN_CRC.lo_u[lo]);
    }
    let hi = (len >> 8) & 0xff;
    if hi != 0 {
        s = apply_repeat_scalar(s, t0, RUN_CRC.hi_p[hi], RUN_CRC.hi_u[hi]);
    }
    let mut rem = (len as u64) >> 16;
    while rem != 0 {
        let bit = rem.trailing_zeros() as usize;
        s = apply_repeat_scalar(s, t0, RUN_CRC.pow2_p[bit], RUN_CRC.pow2_u[bit]);
        rem &= rem - 1;
    }
    s
}

/// 32x32 carry-less product: operands split into every fourth bit, so that the carries of each integer product stay below the next kept bit
#[inline]
fn cl(a: u32, b: u32) -> u64 {
    const M: u64 = 0x1111_1111_1111_1111;
    let (a, b) = (a as u64, b as u64);
    let s = |v: u64, i: u32| v & ((M & 0xffff_ffff) << i);
    let (a0, a1, a2, a3) = (s(a, 0), s(a, 1), s(a, 2), s(a, 3));
    let (b0, b1, b2, b3) = (s(b, 0), s(b, 1), s(b, 2), s(b, 3));
    let m = |x: u64, y: u64| x.wrapping_mul(y);
    ((m(a0, b0) ^ m(a1, b3) ^ m(a2, b2) ^ m(a3, b1)) & M)
        | ((m(a0, b1) ^ m(a1, b0) ^ m(a2, b3) ^ m(a3, b2)) & (M << 1))
        | ((m(a0, b2) ^ m(a1, b1) ^ m(a2, b0) ^ m(a3, b3)) & (M << 2))
        | ((m(a0, b3) ^ m(a1, b2) ^ m(a2, b1) ^ m(a3, b0)) & (M << 3))
}
#[inline]
fn app(s: u32, t0: u32, p: u32, u: u32) -> u32 {
    let r = cl(s, p) ^ cl(t0, u);
    let h = (r >> 32) as u32;
    (r as u32)
        ^ TABLES[3][(h >> 24) as usize]
        ^ TABLES[2][((h >> 16) & 255) as usize]
        ^ TABLES[1][((h >> 8) & 255) as usize]
        ^ TABLES[0][(h & 255) as usize]
}
pub fn rep(mut s: u32, byte: u8, len: usize) -> u32 {
    let t0 = TABLES[0][byte as usize];
    let lo = len & 255;
    if lo != 0 {
        s = app(s, t0, RUN_CRC.lo_p[lo], RUN_CRC.lo_u[lo])
    }
    let hi = (len >> 8) & 255;
    if hi != 0 {
        s = app(s, t0, RUN_CRC.hi_p[hi], RUN_CRC.hi_u[hi])
    }
    let mut r = (len as u64) >> 16;
    while r != 0 {
        let b = r.trailing_zeros() as usize;
        s = app(s, t0, RUN_CRC.pow2_p[b], RUN_CRC.pow2_u[b]);
        r &= r - 1
    }
    s
}
fn main() {
    let mut x = 1u64;
    for i in 0..2_000_000u64 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let l = (x >> 40) as usize % (if i % 3 == 0 { 300 } else { 5_000_000 });
        assert_eq!(
            rep(x as u32, (x >> 32) as u8, l),
            update_repeat(x as u32, (x >> 32) as u8, l)
        );
    }
    for b in [0u8, 7, 255] {
        let mut w = !0u32;
        for l in 0..2000 {
            assert_eq!(rep(!0, b, l), w);
            w = (w << 8) ^ TABLES[0][((w >> 24) as u8 ^ b) as usize];
        }
    }
    for l in [100usize, 259, 5000, 1_000_000] {
        let n = 3_000_000u32;
        let t = std::time::Instant::now();
        let mut s = 1;
        for _ in 0..n {
            s = rep(s, 9, std::hint::black_box(l))
        }
        let a = t.elapsed().as_nanos() as f64 / n as f64;
        let t = std::time::Instant::now();
        let mut q = 1;
        for _ in 0..n {
            q = update_repeat(q, 9, std::hint::black_box(l))
        }
        println!(
            "len {l}: integer-multiply {a:.1} ns, bit loop {:.1} ns {}",
            t.elapsed().as_nanos() as f64 / n as f64,
            s == q
        )
    }
}
