use mibz2::crc::{self, CleanRle1Result};
use mibz2::Kernels;
use std::ffi::c_void;
extern "C" {
    fn mmap(a: *mut c_void, l: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut c_void;
    fn mprotect(a: *mut c_void, l: usize, p: i32) -> i32;
}
const PG: usize = 4096;
/// A buffer of `n` bytes with PROT_NONE guard pages immediately before and after.
struct Guarded { base: *mut u8, pages: usize }
impl Guarded {
    fn new(n: usize) -> Self {
        let pages = n.div_ceil(PG) + 2;
        unsafe {
            let p = mmap(std::ptr::null_mut(), pages * PG, 3, 0x22, -1, 0) as *mut u8;
            assert!(!p.is_null() && p as isize != -1);
            assert_eq!(mprotect(p as _, PG, 0), 0);
            assert_eq!(mprotect(p.add((pages - 1) * PG) as _, PG, 0), 0);
            Guarded { base: p, pages }
        }
    }
    /// slice ending exactly at the trailing guard
    fn tail(&self, n: usize) -> &mut [u8] { unsafe { std::slice::from_raw_parts_mut(self.base.add((self.pages - 1) * PG - n), n) } }
    /// slice starting exactly after the leading guard
    fn head(&self, n: usize) -> &mut [u8] { unsafe { std::slice::from_raw_parts_mut(self.base.add(PG), n) } }
}
const MAGIC: u64 = 0x3141_5926_5359;
fn read48(d: &[u8], bit: u64) -> Option<u64> {
    if bit + 48 > d.len() as u64 * 8 { return None; }
    let mut v = 0u64;
    for j in 0..48 { let b = bit + j; v = (v << 1) | ((d[(b / 8) as usize] >> (7 - b % 8)) & 1) as u64; }
    Some(v)
}
fn plant(d: &mut [u8], at: u64, m: u64) {
    for j in 0..48 { let b = at + j; if (b / 8) as usize >= d.len() { return; }
        let v = (m >> (47 - j)) & 1; let byte = &mut d[(b / 8) as usize]; let mask = 0x80u8 >> (b % 8);
        *byte = if v == 1 { *byte | mask } else { *byte & !mask }; }
}
struct R(u64);
impl R { fn n(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } }
fn fill(r: &mut R, d: &mut [u8], mode: u64) {
    let mb = [0x31u8, 0x41, 0x59, 0x26, 0x53, 0x59, 0x18, 0xa0, 0x82, 0xc4, 0x9a, 0x99, 0x2c, 0x93, 0x10, 0x62, 0x88, 0x56, 0x4d, 0xac, 0xb2];
    for x in d.iter_mut() { *x = match mode { 0 => r.n() as u8, 1 => mb[(r.n() % mb.len() as u64) as usize], 2 => 0, 3 => 0xff, _ => (r.n() % 3) as u8 }; }
    let bits = d.len() as u64 * 8;
    if bits > 48 { let k = r.n() % 12; for _ in 0..k { let at = r.n() % (bits - 47); plant(d, at, MAGIC); } }
    // magic straddling the very end (truncated)
    if bits >= 48 && r.n() % 2 == 0 { let at = bits - 24 - r.n() % 24; plant(d, at, MAGIC); }
}
fn main() {
    let k = Kernels::detect();
    println!("kernels {:?} avx2_detected {}", k, std::is_x86_feature_detected!("avx2"));
    let mut r = R(0x9E37_79B9_7F4A_7C15);
    // Many stripe splits on short guarded buffers
    let mut sc = 0u64;
    for n in 0..=400usize { let g = Guarded::new(n.max(1)); for mode in [0u64,1,4] { let d = g.tail(n); fill(&mut r, d, mode);
        let want: Vec<u64> = (0..(n as u64 * 8).saturating_sub(47)).filter(|&b| read48(d, b) == Some(MAGIC)).collect();
        for t in 1..=48usize { assert_eq!(mibz2::pooled::block_magics(d, t), want, "split n={n} t={t}"); sc += 1; } } }
    println!("magic splits: {sc} cases ok");
    // Magic scanner
    let mut cases = 0u64; let mut found = 0u64;
    for n in (0..=1100usize).chain([4093, 4094, 4095, 4096, 4097, 8191, 65_540, 131_075, 262_147]) {
        let g = Guarded::new(n.max(1));
        for mode in 0..5 {
            for rep in 0..(if n < 1100 { 3 } else { 1 }) {
                for end in [true, false] {
                    let d: &mut [u8] = if end { g.tail(n) } else { g.head(n) };
                    fill(&mut r, d, mode);
                    let want: Vec<u64> = (0..(n as u64 * 8).saturating_sub(47)).filter(|&b| read48(d, b) == Some(MAGIC)).collect();
                    found += want.len() as u64;
                    for t in [1usize, 2, 3, 5, 7, 10, 13] {
                        let got = mibz2::pooled::block_magics(d, t);
                        assert_eq!(got, want, "magic n={n} mode={mode} rep={rep} end={end} t={t}");
                        cases += 1;
                    }
                }
            }
        }
    }
    println!("magic: {cases} cases, {found} planted/real magics, all equal to brute force (guard pages both ends)");
    // CRC v6
    let ks = [Kernels::scalar(), k];
    let mut cc = 0u64; let mut q = 0u64;
    for n in 0..=1200usize {
        let g = Guarded::new(n.max(1));
        for rep in 0..6 {
            for end in [true, false] {
                let d: &mut [u8] = if end { g.tail(n) } else { g.head(n) };
                for x in d.iter_mut() { *x = r.n() as u8; }
                for i in 1..n { if d[i] == d[i - 1] { d[i] = d[i].wrapping_add(1); } }
                // insert 0..3 quartets / triples at random positions
                let nq = rep % 4;
                for _ in 0..nq { if n >= 4 { let p = (r.n() as usize) % (n - 3); let len = if r.n() % 3 == 0 { 3 } else { 4 + (r.n() % 3) as usize }; let b = r.n() as u8; for j in p..(p + len).min(n) { d[j] = b; } } }
                let has = d.windows(4).any(|w| w[0] == w[1] && w[1] == w[2] && w[2] == w[3]);
                let first = d.windows(4).position(|w| w[0] == w[1] && w[1] == w[2] && w[2] == w[3]);
                for s in [!0u32, 0, 0xDEAD_BEEF] {
                    for kk in ks {
                        let res = crc::try_update_clean_rle1_v6_with(s, d, kk);
                        match res {
                            CleanRle1Result::Clean(c) => { assert!(!has, "missed quartet n={n} first={first:?}"); assert_eq!(c, crc::update_bytewise(s, d), "crc n={n}"); }
                            CleanRle1Result::Quartet { prefix_len, prefix_crc } => {
                                assert!(has, "false quartet n={n}"); q += 1;
                                assert!(prefix_len <= n);
                                assert_eq!(prefix_crc, crc::update_bytewise(s, &d[..prefix_len]), "prefix n={n} pl={prefix_len}");
                                // prefix ends at or before first quartet + 2 (boundary quartet case)
                                assert!(prefix_len <= first.unwrap() + 2, "prefix past quartet n={n} pl={prefix_len} first={first:?}");
                            }
                        }
                        cc += 1;
                    }
                }
            }
        }
    }
    println!("crc v6: {cc} cases ({q} quartet results), all exact (guard pages both ends)");
}
