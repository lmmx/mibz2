//! Width-bucketed shared-base split-flat elimination and action table (`WB_Flat`).
//!
//! 1. During elimination, words of length `1..=3` live directly inside their `u32` handle
//!    (zero memory reads/writes), words of length `4..=15` live in a reusable `Vec<u128>`
//!    short arena joined by register shift+OR (never touching `spelling`), and only `>= 16 B`
//!    words touch `long_scratch` (capped at 512 KiB).
//! 2. At `seal` time, short words (`<= 15 B` total) skip hashing/deduplication completely and
//!    enter compact width-bucketed action classes (`0..256` literal = 0 B, `act2` = 2 B,
//!    `act4` = 4 B split into constant-advance 3 B and 4 B ranges, `act8` = 8 B for 5..=7 B
//!    with length in top byte, `act16` = 16 B for 8..=15 B with length in byte 15).
//! 3. Only `LONG` words (`>= 16 B` total) deduplicate their **shared base** `W` (before the
//!    trailing byte `c`) via a register last-node cache + stack-resident `[u32; 512]` direct-
//!    mapped hash table into compact L2-resident `spelling` (`~40 KiB/block`), storing an
//!    8-byte `LongAct { off, len_and_byte }` so `W || a`, `W || b`, `W || c` share one copy
//!    of `W` despite having distinct full spellings.

#![forbid(unsafe_code)]

use super::Band;

/// Hard cap on `long_scratch` during elimination (512 KiB; short words never enter).
pub(super) const LONG_SCRATCH_CAP: usize = 1 << 19;
const LONG_OFF_MASK: u32 = (LONG_SCRATCH_CAP as u32) - 1;
const LONG_LEN_ESC: usize = 1023;

/// Handle tag bits (`bits 30..31`):
/// - `00`: empty (`0`) or immediate `1..=3` bytes: `(len << 24) | b0 | (b1 << 8) | (b2 << 16)`
/// - `01`: `short16` index (`4..=15` bytes): `(1 << 30) | (len << 26) | idx`
/// - `10`: `long_scratch` span (`>= 16` bytes): `(2 << 30) | (len_clamped << 19) | off`
const TAG_SHORT16: u32 = 1 << 30;
const TAG_LONG: u32 = 2 << 30;
const TAG_MASK: u32 = 3 << 30;
const SHORT_IDX_MASK: u32 = (1 << 26) - 1;

/// Band temporary tag bits for single-pass contiguous class remapping (fits in Band's 24-bit code).
const CLS_SHIFT: u32 = 20;
const CLS_IDX_MASK: u32 = (1 << CLS_SHIFT) - 1;
const CLS_2: u32 = 1 << CLS_SHIFT;
const CLS_3: u32 = 2 << CLS_SHIFT;
const CLS_4: u32 = 3 << CLS_SHIFT;
const CLS_8: u32 = 4 << CLS_SHIFT;
const CLS_16: u32 = 5 << CLS_SHIFT;
const CLS_LONG: u32 = 6 << CLS_SHIFT;

#[inline(always)]
pub(super) fn wb_atom(c: u8) -> u32 {
    (1u32 << 24) | u32::from(c)
}

/// 8-byte shared-base LONG emission action: emit `&spelling[off..off + base_len]`, then `byte`.
#[derive(Clone, Copy, Default)]
pub(super) struct LongAct {
    pub(super) off: u32,
    pub(super) len_and_byte: u32,
}

impl LongAct {
    #[inline(always)]
    pub(super) fn new(off: u32, base_len: u32, byte: u8) -> Self {
        debug_assert!(base_len < (1 << 24));
        Self {
            off,
            len_and_byte: (base_len << 8) | u32::from(byte),
        }
    }

    #[inline(always)]
    pub(super) fn base_len(self) -> usize {
        (self.len_and_byte >> 8) as usize
    }

    #[inline(always)]
    pub(super) fn byte(self) -> u8 {
        (self.len_and_byte & 0xFF) as u8
    }

    #[inline(always)]
    pub(super) fn total_len(self) -> usize {
        self.base_len() + 1
    }
}

