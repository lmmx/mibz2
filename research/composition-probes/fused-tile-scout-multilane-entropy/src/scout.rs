#![deny(unsafe_op_in_unsafe_fn)]
//! Fixed-address 7-bit `pshufb` entropy scouts:
//! - `BookFused1B` (`T1_fused_1b`): Novel 1-byte fused `(esc:1 | cnt:3 | next:4)` single-`pshufb`
//!   transducer (`4 KiB/book`, `<= 24 KiB` L1d-resident for 6 books, 3-instruction SIMD build,
//!   `movd` + SWAR count + root-anchor exact bit recovery, zero mask table, zero receipts).
//! - `BookPii2B` (`T0_pii_2b`): Matched Rust/SSSE3 implementation of Persistent II's
//!   `clock_tiles.hpp` (`8 KiB/book`, `next: __m128i` + `mask: __m128i`, 2 `pshufb`s + unpacks +
//!   `_pext_u64` + `count_ones` + `_pdep_u64`) for apples-to-apples screening.

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

use crate::bits::Reg;
use crate::huff::{Huff, GROUP, MAX_GROUPS};
use mibz2::ErrorKind;

#[cfg(target_os = "linux")]
#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

#[cfg(target_os = "linux")]
extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}

/// Exact thread CPU time in nanoseconds (`CLOCK_THREAD_CPUTIME_ID = 3` on Linux), immune to VM steal.
pub fn thread_cpu_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        let mut ts = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `ts` is a valid stack `Timespec` and `CLOCK_THREAD_CPUTIME_ID == 3` on Linux.
        unsafe {
            clock_gettime(3, &mut ts);
        }
        (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

/// Exact process CPU time in nanoseconds (`CLOCK_PROCESS_CPUTIME_ID = 2` on Linux).
pub fn process_cpu_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        let mut ts = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `ts` is a valid stack `Timespec` and `CLOCK_PROCESS_CPUTIME_ID == 2` on Linux.
        unsafe {
            clock_gettime(2, &mut ts);
        }
        (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

/// Minimized canonical right-numbered prefix tree (mirroring `research/foundations/tile/clock_tree.hpp`,
/// hardened for arbitrary/incomplete/malformed canonical codebooks via `Option`).
pub struct Tree {
    pub states: usize,
    pub width: usize,
    pub split: [i32; 21],
    pub eob_len: usize,
    /// `branch[s][bit]`: `0` = completed ordinary leaf, `-1` = stop (EOB or depth > h), `> 0` = state.
    /// Sized to `33` because any fitting ceiling has `states <= ids[0] + ids[1] - 1 <= 31`.
    pub branch: [[i32; 2]; 33],
    pub root: i32,
}

impl Tree {
    /// Build minimized canonical tree from precomputed `rem` / `split` (avoids recomputing
    /// histograms across candidate ceilings and updates `buf` in-place with zero `next_buf` copy).
    fn try_build_from_rem(
        rem: &[i32; 21],
        split: &[i32; 21],
        width: usize,
        eob_len: usize,
        h_limit: usize,
        with_eob: bool,
        max_states: usize,
    ) -> Option<Self> {
        let cap = max_states.min(32);
        let h = width.min(h_limit);
        let mut tree = Tree {
            states: 0,
            width,
            split: *split,
            eob_len,
            branch: [[0; 2]; 33],
            root: 0,
        };

        let mut buf = [0i32; 260];
        let rh = rem[h] as usize;
        for slot in &mut buf[..rh] {
            *slot = -1;
        }
        let mut zero_zero_id = 0i32;
        for i in (1..=h).rev() {
            let ri = rem[i] as usize;
            let ri_prev = rem[i - 1] as usize;
            let eob_here = with_eob && i == eob_len;
            // Forward in-place update is exact because `2 * j >= j` and `2 * j + 1 > j`.
            for j in 0..ri_prev {
                let x_idx = 2 * j + 1;
                let y_idx = 2 * j;
                let x = if x_idx < ri {
                    buf[x_idx]
                } else if eob_here && x_idx == ri {
                    -1
                } else {
                    0
                };
                let y = if y_idx < ri {
                    buf[y_idx]
                } else if eob_here && y_idx == ri {
                    -1
                } else {
                    0
                };
                buf[j] = if x == 0 && y == 0 && zero_zero_id != 0 {
                    zero_zero_id
                } else {
                    let id = tree.intern_capped(x, y, cap)?;
                    if x == 0 && y == 0 {
                        zero_zero_id = id;
                    }
                    id
                };
            }
        }
        tree.root = buf[0];
        if tree.root <= 0 {
            return None;
        }
        Some(tree)
    }

    #[inline(always)]
    fn intern_capped(&mut self, x: i32, y: i32, max_states: usize) -> Option<i32> {
        if x == -1 && y == -1 {
            return Some(-1);
        }
        let n = self.states;
        for j in (1..=n).rev() {
            let br = self.branch[j];
            if br[0] == x && br[1] == y {
                return Some(j as i32);
            }
        }
        if n >= max_states {
            return None;
        }
        self.states = n + 1;
        self.branch[n + 1] = [x, y];
        Some((n + 1) as i32)
    }

    #[inline(always)]
    pub fn step(&self, s: i32, bit: usize) -> i32 {
        if s < 0 {
            return -1;
        }
        let p = self.branch[s as usize][bit];
        if p != 0 {
            p
        } else {
            self.root
        }
    }
}

/// Check if a specific ceiling `h` fits `ids[0], ids[1] <= 16`.
/// By the necessary condition `states <= ids[0] + ids[1] - 1 <= 31`, any `h` with
/// `> 31` minimized states bails out immediately in `Tree::try_build_from_rem`.
fn try_ceiling(
    rem: &[i32; 21],
    split: &[i32; 21],
    width: usize,
    eob_len: usize,
    h: usize,
) -> Option<(Tree, usize, [usize; 2], [[i8; 33]; 2], [[i32; 16]; 2])> {
    let t = Tree::try_build_from_rem(rem, split, width, eob_len, h, true, 31)?;
    let mut ids = [0usize; 2];
    let mut label = [[-1i8; 33]; 2];
    let mut live = [[0i32; 16]; 2];
    for a in 0..2 {
        let mut n = 0usize;
        label[a][t.root as usize] = 0;
        live[a][0] = t.root;
        n += 1;
        for s in 1..=(t.states as i32) {
            let r = t.step(s, a);
            if r > 0 && label[a][r as usize] < 0 {
                if n >= 16 {
                    return None;
                }
                label[a][r as usize] = n as i8;
                live[a][n] = r;
                n += 1;
            }
        }
        ids[a] = n;
    }
    Some((t, h, ids, label, live))
}

/// Find the exact deepest ceiling `h` in `min_len..=max_l` where both 1-bit overlap state sets
/// have `<= 16` live states. Preserves exact deepest `h` (identical to `clock_tiles.hpp`).
fn find_fitting_tree(lens: &[u8]) -> Option<(Tree, usize, [usize; 2], [[i8; 33]; 2], [[i32; 16]; 2])> {
    if lens.is_empty() {
        return None;
    }
    let mut num = [0i32; 21];
    let mut min_l = 21usize;
    let mut max_l = 0usize;
    for &d in lens {
        let du = d as usize;
        if du == 0 || du > 20 {
            return None;
        }
        num[du] += 1;
        if du < min_l {
            min_l = du;
        }
        if du > max_l {
            max_l = du;
        }
    }
    if max_l == 0 {
        return None;
    }
    let mut rem = [0i32; 21];
    let mut split = [0i32; 21];
    rem[0] = 1;
    for i in 1..=max_l {
        rem[i] = 2 * rem[i - 1] - num[i];
        if rem[i] < 0 || rem[i] >= 259 {
            return None;
        }
        split[i] = rem[i];
    }
    if rem[max_l] != 0 {
        return None;
    }
    let eob_len = *lens.last().unwrap() as usize;

    for h in (min_l..=max_l).rev() {
        if let Some(res) = try_ceiling(&rem, &split, max_l, eob_len, h) {
            return Some(res);
        }
    }
    None
}

// ============================================================================
// Novel 1-Byte Fused Transducer (`BookFused1B`, 4 KiB/book, 1 pshufb / 7 bits)
// ============================================================================

#[repr(C, align(64))]
pub struct BookFused1B {
    /// 256 rows of 16 bytes (`4 KiB`).
    /// Row `idx = (prev_bit << 7) | window_7bits`, lane `i in 0..16`:
    ///   - bit 7 (`0x80`): `1` if escape/stop occurred in these 7 bits
    ///   - bits 4..6 (`0x70`): `cnt` (`0..=7` completed symbols; if escaped, symbols before escape)
    ///   - bits 0..3 (`0x0F`): `next_state` (`0..15`, `0` = root; `0` when escaped)
    pub tab: [[u8; 16]; 256],
    pub ceiling: usize,
    pub valid: bool,
}

impl Default for BookFused1B {
    fn default() -> Self {
        Self {
            tab: [[0u8; 16]; 256],
            ceiling: 0,
            valid: false,
        }
    }
}

impl BookFused1B {
    /// Build the 4 KiB fused table using 3-instruction SSSE3 semigroup composition
    /// (`pand` + `pshufb` + `paddb`) when SSSE3 is available, else scalar fallback.
    pub fn build(&mut self, lens: &[u8]) -> bool {
        self.valid = false;
        let Some((t, h, ids, label, live)) = find_fitting_tree(lens) else {
            return false;
        };
        self.ceiling = h;

        let mut one = [[0u8; 16]; 4];
        for a in 0..2 {
            for b in 0..2 {
                let row = &mut one[2 * a + b];
                for i in 0..ids[a] {
                    let p = t.branch[live[a][i] as usize][b];
                    row[i] = if p < 0 {
                        0x80
                    } else if p == 0 {
                        0x10 // cnt=1, next=0 (root), esc=0
                    } else {
                        label[b][p as usize] as u8 // cnt=0, next=label[b][p], esc=0
                    };
                }
            }
        }

        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("ssse3") {
            // SAFETY: SSSE3 runtime-checked; `one` is 4 rows and `self.tab` is 256 aligned rows.
            unsafe {
                self.compose_ssse3(&one);
            }
            self.valid = true;
            return true;
        }

        self.compose_scalar(&one);
        self.valid = true;
        true
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "ssse3")]
    unsafe fn compose_ssse3(&mut self, one_bytes: &[[u8; 16]; 4]) {
        // SAFETY: SSSE3 enabled via `#[target_feature]`; all loads/stores stay within fixed arrays.
        unsafe {
            let hi_mask = _mm_set1_epi8(0xF0u8 as i8);
            let mut one = [_mm_setzero_si128(); 4];
            for i in 0..4 {
                one[i] = _mm_loadu_si128(one_bytes[i].as_ptr() as *const __m128i);
            }
            let mut two = [_mm_setzero_si128(); 8];
            let mut three = [_mm_setzero_si128(); 16];
            let mut four = [_mm_setzero_si128(); 32];

            #[inline]
            #[target_feature(enable = "ssse3")]
            fn prod(a: __m128i, b: __m128i, hi_mask: __m128i) -> __m128i {
                // Exact 3-instruction semigroup product:
                // - esc_a == 1 -> pshufb(b, a) == 0, result = (a & 0xF0) + 0 = (1, cnt_a, 0)
                // - esc_a == 0 -> pshufb(b, a) == (esc_b, cnt_b, next_b),
                //   result = (0, cnt_a, 0) + (esc_b, cnt_b, next_b) = (esc_b, cnt_a+cnt_b, next_b)
                //   (cnt_a + cnt_b <= 7, zero carry into bit 7).
                let esc_cnt_a = _mm_and_si128(a, hi_mask);
                let b_sel = _mm_shuffle_epi8(b, a);
                _mm_add_epi8(esc_cnt_a, b_sel)
            }

            // 1 + 1 -> 2 bits (8 rows)
            for i in 0..4 {
                let a = one[i];
                let b_base = (i & 1) << 1;
                for j in 0..2 {
                    two[(i << 1) + j] = prod(a, one[b_base + j], hi_mask);
                }
            }
            // 2 + 1 -> 3 bits (16 rows)
            for i in 0..8 {
                let a = two[i];
                let b_base = (i & 1) << 1;
                for j in 0..2 {
                    three[(i << 1) + j] = prod(a, one[b_base + j], hi_mask);
                }
            }
            // 2 + 2 -> 4 bits (32 rows)
            for i in 0..8 {
                let a = two[i];
                let b_base = (i & 1) << 2;
                for j in 0..4 {
                    four[(i << 2) + j] = prod(a, two[b_base + j], hi_mask);
                }
            }
            // 3 + 4 -> 7 bits (256 rows)
            let dst = self.tab.as_mut_ptr() as *mut __m128i;
            for i in 0..16 {
                let a = three[i];
                let b_base = (i & 1) << 4;
                for j in 0..16 {
                    let v = prod(a, four[b_base + j], hi_mask);
                    _mm_store_si128(dst.add((i << 4) + j), v);
                }
            }
        }
    }

    fn compose_scalar(&mut self, one: &[[u8; 16]; 4]) {
        fn prod_s(a: &[u8; 16], b: &[u8; 16]) -> [u8; 16] {
            let mut out = [0u8; 16];
            for i in 0..16 {
                let av = a[i];
                if (av & 0x80) != 0 {
                    out[i] = av & 0xF0;
                } else {
                    let bv = b[(av & 0x0F) as usize];
                    out[i] = (av & 0xF0).wrapping_add(bv);
                }
            }
            out
        }
        let mut two = [[0u8; 16]; 8];
        let mut three = [[0u8; 16]; 16];
        let mut four = [[0u8; 16]; 32];
        for i in 0..4 {
            for j in 0..2 {
                two[(i << 1) + j] = prod_s(&one[i], &one[((i & 1) << 1) + j]);
            }
        }
        for i in 0..8 {
            for j in 0..2 {
                three[(i << 1) + j] = prod_s(&two[i], &one[((i & 1) << 1) + j]);
            }
        }
        for i in 0..8 {
            for j in 0..4 {
                four[(i << 2) + j] = prod_s(&two[i], &two[((i & 1) << 2) + j]);
            }
        }
        for i in 0..16 {
            for j in 0..16 {
                self.tab[(i << 4) + j] = prod_s(&three[i], &four[((i & 1) << 4) + j]);
            }
        }
    }
}

/// An exact coarse intra-block checkpoint (start of a lane / packet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub bit_pos: u64,
    pub run_idx: usize,
    pub rem_syms: usize,
    pub sym_offset: usize,
}

#[derive(Clone, Debug)]
pub struct ScoutOutcome {
    /// Emitted coarse checkpoints (not including lane 0 at block start).
    pub checkpoints: Vec<Checkpoint>,
    /// Set if EOB was reached during scouting (e.g., 100% scout or short block).
    pub eob_bit: Option<u64>,
    pub total_syms: usize,
    pub escapes: usize,
}

/// Scout a block with `BookFused1B`, stopping as soon as all `targets` (ascending symbol
/// offsets) are emitted or `EOB` is reached. If `targets` is empty, scouts 100% to `EOB`.
///
/// Exactness guarantee: every emitted `Checkpoint` and `eob_bit` is 100% identical to
/// decoding sequentially with `tables` from `start_bit`.
pub fn scout_fused_1b(
    data: &[u8],
    start_bit: u64,
    books: &[BookFused1B; MAX_GROUPS],
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    targets: &[usize],
) -> Result<ScoutOutcome, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("ssse3") && std::is_x86_feature_detected!("bmi2") {
        // SAFETY: SSSE3 + BMI2 runtime-checked; all memory accesses are bounds-checked before entry.
        return unsafe { scout_fused_1b_ssse3(data, start_bit, books, tables, runs, targets) };
    }
    Err(ErrorKind::BadHuffmanCode)
}