/// Reusable scratch and width-bucketed action tables owned by `Kernel`.
#[derive(Default)]
pub(super) struct ActionTable {
    // Ephemeral elimination scratch (dead after seal)
    pub(super) short16: Vec<u128>,
    pub(super) long_scratch: Vec<u8>,
    // Staging for length-3 vs length-4 before contiguous merge into `act4`
    act3_tmp: Vec<u32>,
    act4_tmp: Vec<u32>,
    // Compact base-word table for stack-hash LONG dedup during seal
    long_bases: Vec<(u32, u32)>,

    // Live emission tables (contiguous action classes, zero `lens[]` array!)
    /// `256 .. s2`: exact 2-byte words (2 B/code)
    pub(super) act2: Vec<u16>,
    /// `s2 .. s4`: `s2..s3` exact 3-byte, `s3..s4` exact 4-byte (4 B/code, branchless `3 + (w >= s3)`)
    pub(super) act4: Vec<u32>,
    /// `s4 .. s8`: 5..=7 byte words (8 B/code, length in top byte `>> 56`)
    pub(super) act8: Vec<u64>,
    /// `s8 .. s16`: 8..=15 byte words (16 B/code, length in byte 15)
    pub(super) act16: Vec<[u8; 16]>,
    /// `s16 .. total`: LONG (`>= 16 B`) shared-base actions (8 B/code)
    pub(super) act_long: Vec<LongAct>,

    pub(super) s2: usize,
    pub(super) s3: usize,
    pub(super) s4: usize,
    pub(super) s8: usize,
    pub(super) s16: usize,
    pub(super) total: usize,
}

impl ActionTable {
    pub(super) fn begin_elim(&mut self) {
        self.short16.clear();
        self.long_scratch.clear();
        self.act2.clear();
        self.act3_tmp.clear();
        self.act4_tmp.clear();
        self.act4.clear();
        self.act8.clear();
        self.act16.clear();
        self.act_long.clear();
        self.long_bases.clear();
    }

    pub(super) fn live_table_bytes(&self) -> usize {
        self.act2.len() * 2
            + self.act4.len() * 4
            + self.act8.len() * 8
            + self.act16.len() * 16
            + self.act_long.len() * 8
    }

    pub(super) fn scratch_caps(&self) -> (usize, usize) {
        (
            self.long_scratch.capacity(),
            self.short16.capacity() * std::mem::size_of::<u128>(),
        )
    }

    #[inline(always)]
    pub(super) fn word_len(&self, code: usize) -> usize {
        if code < 256 {
            1
        } else if code < self.s2 {
            2
        } else if code < self.s4 {
            3 + usize::from(code >= self.s3)
        } else if code < self.s8 {
            (self.act8[code - self.s4] >> 56) as usize
        } else if code < self.s16 {
            usize::from(self.act16[code - self.s8][15])
        } else {
            self.act_long[code - self.s16].total_len()
        }
    }
}

/// Active handle-joining tape during `WbElim::eliminate`.
pub(super) struct WbTape<'a> {
    short16: &'a mut Vec<u128>,
    long_scratch: &'a mut Vec<u8>,
    pub(super) failed: bool,
}

impl<'a> WbTape<'a> {
    pub(super) fn new(tbl: &'a mut ActionTable) -> Self {
        Self {
            short16: &mut tbl.short16,
            long_scratch: &mut tbl.long_scratch,
            failed: false,
        }
    }

    #[inline(always)]
    fn get_short_u128(&self, h: u32) -> (u128, usize) {
        if (h & TAG_MASK) == 0 {
            let len = ((h >> 24) & 3) as usize;
            (u128::from(h & 0x00FF_FFFF), len)
        } else {
            let len = ((h >> 26) & 0xF) as usize;
            let idx = (h & SHORT_IDX_MASK) as usize;
            (self.short16[idx], len)
        }
    }