/// Helper: step 8 7-bit tiles using 1 `pshufb` per tile and XMM unpack tree + single `movq`
/// extraction (7 SIMD unpacks + 1 XMM->GPR transfer instead of 8 `movd` + 8 `movzbl` + 7 `shl` + 7 `or`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3")]
#[inline]
unsafe fn step8_fused_ssse3(tab: *const __m128i, u: u64, state: &mut __m128i) -> u64 {
    // SAFETY: `tab` points to 256 aligned 16-byte rows; every index is masked to `0..=255`.
    unsafe {
        let mut s = *state;
        let r0 = _mm_load_si128(tab.add((u >> 56) as usize));
        let r1 = _mm_load_si128(tab.add(((u >> 49) & 0xff) as usize));
        let r2 = _mm_load_si128(tab.add(((u >> 42) & 0xff) as usize));
        let r3 = _mm_load_si128(tab.add(((u >> 35) & 0xff) as usize));
        let r4 = _mm_load_si128(tab.add(((u >> 28) & 0xff) as usize));
        let r5 = _mm_load_si128(tab.add(((u >> 21) & 0xff) as usize));
        let r6 = _mm_load_si128(tab.add(((u >> 14) & 0xff) as usize));
        let r7 = _mm_load_si128(tab.add(((u >> 7) & 0xff) as usize));

        let s0 = _mm_shuffle_epi8(r0, s);
        let s1 = _mm_shuffle_epi8(r1, s0);
        let s2 = _mm_shuffle_epi8(r2, s1);
        let s3 = _mm_shuffle_epi8(r3, s2);
        let s4 = _mm_shuffle_epi8(r4, s3);
        let s5 = _mm_shuffle_epi8(r5, s4);
        let s6 = _mm_shuffle_epi8(r6, s5);
        s = _mm_shuffle_epi8(r7, s6);
        *state = s;

        let ab = _mm_unpacklo_epi8(s0, s1);
        let cd = _mm_unpacklo_epi8(s2, s3);
        let ef = _mm_unpacklo_epi8(s4, s5);
        let gh = _mm_unpacklo_epi8(s6, s);
        let abcd = _mm_unpacklo_epi16(ab, cd);
        let efgh = _mm_unpacklo_epi16(ef, gh);
        _mm_cvtsi128_si64(_mm_unpacklo_epi32(abcd, efgh)) as u64
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3,bmi2")]
unsafe fn scout_fused_1b_ssse3(
    data: &[u8],
    start_bit: u64,
    books: &[BookFused1B; MAX_GROUPS],
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    targets: &[usize],
) -> Result<ScoutOutcome, ErrorKind> {
    let data_len = data.len();
    let mut checkpoints = Vec::with_capacity(targets.len());
    let mut next_target_idx = 0usize;
    let mut cur_bit = start_bit;
    let mut total_syms = 0usize;
    let mut escapes = 0usize;

    for (run_idx, &(g_u8, n_u16)) in runs.iter().enumerate() {
        let g = g_u8 as usize;
        let book = &books[g];
        let huff = &tables[g];
        let mut run_rem = (n_u16 as usize) * GROUP;

        while run_rem > 0 {
            let next_target = targets.get(next_target_idx).copied();
            let stop_at_target = match next_target {
                Some(tgt) => {
                    if total_syms >= tgt {
                        checkpoints.push(Checkpoint {
                            bit_pos: cur_bit,
                            run_idx,
                            rem_syms: run_rem,
                            sym_offset: total_syms,
                        });
                        next_target_idx += 1;
                        if next_target_idx >= targets.len() {
                            return Ok(ScoutOutcome {
                                checkpoints,
                                eob_bit: None,
                                total_syms,
                                escapes,
                            });
                        }
                        continue;
                    }
                    tgt - total_syms
                }
                None => usize::MAX,
            };

            // Cap fast loop budget at min(run_rem, symbols to next target checkpoint).
            let step_cap = run_rem.min(stop_at_target);
            let mut budget = step_cap;

            if !book.valid || cur_bit == 0 || step_cap <= 8 {
                // Exact scalar fallback for invalid book or tiny tail.
                let mut r = Reg::at(data, cur_bit);
                while budget > 0 {
                    let s = huff.decode_one(&mut r, data)?;
                    if s == huff.eob {
                        if r.overran(data) {
                            return Err(ErrorKind::Truncated);
                        }
                        return Ok(ScoutOutcome {
                            checkpoints,
                            eob_bit: Some(r.bit_pos()),
                            total_syms,
                            escapes,
                        });
                    }
                    budget -= 1;
                    run_rem -= 1;
                    total_syms += 1;
                }
                cur_bit = r.bit_pos();
                continue;
            }

            let tab_ptr = book.tab.as_ptr() as *const __m128i;
            // SAFETY: SSSE3 active; zero state = root (state 0).
            let mut state = _mm_setzero_si128();
            let mut i = cur_bit;
            let off = ((i - 1) & 7) as u32;
            let mut ptr = ((i - 1) >> 3) as usize;

            // Anchor tracks an exact root boundary (bit, remaining budget in step_cap).
            let mut anchor_bit = i;
            let mut anchor_budget = budget;
            let mut anchor_packed = 0u64;
            let mut anchor_has_packed = false;

            let mut broke_packed = 0u64;
            let mut broke_esc_mask = 0u64;
            let mut broke_eof = false;

            loop {
                if ptr + 8 > data_len {
                    broke_eof = true;
                    break;
                }
                // SAFETY: `ptr + 8 <= data_len` checked immediately above.
                let raw = unsafe {
                    u64::from_be_bytes(*(data.as_ptr().add(ptr) as *const [u8; 8]))
                };
                let u = raw << off;
                // SAFETY: `tab_ptr` has 256 aligned 16-byte rows.
                let packed = unsafe { step8_fused_ssse3(tab_ptr, u, &mut state) };

                let esc_mask = packed & 0x8080_8080_8080_8080;
                if esc_mask != 0 {
                    broke_packed = packed;
                    broke_esc_mask = esc_mask;
                    break;
                }
                let cnt = (((packed >> 4) & 0x0707_0707_0707_0707)
                    .wrapping_mul(0x0101_0101_0101_0101)
                    >> 56) as usize;
                if cnt >= budget {
                    broke_packed = packed;
                    break;
                }
                // Check if any of the 8 tiles ended at state 0 (root): carry-free SWAR detect.
                // Each byte of `low4` is in `0..=15`; adding `0x7F` yields `0x7F` iff 0 and
                // `0x80..=0x8E` otherwise (never carries into the next byte).
                let low4 = packed & 0x0F0F_0F0F_0F0F_0F0F;
                let zm = !low4.wrapping_add(0x7F7F_7F7F_7F7F_7F7F) & 0x8080_8080_8080_8080;
                if zm != 0 {
                    anchor_packed = packed;
                    anchor_bit = i;
                    anchor_budget = budget;
                    anchor_has_packed = true;
                }
                budget -= cnt;
                i += 56;
                ptr += 7;
            }

            // Resolve the saved anchor to an exact `(replay_bit, replay_budget)` at a root boundary.
            let (mut replay_bit, mut replay_budget) = if anchor_has_packed {
                let low4 = anchor_packed & 0x0F0F_0F0F_0F0F_0F0F;
                let zm = !low4.wrapping_add(0x7F7F_7F7F_7F7F_7F7F) & 0x8080_8080_8080_8080;
                let j = 7 - (zm.leading_zeros() >> 3) as usize;
                let mask_le = u64::MAX >> ((7 - j) * 8);
                let c_le = (((anchor_packed & mask_le) >> 4) & 0x0707_0707_0707_0707)
                    .wrapping_mul(0x0101_0101_0101_0101)
                    >> 56;
                (anchor_bit + 7 * (j as u64 + 1), anchor_budget - c_le as usize)
            } else {
                (anchor_bit, anchor_budget)
            };

            // Also advance replay anchor inside the breaking group strictly before escape/budget!
            if !broke_eof {
                let first_esc_lane = if broke_esc_mask != 0 {
                    (broke_esc_mask.trailing_zeros() >> 3) as usize
                } else {
                    8
                };
                let mut cum = 0usize;
                let mut best_j = None;
                let mut best_cum = 0usize;
                for j in 0..first_esc_lane {
                    let b = ((broke_packed >> (j * 8)) & 0xff) as u8;
                    let c = ((b >> 4) & 7) as usize;
                    if cum + c > budget {
                        break;
                    }
                    cum += c;
                    if (b & 0x0F) == 0 {
                        best_j = Some(j);
                        best_cum = cum;
                    }
                    if cum == budget {
                        break;
                    }
                }
                if let Some(j) = best_j {
                    replay_bit = i + 7 * (j as u64 + 1);
                    replay_budget = budget - best_cum;
                }
            }

            // Now replay from `(replay_bit, replay_budget)` using exact `huff.decode_one`.
            let done_before_replay = step_cap - replay_budget;
            run_rem -= done_before_replay;
            total_syms += done_before_replay;

            let mut r = Reg::at(data, replay_bit);
            if broke_esc_mask != 0 {
                escapes += 1;
                let first_esc_lane = (broke_esc_mask.trailing_zeros() >> 3) as u64;
                let clear_bit = i + 7 * (first_esc_lane + 1);
                let mut rem_b = replay_budget;
                while rem_b > 0 {
                    let s = huff.decode_one(&mut r, data)?;
                    if s == huff.eob {
                        if r.overran(data) {
                            return Err(ErrorKind::Truncated);
                        }
                        return Ok(ScoutOutcome {
                            checkpoints,
                            eob_bit: Some(r.bit_pos()),
                            total_syms,
                            escapes,
                        });
                    }
                    rem_b -= 1;
                    run_rem -= 1;
                    total_syms += 1;
                    if r.bit_pos() >= clear_bit {
                        break;
                    }
                }
                cur_bit = r.bit_pos();
            } else {
                // Either `cnt >= budget` (selector cut or checkpoint) OR near EOF.
                let mut rem_b = replay_budget;
                while rem_b > 0 {
                    let s = huff.decode_one(&mut r, data)?;
                    if s == huff.eob {
                        if r.overran(data) {
                            return Err(ErrorKind::Truncated);
                        }
                        return Ok(ScoutOutcome {
                            checkpoints,
                            eob_bit: Some(r.bit_pos()),
                            total_syms,
                            escapes,
                        });
                    }
                    rem_b -= 1;
                    run_rem -= 1;
                    total_syms += 1;
                }
                if r.pos > data_len && r.overran(data) {
                    return Err(ErrorKind::Truncated);
                }
                cur_bit = r.bit_pos();
            }
        }
    }

    Err(ErrorKind::SelectorOverrun)
}

// ============================================================================
// Matched Persistent II 2-pshufb Comparator (`BookPii2B`, 8 KiB/book)
// ============================================================================

#[repr(C, align(32))]
#[derive(Clone, Copy)]
pub struct RowPii2B {
    pub next: [u8; 16],
    pub mask: [u8; 16],
}

#[repr(C, align(64))]
pub struct BookPii2B {
    pub tab: [RowPii2B; 256],
    pub split: [i32; 21],
    pub eob_len: usize,
    pub width: usize,
    /// Exact Kraft probability mass of escaped codewords scaled by 1024: `(rem[h] * 1024) >> h`.
    pub esc_mass_x1024: u32,
    pub valid: bool,
}

impl Default for BookPii2B {
    fn default() -> Self {
        Self {
            tab: [RowPii2B {
                next: [0; 16],
                mask: [0; 16],
            }; 256],
            split: [0; 21],
            eob_len: 0,
            width: 0,
            esc_mass_x1024: 1024,
            valid: false,
        }
    }
}

impl BookPii2B {
    pub fn build(&mut self, lens: &[u8]) -> bool {
        self.build_gated(lens, u32::MAX)
    }

    /// Build only if the header-exact Kraft escape mass `(rem[h] * 1024) >> h <= max_esc_x1024`.
    /// Rejects high-escape books (e.g., `records.bz2` 18.3% escapes) before running SIMD compose!
    pub fn build_gated(&mut self, lens: &[u8], max_esc_x1024: u32) -> bool {
        self.valid = false;
        self.esc_mass_x1024 = 1024;
        let Some((t, h, ids, label, live)) = find_fitting_tree(lens) else {
            return false;
        };
        let esc_mass = ((t.split[h] as u64 * 1024) >> h) as u32;
        self.esc_mass_x1024 = esc_mass;
        if esc_mass > max_esc_x1024 {
            return false;
        }
        self.eob_len = t.eob_len;
        self.width = t.width;
        self.split = t.split;

        let mut one = [RowPii2B {
            next: [0; 16],
            mask: [0; 16],
        }; 4];
        for a in 0..2 {
            for b in 0..2 {
                let r = &mut one[2 * a + b];
                for i in 0..ids[a] {
                    let p = t.branch[live[a][i] as usize][b];
                    r.mask[i] = u8::from(p == 0);
                    r.next[i] = if p < 0 {
                        128
                    } else if p == 0 {
                        0
                    } else {
                        label[b][p as usize] as u8
                    };
                }
            }
        }

        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("ssse3") {
            // SAFETY: SSSE3 runtime-checked; fixed array bounds.
            unsafe {
                self.compose_ssse3(&one);
            }
            self.valid = true;
            return true;
        }
        false
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "ssse3")]
    unsafe fn compose_ssse3(&mut self, one_rows: &[RowPii2B; 4]) {
        #[derive(Clone, Copy)]
        struct XRow {
            next: __m128i,
            mask: __m128i,
        }
        // SAFETY: SSSE3 active; all arrays fixed size.
        unsafe {
            let sign = _mm_set1_epi8(-128);
            let mut one = [XRow {
                next: _mm_setzero_si128(),
                mask: _mm_setzero_si128(),
            }; 4];
            for i in 0..4 {
                one[i].next = _mm_loadu_si128(one_rows[i].next.as_ptr() as *const __m128i);
                one[i].mask = _mm_loadu_si128(one_rows[i].mask.as_ptr() as *const __m128i);
            }
            #[inline]
            #[target_feature(enable = "ssse3")]
            fn prod<const D: i32, const LAST: bool>(a: XRow, b: XRow, sign: __m128i) -> XRow {
                let keep = _mm_and_si128(a.next, sign);
                let next = _mm_or_si128(keep, _mm_shuffle_epi8(b.next, a.next));
                let mut mask =
                    _mm_or_si128(a.mask, _mm_slli_epi16::<D>(_mm_shuffle_epi8(b.mask, a.next)));
                if LAST {
                    mask = _mm_or_si128(mask, _mm_and_si128(next, sign));
                }
                XRow { next, mask }
            }
            let z = XRow {
                next: _mm_setzero_si128(),
                mask: _mm_setzero_si128(),
            };
            let mut two = [z; 8];
            let mut three = [z; 16];
            let mut four = [z; 32];
            for i in 0..4 {
                for j in 0..2 {
                    two[(i << 1) + j] = prod::<1, false>(one[i], one[((i & 1) << 1) + j], sign);
                }
            }
            for i in 0..8 {
                for j in 0..2 {
                    three[(i << 1) + j] = prod::<2, false>(two[i], one[((i & 1) << 1) + j], sign);
                }
            }
            for i in 0..8 {
                for j in 0..4 {
                    four[(i << 2) + j] = prod::<2, false>(two[i], two[((i & 1) << 2) + j], sign);
                }
            }
            for i in 0..16 {
                for j in 0..16 {
                    let v = prod::<3, true>(three[i], four[((i & 1) << 4) + j], sign);
                    let dst = &mut self.tab[(i << 4) + j];
                    _mm_storeu_si128(dst.next.as_mut_ptr() as *mut __m128i, v.next);
                    _mm_storeu_si128(dst.mask.as_mut_ptr() as *mut __m128i, v.mask);
                }
            }
        }
    }

    #[inline(always)]
    fn escape(&self, data: &[u8], i: u64) -> Result<i32, ErrorKind> {
        let p = (i >> 3) as usize;
        let mut buf = [0u8; 8];
        let avail = data.len().saturating_sub(p).min(8);
        buf[..avail].copy_from_slice(&data[p..p + avail]);
        let u = u64::from_be_bytes(buf) << (i & 7);
        for d in 1..=self.width {
            let j = ((!u) >> (64 - d)) as i32;
            if j >= self.split[d] {
                return Ok(if d == self.eob_len && j == self.split[d] {
                    -(d as i32)
                } else {
                    d as i32
                });
            }
        }
        Err(ErrorKind::BadHuffmanCode)
    }
}

/// Matched Persistent II 100% block scan (`clock_tiles.hpp` verbatim logic in Rust/SSSE3+BMI2+POPCNT).
pub fn scout_pii_2b(
    data: &[u8],
    start_bit: u64,
    books: &[BookPii2B; MAX_GROUPS],
    runs: &[(u8, u16)],
) -> Result<(u64, usize, usize), ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("ssse3")
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("popcnt")
    {
        // SAFETY: SSSE3 + BMI2 + POPCNT runtime-checked.
        return unsafe { scout_pii_2b_ssse3(data, start_bit, books, runs) };
    }
    Err(ErrorKind::BadHuffmanCode)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3,bmi2,popcnt")]
unsafe fn scout_pii_2b_ssse3(
    data: &[u8],
    start_bit: u64,
    books: &[BookPii2B; MAX_GROUPS],
    runs: &[(u8, u16)],
) -> Result<(u64, usize, usize), ErrorKind> {
    const FAIL: u64 = 0x8080_8080_8080_8080;
    let data_len = data.len();
    let mut i = start_bit;
    let mut words = 0usize;
    let mut escapes = 0usize;

    for &(g_u8, n_u16) in runs {
        let t = &books[g_u8 as usize];
        if !t.valid {
            return Err(ErrorKind::BadHuffmanCode);
        }
        let mut budget = (n_u16 as usize) * GROUP;
        words += budget;
        loop {
            let mut state = _mm_setzero_si128();
            let mut back = 0u64;
            let off = ((i - 1) & 7) as u32;
            let mut ptr = ((i - 1) >> 3) as usize;
            let mut m: u64;
            loop {
                if ptr + 8 > data_len {
                    return Err(ErrorKind::Truncated);
                }
                // SAFETY: `ptr + 8 <= data_len` checked above.
                let bits = unsafe {
                    u64::from_be_bytes(*(data.as_ptr().add(ptr) as *const [u8; 8]))
                };
                let u = bits << off;
                let tab = t.tab.as_ptr();
                macro_rules! turn {
                    ($sh:expr) => {{
                        // SAFETY: index masked to `0..=255`, `tab` has 256 `RowPii2B` elements.
                        let r = unsafe { &*tab.add(((u >> $sh) & 0xff) as usize) };
                        let rmask =
                            unsafe { _mm_load_si128(r.mask.as_ptr() as *const __m128i) };
                        let rnext =
                            unsafe { _mm_load_si128(r.next.as_ptr() as *const __m128i) };
                        let v = _mm_shuffle_epi8(rmask, state);
                        state = _mm_shuffle_epi8(rnext, state);
                        v
                    }};
                }
                let a = turn!(56);
                let b = turn!(49);
                let c = turn!(42);
                let d = turn!(35);
                let e = turn!(28);
                let f = turn!(21);
                let g = turn!(14);
                let h = turn!(7);
                let ab = _mm_unpacklo_epi8(a, b);
                let cd = _mm_unpacklo_epi8(c, d);
                let ef = _mm_unpacklo_epi8(e, f);
                let gh = _mm_unpacklo_epi8(g, h);
                let abcd = _mm_unpacklo_epi16(ab, cd);
                let efgh = _mm_unpacklo_epi16(ef, gh);
                let result = _mm_cvtsi128_si64(_mm_unpacklo_epi32(abcd, efgh)) as u64;

                m = _pext_u64(result, !FAIL);
                let excess = result & FAIL;
                if excess != 0 {
                    m = _pext_u64(result & (excess - 1), !FAIL);
                    break;
                }
                let cnt = m.count_ones() as usize;
                if cnt >= budget {
                    break;
                }
                budget -= cnt;
                back = m;
                i += 56;
                ptr += 7;
            }
            let cnt = m.count_ones() as usize;
            if cnt >= budget {
                let p = _pdep_u64(1u64 << (budget - 1), m).trailing_zeros() as u64 + 1;
                i += p;
                break;
            }
            escapes += 1;
            budget -= cnt;
            if m != 0 {
                i += (64 - m.leading_zeros()) as u64;
            } else if back != 0 {
                let delta = 8i64 - (back.leading_zeros() as i64);
                i = (i as i64 + delta) as u64;
            }
            let d = t.escape(data, i)?;
            i += d.unsigned_abs() as u64;
            budget -= 1;
            if d < 0 {
                // Note: `words - budget - 1` excludes EOB symbol itself (matching SymBuf.bytes.len()).
                return Ok((i, words - budget - 1, escapes));
            }
            if budget == 0 {
                break;
            }
        }
    }
    Err(ErrorKind::SelectorOverrun)
}

/// Partial-target Persistent II `BookPii2B` scout: stops as soon as all `targets` (ascending
/// symbol offsets) are emitted, or at EOB if `targets` is empty. Zero breaking-group re-evaluation!
pub fn scout_pii_2b_targets(
    data: &[u8],
    start_bit: u64,
    books: &[BookPii2B; MAX_GROUPS],
    runs: &[(u8, u16)],
    targets: &[usize],
) -> Result<ScoutOutcome, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("ssse3")
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("popcnt")
    {
        // SAFETY: SSSE3 + BMI2 + POPCNT runtime-checked.
        return unsafe { scout_pii_2b_targets_ssse3(data, start_bit, books, runs, targets) };
    }
    Err(ErrorKind::BadHuffmanCode)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3,bmi2,popcnt")]
unsafe fn scout_pii_2b_targets_ssse3(
    data: &[u8],
    start_bit: u64,
    books: &[BookPii2B; MAX_GROUPS],
    runs: &[(u8, u16)],
    targets: &[usize],
) -> Result<ScoutOutcome, ErrorKind> {
    const FAIL: u64 = 0x8080_8080_8080_8080;
    let data_len = data.len();
    let mut checkpoints = Vec::with_capacity(targets.len());
    let mut next_target_idx = 0usize;
    let mut i = start_bit;
    let mut total_syms = 0usize;
    let mut escapes = 0usize;

    for (run_idx, &(g_u8, n_u16)) in runs.iter().enumerate() {
        let t = &books[g_u8 as usize];
        if !t.valid {
            return Err(ErrorKind::BadHuffmanCode);
        }
        let mut run_rem = (n_u16 as usize) * GROUP;

        while run_rem > 0 {
            let stop_at_target = match targets.get(next_target_idx).copied() {
                Some(tgt) => {
                    if total_syms >= tgt {
                        checkpoints.push(Checkpoint {
                            bit_pos: i,
                            run_idx,
                            rem_syms: run_rem,
                            sym_offset: total_syms,
                        });
                        next_target_idx += 1;
                        if next_target_idx >= targets.len() {
                            return Ok(ScoutOutcome {
                                checkpoints,
                                eob_bit: None,
                                total_syms,
                                escapes,
                            });
                        }
                        continue;
                    }
                    tgt - total_syms
                }
                None => usize::MAX,
            };

            let step_cap = run_rem.min(stop_at_target);
            let mut budget = step_cap;
            let mut state = _mm_setzero_si128();
            let mut back = 0u64;
            let off = ((i - 1) & 7) as u32;
            let mut ptr = ((i - 1) >> 3) as usize;
            let mut m: u64;
            loop {
                if ptr + 8 > data_len {
                    return Err(ErrorKind::Truncated);
                }
                // SAFETY: `ptr + 8 <= data_len` checked above.
                let bits = unsafe {
                    u64::from_be_bytes(*(data.as_ptr().add(ptr) as *const [u8; 8]))
                };
                let u = bits << off;
                let tab = t.tab.as_ptr();
                macro_rules! turn {
                    ($sh:expr) => {{
                        // SAFETY: index masked to `0..=255`, `tab` has 256 `RowPii2B` elements.
                        let r = unsafe { &*tab.add(((u >> $sh) & 0xff) as usize) };
                        let rmask =
                            unsafe { _mm_load_si128(r.mask.as_ptr() as *const __m128i) };
                        let rnext =
                            unsafe { _mm_load_si128(r.next.as_ptr() as *const __m128i) };
                        let v = _mm_shuffle_epi8(rmask, state);
                        state = _mm_shuffle_epi8(rnext, state);
                        v
                    }};
                }
                let a = turn!(56);
                let b = turn!(49);
                let c = turn!(42);
                let d = turn!(35);
                let e = turn!(28);
                let f = turn!(21);
                let g = turn!(14);
                let h = turn!(7);
                let ab = _mm_unpacklo_epi8(a, b);
                let cd = _mm_unpacklo_epi8(c, d);
                let ef = _mm_unpacklo_epi8(e, f);
                let gh = _mm_unpacklo_epi8(g, h);
                let abcd = _mm_unpacklo_epi16(ab, cd);
                let efgh = _mm_unpacklo_epi16(ef, gh);
                let result = _mm_cvtsi128_si64(_mm_unpacklo_epi32(abcd, efgh)) as u64;

                m = _pext_u64(result, !FAIL);
                let excess = result & FAIL;
                if excess != 0 {
                    m = _pext_u64(result & (excess - 1), !FAIL);
                    break;
                }
                let cnt = m.count_ones() as usize;
                if cnt >= budget {
                    break;
                }
                budget -= cnt;
                back = m;
                i += 56;
                ptr += 7;
            }
            let cnt = m.count_ones() as usize;
            if cnt >= budget {
                let p = _pdep_u64(1u64 << (budget - 1), m).trailing_zeros() as u64 + 1;
                i += p;
                run_rem -= step_cap;
                total_syms += step_cap;
                continue;
            }
            escapes += 1;
            let done_before_esc = step_cap - budget + cnt;
            if m != 0 {
                i += (64 - m.leading_zeros()) as u64;
            } else if back != 0 {
                let delta = 8i64 - (back.leading_zeros() as i64);
                i = (i as i64 + delta) as u64;
            }
            let d = t.escape(data, i)?;
            i += d.unsigned_abs() as u64;
            if d < 0 {
                total_syms += done_before_esc;
                return Ok(ScoutOutcome {
                    checkpoints,
                    eob_bit: Some(i),
                    total_syms,
                    escapes,
                });
            }
            let done = done_before_esc + 1;
            run_rem -= done;
            total_syms += done;
        }
    }
    Err(ErrorKind::SelectorOverrun)
}

// ============================================================================
// Novel Split-Array Lazy-Mask Transducer (`BookLazyMask` / `T2_lazy_mask`)
// Hot loop (`budget > 56`): ONLY 1 `pshufb`/7b over `4 KiB` `fused[256]` (<= 24 KiB L1d!)
// Cut (`budget <= 56`) or Escape (`0.16%`): lazy `mask[256]` -> 1-insn `_pdep_u64` cut!
// ============================================================================

#[repr(C, align(64))]
pub struct BookLazyMask {
    /// Hot `4 KiB` fused table: `(esc:1 | cnt:3 | next:4)` — ONLY table touched on non-breaking groups!
    pub fused: [[u8; 16]; 256],
    /// Cold `4 KiB` mask table: 7-bit boundary mask + bit-7 stop — ONLY touched on cut/escape!
    pub mask: [[u8; 16]; 256],
    pub split: [i32; 21],
    pub eob_len: usize,
    pub width: usize,
    pub ceiling: usize,
    pub esc_mass_x1024: u32,
    pub valid: bool,
}

impl Default for BookLazyMask {
    fn default() -> Self {
        Self {
            fused: [[0u8; 16]; 256],
            mask: [[0u8; 16]; 256],
            split: [0; 21],
            eob_len: 0,
            width: 0,
            ceiling: 0,
            esc_mass_x1024: 1024,
            valid: false,
        }
    }
}

impl BookLazyMask {
    pub fn build(&mut self, lens: &[u8]) -> bool {
        self.build_gated(lens, u32::MAX)
    }

    /// Build only if header-exact Kraft escape mass `(rem[h] * 1024) >> h <= max_esc_x1024`.
    pub fn build_gated(&mut self, lens: &[u8], max_esc_x1024: u32) -> bool {
        self.valid = false;
        self.esc_mass_x1024 = 1024;
        let Some((t, h, ids, label, live)) = find_fitting_tree(lens) else {
            return false;
        };
        let esc_mass = ((t.split[h] as u64 * 1024) >> h) as u32;
        self.esc_mass_x1024 = esc_mass;
        if esc_mass > max_esc_x1024 {
            return false;
        }
        self.ceiling = h;
        self.eob_len = t.eob_len;
        self.width = t.width;
        self.split = t.split;

        let mut one_f = [[0u8; 16]; 4];
        let mut one_m = [[0u8; 16]; 4];
        for a in 0..2 {
            for b in 0..2 {
                let idx = 2 * a + b;
                for i in 0..ids[a] {
                    let p = t.branch[live[a][i] as usize][b];
                    one_m[idx][i] = u8::from(p == 0);
                    one_f[idx][i] = if p < 0 {
                        0x80
                    } else if p == 0 {
                        0x10
                    } else {
                        label[b][p as usize] as u8
                    };
                }
            }
        }

        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("ssse3") {
            // SAFETY: SSSE3 runtime-checked; fixed array bounds.
            unsafe {
                self.compose_ssse3(&one_f, &one_m);
            }
            self.valid = true;
            return true;
        }
        false
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "ssse3")]
    unsafe fn compose_ssse3(&mut self, one_f: &[[u8; 16]; 4], one_m: &[[u8; 16]; 4]) {
        #[derive(Clone, Copy)]
        struct XRow {
            f: __m128i,
            m: __m128i,
        }
        // SAFETY: SSSE3 active; fixed array bounds.
        unsafe {
            let hi_mask = _mm_set1_epi8(0xF0u8 as i8);
            let sign = _mm_set1_epi8(-128);
            let z = XRow {
                f: _mm_setzero_si128(),
                m: _mm_setzero_si128(),
            };
            let mut one = [z; 4];
            for i in 0..4 {
                one[i].f = _mm_loadu_si128(one_f[i].as_ptr() as *const __m128i);
                one[i].m = _mm_loadu_si128(one_m[i].as_ptr() as *const __m128i);
            }
            #[inline]
            #[target_feature(enable = "ssse3")]
            fn prod<const D: i32, const LAST: bool>(
                a: XRow,
                b: XRow,
                hi_mask: __m128i,
                sign: __m128i,
            ) -> XRow {
                let esc_cnt_a = _mm_and_si128(a.f, hi_mask);
                let f = _mm_add_epi8(esc_cnt_a, _mm_shuffle_epi8(b.f, a.f));
                let mut m = _mm_or_si128(a.m, _mm_slli_epi16::<D>(_mm_shuffle_epi8(b.m, a.f)));
                if LAST {
                    m = _mm_or_si128(m, _mm_and_si128(f, sign));
                }
                XRow { f, m }
            }
            let mut two = [z; 8];
            let mut three = [z; 16];
            let mut four = [z; 32];
            for i in 0..4 {
                for j in 0..2 {
                    two[(i << 1) + j] =
                        prod::<1, false>(one[i], one[((i & 1) << 1) + j], hi_mask, sign);
                }
            }
            for i in 0..8 {
                for j in 0..2 {
                    three[(i << 1) + j] =
                        prod::<2, false>(two[i], one[((i & 1) << 1) + j], hi_mask, sign);
                }
            }
            for i in 0..8 {
                for j in 0..4 {
                    four[(i << 2) + j] =
                        prod::<2, false>(two[i], two[((i & 1) << 2) + j], hi_mask, sign);
                }
            }
            let dst_f = self.fused.as_mut_ptr() as *mut __m128i;
            let dst_m = self.mask.as_mut_ptr() as *mut __m128i;
            for i in 0..16 {
                for j in 0..16 {
                    let v = prod::<3, true>(three[i], four[((i & 1) << 4) + j], hi_mask, sign);
                    let k = (i << 4) + j;
                    _mm_store_si128(dst_f.add(k), v.f);
                    _mm_store_si128(dst_m.add(k), v.m);
                }
            }
        }
    }

    #[inline(always)]
    fn escape(&self, data: &[u8], i: u64) -> Result<i32, ErrorKind> {
        let p = (i >> 3) as usize;
        let mut buf = [0u8; 8];
        let avail = data.len().saturating_sub(p).min(8);
        buf[..avail].copy_from_slice(&data[p..p + avail]);
        let u = u64::from_be_bytes(buf) << (i & 7);
        for d in 1..=self.width {
            let j = ((!u) >> (64 - d)) as i32;
            if j >= self.split[d] {
                return Ok(if d == self.eob_len && j == self.split[d] {
                    -(d as i32)
                } else {
                    d as i32
                });
            }
        }
        Err(ErrorKind::BadHuffmanCode)
    }
}

/// Evaluate exact 56-bit boundary mask + next state for one 56-bit group (cold cut/escape path).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3")]
#[inline]
unsafe fn step8_lazy_mask_ssse3(
    fused_ptr: *const __m128i,
    mask_ptr: *const __m128i,
    u: u64,
    state: &mut __m128i,
) -> u64 {
    // SAFETY: `fused_ptr` and `mask_ptr` each point to 256 aligned 16-byte rows.
    unsafe {
        let mut s = *state;
        macro_rules! turn {
            ($sh:expr) => {{
                let idx = ((u >> $sh) & 0xff) as usize;
                let rm = _mm_load_si128(mask_ptr.add(idx));
                let rf = _mm_load_si128(fused_ptr.add(idx));
                let v = _mm_shuffle_epi8(rm, s);
                s = _mm_shuffle_epi8(rf, s);
                v
            }};
        }
        let a = turn!(56);
        let b = turn!(49);
        let c = turn!(42);
        let d = turn!(35);
        let e = turn!(28);
        let f = turn!(21);
        let g = turn!(14);
        let h = turn!(7);
        *state = s;
        let ab = _mm_unpacklo_epi8(a, b);
        let cd = _mm_unpacklo_epi8(c, d);
        let ef = _mm_unpacklo_epi8(e, f);
        let gh = _mm_unpacklo_epi8(g, h);
        let abcd = _mm_unpacklo_epi16(ab, cd);
        let efgh = _mm_unpacklo_epi16(ef, gh);
        _mm_cvtsi128_si64(_mm_unpacklo_epi32(abcd, efgh)) as u64
    }
}