    #[inline(always)]
    fn get_long_span(&self, h: u32) -> (usize, usize) {
        let off = (h & LONG_OFF_MASK) as usize;
        let enc = ((h >> 19) & 0x3FF) as usize;
        if enc >= LONG_LEN_ESC {
            let big = u32::from_le_bytes(self.long_scratch[off - 4..off].try_into().unwrap());
            (off, big as usize)
        } else {
            (off, enc)
        }
    }

    #[inline(always)]
    pub(super) fn put(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let tx = x & TAG_MASK;
        let ty = y & TAG_MASK;
        if tx != TAG_LONG && ty != TAG_LONG {
            let (vx, lx) = self.get_short_u128(x);
            let (vy, ly) = self.get_short_u128(y);
            let len = lx + ly;
            if len <= 3 {
                return ((len as u32) << 24) | (vx as u32) | ((vy as u32) << (8 * lx));
            }
            if len <= 15 {
                let idx = self.short16.len();
                if idx > SHORT_IDX_MASK as usize {
                    self.failed = true;
                    return 0;
                }
                let combined = vx | (vy << (8 * lx));
                self.short16.push(combined);
                return TAG_SHORT16 | ((len as u32) << 26) | (idx as u32);
            }
            // Promote two short words (`len in 16..=30`) into `long_scratch`
            let cur = self.long_scratch.len();
            if cur + len > LONG_SCRATCH_CAP {
                self.failed = true;
                return 0;
            }
            let bx = vx.to_le_bytes();
            let by = vy.to_le_bytes();
            self.long_scratch.extend_from_slice(&bx[..lx]);
            self.long_scratch.extend_from_slice(&by[..ly]);
            return TAG_LONG | ((len as u32) << 19) | (cur as u32);
        }
        self.put_long(x, y, tx, ty)
    }

    #[cold]
    #[inline(never)]
    fn put_long(&mut self, x: u32, y: u32, tx: u32, ty: u32) -> u32 {
        let (lx, ox, vx) = if tx == TAG_LONG {
            let (o, l) = self.get_long_span(x);
            (l, o, 0u128)
        } else {
            let (v, l) = self.get_short_u128(x);
            (l, 0, v)
        };
        let (ly, oy, vy) = if ty == TAG_LONG {
            let (o, l) = self.get_long_span(y);
            (l, o, 0u128)
        } else {
            let (v, l) = self.get_short_u128(y);
            (l, 0, v)
        };
        let len = lx + ly;
        let prefix = if len >= LONG_LEN_ESC { 4 } else { 0 };
        let cur = self.long_scratch.len();
        let end = cur + prefix + len;
        if end > LONG_SCRATCH_CAP {
            self.failed = true;
            return 0;
        }
        if prefix != 0 {
            self.long_scratch
                .extend_from_slice(&(len as u32).to_le_bytes());
        }
        let p = cur + prefix;
        if tx == TAG_LONG {
            self.long_scratch.extend_from_within(ox..ox + lx);
        } else {
            let b = vx.to_le_bytes();
            self.long_scratch.extend_from_slice(&b[..lx]);
        }
        if ty == TAG_LONG {
            self.long_scratch.extend_from_within(oy..oy + ly);
        } else {
            let b = vy.to_le_bytes();
            self.long_scratch.extend_from_slice(&b[..ly]);
        }
        TAG_LONG | ((len.min(LONG_LEN_ESC) as u32) << 19) | (p as u32)
    }
}

/// Fast 8-byte sampled hash for LONG base words (`bytes.len() >= 15`).
#[inline(always)]
fn hash_long_base(bytes: &[u8]) -> usize {
    let n = bytes.len();
    let p0 = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
    let p1 = u64::from_le_bytes(bytes[n - 8..n].try_into().unwrap());
    let mid = n / 2 - 4;
    let p2 = u64::from_le_bytes(bytes[mid..mid + 8].try_into().unwrap());
    let h = p0.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ p1.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ p2.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((h ^ (h >> 30)) as usize) & 511
}

/// Seals surviving bands into width-bucketed action classes with shared-base LONG deduplication.
pub(super) struct WbSealer<'a> {
    tbl: &'a mut ActionTable,
    spelling: &'a mut Vec<u8>,
    hash_slots: [u32; 512],
    last_handle: u32,
    last_base: (u32, u32),
    pub(super) dedup_hits: usize,
    pub(super) same_node_hits: usize,
    pub(super) overflowed: bool,
}