enum LazyBreak {
    /// Exact cut at `budget` symbols reached at `bit_pos`.
    Cut { bit_pos: u64 },
    /// Ordinary escape completed at `bit_pos` after `syms_before_esc + 1` symbols.
    Escaped { bit_pos: u64, syms_done: usize },
    /// EOB reached at `eob_bit` after `syms_before_eob` ordinary symbols.
    Eob { eob_bit: u64, syms_before_eob: usize },
}

/// Out-of-line resolver for the SINGLE 56-bit group where either `cnt >= budget` (selector cut
/// or checkpoint) or `(packed & FAIL) != 0` (escape / EOB). Keeping this `#[inline(never)]`
/// eliminates all `mask` / `escape` register pressure and stack spills from the 1-`pshufb` hot loop.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3,bmi2,popcnt")]
#[inline(never)]
unsafe fn resolve_lazy_group_ssse3(
    t: &BookLazyMask,
    data: &[u8],
    i: u64,
    u: u64,
    st_in: __m128i,
    prev_u: u64,
    prev_state: __m128i,
    has_prev: bool,
    budget: usize,
) -> Result<LazyBreak, ErrorKind> {
    const FAIL: u64 = 0x8080_8080_8080_8080;
    let fused_ptr = t.fused.as_ptr() as *const __m128i;
    let mask_ptr = t.mask.as_ptr() as *const __m128i;
    let mut st = st_in;
    // SAFETY: `fused_ptr` and `mask_ptr` each point to 256 aligned 16-byte rows.
    let result = unsafe { step8_lazy_mask_ssse3(fused_ptr, mask_ptr, u, &mut st) };
    let excess = result & FAIL;
    let m = if excess != 0 {
        _pext_u64(result & (excess - 1), !FAIL)
    } else {
        _pext_u64(result, !FAIL)
    };
    let cnt = m.count_ones() as usize;
    if cnt >= budget {
        let p = _pdep_u64(1u64 << (budget - 1), m).trailing_zeros() as u64 + 1;
        return Ok(LazyBreak::Cut { bit_pos: i + p });
    }
    // Escape / EOB strictly before `budget`.
    let mut esc_bit = i;
    if m != 0 {
        esc_bit += (64 - m.leading_zeros()) as u64;
    } else if has_prev {
        let mut pst = prev_state;
        // SAFETY: aligned 256-row tables.
        let prev_res = unsafe { step8_lazy_mask_ssse3(fused_ptr, mask_ptr, prev_u, &mut pst) };
        let back = _pext_u64(prev_res, !FAIL);
        if back != 0 {
            let delta = 8i64 - (back.leading_zeros() as i64);
            esc_bit = (esc_bit as i64 + delta) as u64;
        }
    }
    let d = t.escape(data, esc_bit)?;
    let next_bit = esc_bit + d.unsigned_abs() as u64;
    if d < 0 {
        Ok(LazyBreak::Eob {
            eob_bit: next_bit,
            syms_before_eob: cnt,
        })
    } else {
        Ok(LazyBreak::Escaped {
            bit_pos: next_bit,
            syms_done: cnt + 1,
        })
    }
}