impl<'a> WbSealer<'a> {
    pub(super) fn new(tbl: &'a mut ActionTable, spelling: &'a mut Vec<u8>) -> Self {
        spelling.clear();
        Self {
            tbl,
            spelling,
            hash_slots: [0u32; 512],
            last_handle: u32::MAX,
            last_base: (0, 0),
            dedup_hits: 0,
            same_node_hits: 0,
            overflowed: false,
        }
    }

    #[inline(always)]
    fn intern_long_base(&mut self, handle: u32, bytes: &[u8]) -> (u32, u32) {
        if handle == self.last_handle {
            self.same_node_hits += 1;
            return self.last_base;
        }
        let slot = hash_long_base(bytes);
        let entry = self.hash_slots[slot];
        if entry != 0 {
            let (off, blen) = self.tbl.long_bases[(entry - 1) as usize];
            if blen as usize == bytes.len()
                && &self.spelling[off as usize..off as usize + blen as usize] == bytes
            {
                self.dedup_hits += 1;
                self.last_handle = handle;
                self.last_base = (off, blen);
                return (off, blen);
            }
        }
        let off = self.spelling.len() as u32;
        let blen = bytes.len() as u32;
        self.spelling.extend_from_slice(bytes);
        let base_idx = self.tbl.long_bases.len() as u32 + 1;
        self.tbl.long_bases.push((off, blen));
        self.hash_slots[slot] = base_idx;
        self.last_handle = handle;
        self.last_base = (off, blen);
        (off, blen)
    }

    /// Seal `(handle, trailing_byte)` into a temporary class-tagged code for `Band`.
    #[inline(always)]
    pub(super) fn seal(&mut self, handle: u32, c: u8) -> u32 {
        if handle == 0 {
            return u32::from(c);
        }
        let tag = handle & TAG_MASK;
        if tag == 0 {
            let len = ((handle >> 24) & 3) as usize;
            let raw = handle & 0x00FF_FFFF;
            let combined = raw | (u32::from(c) << (8 * len));
            match len {
                1 => {
                    let idx = self.tbl.act2.len() as u32;
                    if idx >= CLS_IDX_MASK {
                        self.overflowed = true;
                        return 0;
                    }
                    self.tbl.act2.push(combined as u16);
                    CLS_2 | idx
                }
                2 => {
                    let idx = self.tbl.act3_tmp.len() as u32;
                    if idx >= CLS_IDX_MASK {
                        self.overflowed = true;
                        return 0;
                    }
                    self.tbl.act3_tmp.push(combined);
                    CLS_3 | idx
                }
                _ => {
                    let idx = self.tbl.act4_tmp.len() as u32;
                    if idx >= CLS_IDX_MASK {
                        self.overflowed = true;
                        return 0;
                    }
                    self.tbl.act4_tmp.push(combined);
                    CLS_4 | idx
                }
            }
        } else if tag == TAG_SHORT16 {
            let len = ((handle >> 26) & 0xF) as usize;
            let v = self.tbl.short16[(handle & SHORT_IDX_MASK) as usize];
            let total = len + 1;
            if total <= 7 {
                let idx = self.tbl.act8.len() as u32;
                if idx >= CLS_IDX_MASK {
                    self.overflowed = true;
                    return 0;
                }
                let packed = (v as u64) | (u64::from(c) << (8 * len)) | ((total as u64) << 56);
                self.tbl.act8.push(packed);
                CLS_8 | idx
            } else if total <= 15 {
                let idx = self.tbl.act16.len() as u32;
                if idx >= CLS_IDX_MASK {
                    self.overflowed = true;
                    return 0;
                }
                let mut arr = v.to_le_bytes();
                arr[len] = c;
                arr[15] = total as u8;
                self.tbl.act16.push(arr);
                CLS_16 | idx
            } else {
                // `len == 15`, `total == 16` -> promote to shared-base LONG
                let arr = v.to_le_bytes();
                let (off, blen) = self.intern_long_base(handle, &arr[..15]);
                let idx = self.tbl.act_long.len() as u32;
                if idx >= CLS_IDX_MASK {
                    self.overflowed = true;
                    return 0;
                }
                self.tbl.act_long.push(LongAct::new(off, blen, c));
                CLS_LONG | idx
            }
        } else {
            // `TAG_LONG`
            let off_s = (handle & LONG_OFF_MASK) as usize;
            let enc = ((handle >> 19) & 0x3FF) as usize;
            let len_s = if enc >= LONG_LEN_ESC {
                u32::from_le_bytes(
                    self.tbl.long_scratch[off_s - 4..off_s]
                        .try_into()
                        .unwrap(),
                ) as usize
            } else {
                enc
            };
            // Copy slice out of `long_scratch` via index range without aliasing `&mut self.tbl`
            let (off, blen) = self.intern_long_from_scratch(handle, off_s, len_s);
            let idx = self.tbl.act_long.len() as u32;
            if idx >= CLS_IDX_MASK {
                self.overflowed = true;
                return 0;
            }
            self.tbl.act_long.push(LongAct::new(off, blen, c));
            CLS_LONG | idx
        }
    }