/// Scout a block using `BookLazyMask`: 1-`pshufb` `4 KiB` hot loop on 100% of non-breaking
/// 56-bit groups + out-of-line lazy `mask` 1-instruction `_pdep_u64` cut / escape on the single
/// breaking group. Zero `Huff` tables needed!
pub fn scout_lazy_mask(
    data: &[u8],
    start_bit: u64,
    books: &[BookLazyMask; MAX_GROUPS],
    runs: &[(u8, u16)],
    targets: &[usize],
) -> Result<ScoutOutcome, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("ssse3")
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("popcnt")
    {
        // SAFETY: SSSE3 + BMI2 + POPCNT runtime-checked.
        return unsafe { scout_lazy_mask_ssse3(data, start_bit, books, runs, targets) };
    }
    Err(ErrorKind::BadHuffmanCode)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3,bmi2,popcnt")]
unsafe fn scout_lazy_mask_ssse3(
    data: &[u8],
    start_bit: u64,
    books: &[BookLazyMask; MAX_GROUPS],
    runs: &[(u8, u16)],
    targets: &[usize],
) -> Result<ScoutOutcome, ErrorKind> {
    const FAIL: u64 = 0x8080_8080_8080_8080;
    let data_len = data.len();
    let mut checkpoints = Vec::with_capacity(targets.len());
    let mut next_target_idx = 0usize;
    let mut cur_bit = start_bit;
    let mut total_syms = 0usize;
    let mut escapes = 0usize;

    for (run_idx, &(g_u8, n_u16)) in runs.iter().enumerate() {
        let t = &books[g_u8 as usize];
        if !t.valid {
            return Err(ErrorKind::BadHuffmanCode);
        }
        let fused_ptr = t.fused.as_ptr() as *const __m128i;
        let mut run_rem = (n_u16 as usize) * GROUP;

        while run_rem > 0 {
            let stop_at_target = match targets.get(next_target_idx).copied() {
                Some(tgt) => {
                    if total_syms >= tgt {
                        checkpoints.push(Checkpoint {
                            bit_pos: cur_bit,
                            run_idx,
                            rem_syms: run_rem,
                            sym_offset: total_syms,
                        });
                        next_target_idx += 1;
                        if next_target_idx >= targets.len() {
                            return Ok(ScoutOutcome {
                                checkpoints,
                                eob_bit: None,
                                total_syms,
                                escapes,
                            });
                        }
                        continue;
                    }
                    tgt - total_syms
                }
                None => usize::MAX,
            };

            let step_cap = run_rem.min(stop_at_target);
            let mut budget = step_cap;
            let mut i = cur_bit;

            let mut state = _mm_setzero_si128();
            let mut prev_state = state;
            let mut prev_u = 0u64;
            let mut has_prev = false;
            let off = ((i - 1) & 7) as u32;
            let mut ptr = ((i - 1) >> 3) as usize;

            // HOT LOOP: 100% of non-breaking 56-bit groups execute 1 `pshufb`/7b over `4 KiB` `fused`.
            let (cur_u, state_before_cur) = loop {
                if ptr + 8 > data_len {
                    return Err(ErrorKind::Truncated);
                }
                // SAFETY: `ptr + 8 <= data_len` checked above.
                let raw = unsafe {
                    u64::from_be_bytes(*(data.as_ptr().add(ptr) as *const [u8; 8]))
                };
                let u = raw << off;
                let st_in = state;
                // SAFETY: `fused_ptr` has 256 aligned 16-byte rows.
                let packed = unsafe { step8_fused_ssse3(fused_ptr, u, &mut state) };
                if (packed & FAIL) != 0 {
                    break (u, st_in);
                }
                let cnt = (((packed >> 4) & 0x0707_0707_0707_0707)
                    .wrapping_mul(0x0101_0101_0101_0101)
                    >> 56) as usize;
                if cnt >= budget {
                    break (u, st_in);
                }
                prev_state = st_in;
                prev_u = u;
                has_prev = true;
                budget -= cnt;
                i += 56;
                ptr += 7;
            };

            // Resolve the SINGLE breaking 56-bit group out of line (zero spills in hot loop!).
            // SAFETY: SSSE3 + BMI2 + POPCNT active.
            match unsafe {
                resolve_lazy_group_ssse3(
                    t,
                    data,
                    i,
                    cur_u,
                    state_before_cur,
                    prev_u,
                    prev_state,
                    has_prev,
                    budget,
                )?
            } {
                LazyBreak::Cut { bit_pos } => {
                    run_rem -= step_cap;
                    total_syms += step_cap;
                    cur_bit = bit_pos;
                }
                LazyBreak::Escaped { bit_pos, syms_done } => {
                    escapes += 1;
                    let done = step_cap - budget + syms_done;
                    run_rem -= done;
                    total_syms += done;
                    cur_bit = bit_pos;
                }
                LazyBreak::Eob {
                    eob_bit,
                    syms_before_eob,
                } => {
                    escapes += 1;
                    let done = step_cap - budget + syms_before_eob;
                    total_syms += done;
                    return Ok(ScoutOutcome {
                        checkpoints,
                        eob_bit: Some(eob_bit),
                        total_syms,
                        escapes,
                    });
                }
            }
        }
    }
    Err(ErrorKind::SelectorOverrun)
}