    #[inline(always)]
    fn intern_long_from_scratch(&mut self, handle: u32, off_s: usize, len_s: usize) -> (u32, u32) {
        if handle == self.last_handle {
            self.same_node_hits += 1;
            return self.last_base;
        }
        let bytes = &self.tbl.long_scratch[off_s..off_s + len_s];
        let slot = hash_long_base(bytes);
        let entry = self.hash_slots[slot];
        if entry != 0 {
            let (off, blen) = self.tbl.long_bases[(entry - 1) as usize];
            if blen as usize == len_s
                && &self.spelling[off as usize..off as usize + blen as usize] == bytes
            {
                self.dedup_hits += 1;
                self.last_handle = handle;
                self.last_base = (off, blen);
                return (off, blen);
            }
        }
        let off = self.spelling.len() as u32;
        let blen = len_s as u32;
        self.spelling.extend_from_slice(bytes);
        let base_idx = self.tbl.long_bases.len() as u32 + 1;
        self.tbl.long_bases.push((off, blen));
        self.hash_slots[slot] = base_idx;
        self.last_handle = handle;
        self.last_base = (off, blen);
        (off, blen)
    }

    /// Finalize contiguous class boundaries and remap every `Band`'s code in one linear pass.
    pub(super) fn finalize(self, bands: &mut [Band]) -> Option<(usize, usize, usize)> {
        if self.overflowed {
            return None;
        }
        let n2 = self.tbl.act2.len();
        let n3 = self.tbl.act3_tmp.len();
        let n4 = self.tbl.act4_tmp.len();
        let n8 = self.tbl.act8.len();
        let n16 = self.tbl.act16.len();
        let nlong = self.tbl.act_long.len();

        self.tbl.act4.reserve(n3 + n4);
        self.tbl.act4.extend_from_slice(&self.tbl.act3_tmp);
        self.tbl.act4.extend_from_slice(&self.tbl.act4_tmp);

        let s2 = 256 + n2;
        let s3 = s2 + n3;
        let s4 = s3 + n4;
        let s8 = s4 + n8;
        let s16 = s8 + n16;
        let total = s16 + nlong;

        self.tbl.s2 = s2;
        self.tbl.s3 = s3;
        self.tbl.s4 = s4;
        self.tbl.s8 = s8;
        self.tbl.s16 = s16;
        self.tbl.total = total;

        let bases: [usize; 7] = [0, 256, s2, s3, s4, s8, s16];
        for b in bands.iter_mut() {
            let raw = b.code();
            let cls = (raw >> CLS_SHIFT) as usize;
            if cls != 0 {
                let idx = (raw & CLS_IDX_MASK) as usize;
                let code = (bases[cls] + idx) as u32;
                *b = Band::new(b.end(), b.dst(), code);
            }
        }
        Some((total, self.dedup_hits, self.same_node_hits))
    }
}
