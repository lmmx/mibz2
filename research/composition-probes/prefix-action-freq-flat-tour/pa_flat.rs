//! Inline-3 register-concatenation Flat elimination, selective LONG compaction,
//! 256-bucket u128 Prefix-Subsumption 16-byte Action Sharing, and exact permutation-cycle
//! frequency-ranked Top-240 hot-prefix remapping.
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::super::{Band, INLINE};

/// Maximum work-tape capacity (512 KiB), grown lazily in 64 KiB steps so typical blocks stay <= 320 KiB.
pub(super) const FLAT_SPACE: usize = 1 << 19;
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 2047; // 11-bit length field (bits 19..30); bits 30..32 are inline tag
const TAPE_STEP: usize = 64 * 1024;
const TAPE_SLACK: usize = 32;

/// Top 2 bits of a node handle `word: u32`:
/// - `00`: empty (`word == 0`) or tape handle `(len_clamped << 19) | offset` (`len >= 4`, `offset >= 4`)
/// - `01`: 1-byte inline `b0` in bits `0..8`
/// - `10`: 2-byte inline `[b0, b1]` in bits `0..16`
/// - `11`: 3-byte inline `[b0, b1, b2]` in bits `0..24`
#[inline(always)]
pub(super) fn inline3_atom(c: u8) -> u32 {
    (1u32 << 30) | u32::from(c)
}

/// Sentinel marker bit in temporary band codes distinguishing LONG/16B codes from raw short codes.
pub(super) const TEMP_LONG_BIT: u32 = 1 << 23;

/// Number of hot 1-byte short codes promoted in `PA_FB` (`0..HOT_CODES`).
/// Remaining codes use 2 bytes: `240 + (cold >> 8)`, `cold & 0xFF` (supporting up to 4,096 cold codes).
pub(super) const HOT_CODES: usize = 240;
pub(super) const MAX_COLD_CODES: usize = (256 - HOT_CODES) * 256; // 4096

/// Persistent per-worker dictionary buffers for `PA_MS`, `PA_PT`, and `PA_FB`.
#[derive(Default)]
pub(crate) struct PaDict {
    /// Lazy work tape used ONLY during `Inline3Flat` elimination and `seal` (dead during walk).
    pub(crate) work_tape: Vec<u8>,
    /// Compact deduplicated `LONG` (and 16-byte) spelling buffer (`~28.7 KiB` avg, `58.2 KiB` max).
    pub(crate) long_spelling: Vec<u8>,
    /// Spans `(start, end)` in `long_spelling` for each `LONG`/16B code.
    pub(crate) long_spans: Vec<(u32, u32)>,
    /// Prefix-subsumed maximal 16-byte short-word slots (`~6.3 KiB` avg, `10.1 KiB` max).
    pub(crate) prefix_slots: Vec<[u8; INLINE]>,
    /// Top-240 hot short words (`len <= 15`) with `len` embedded in byte 15 (`3.75 KiB` L1d!).
    pub(crate) hot_slots: Vec<[u8; INLINE]>,
    /// Action table for cold codes (`code >= 240`) in `PA_FB`: `(slot << 4) | len` (`len == 0` => `long_spans[slot]`).
    pub(crate) cold_actions: Vec<u16>,
    /// Scratch buffers reused across blocks (zero per-block allocation).
    raw_short: Vec<([u8; INLINE], u8)>,
    raw_short_freq: Vec<u32>,
    long_freq: Vec<u32>,
    short_items: Vec<ShortItem>,
    short_remap: Vec<u32>,
    long_remap: Vec<u32>,
    unique_short: Vec<UniqueShort>,
    order_buf: Vec<u32>,
    uniq_to_code: Vec<u32>,
    /// True if `PA_FB` frequency-ranked encoding is active for this block.
    pub(crate) is_freq_ranked: bool,
    /// Number of valid hot codes (`<= HOT_CODES`).
    pub(crate) hot_count: usize,
    /// Last block's `work_tape` high-water `stop` (for diagnostics).
    pub(crate) last_tape_stop: usize,
}

#[derive(Clone, Copy, Default)]
struct ShortItem {
    be: u128,
    orig: u16,
    len: u8,
}

#[derive(Clone, Copy, Default)]
struct UniqueShort {
    slot: u16,
    len: u8,
    freq: u32,
}

impl PaDict {
    pub(crate) fn retained_bytes(&self) -> (usize, usize, usize) {
        let tape = self.work_tape.capacity();
        let long = self.long_spelling.capacity() + self.long_spans.capacity() * 8;
        let slots = self.prefix_slots.capacity() * INLINE
            + self.hot_slots.capacity() * INLINE
            + self.cold_actions.capacity() * 2;
        (tape, long, slots)
    }
}

pub(super) struct Inline3Tape<'a> {
    v: &'a mut Vec<u8>,
    pub(super) stop: usize,
    pub(super) failed: bool,
}

impl<'a> Inline3Tape<'a> {
    pub(super) fn create(v: &'a mut Vec<u8>) -> Self {
        if v.len() < TAPE_STEP + TAPE_SLACK {
            v.resize(TAPE_STEP + TAPE_SLACK, 0);
        }
        Self {
            v,
            stop: 4, // offset >= 4 so p - 4 is always valid for escaped lengths
            failed: false,
        }
    }

    #[cold]
    #[inline(never)]
    fn grow_to(&mut self, need: usize) -> bool {
        if need > FLAT_SPACE {
            self.failed = true;
            return false;
        }
        let target = ((need + TAPE_STEP - 1) & !(TAPE_STEP - 1)).min(FLAT_SPACE);
        if self.v.len() < target + TAPE_SLACK {
            self.v.resize(target + TAPE_SLACK, 0);
        }
        true
    }

    #[inline(always)]
    fn tape_get(&self, x: u32) -> (usize, usize) {
        let p = (x & FLAT_MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= FLAT_ESC {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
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
        let tx = x >> 30;
        let ty = y >> 30;
        // Fast register-only concatenation: 35.8% of all Wikidata Flat::put calls!
        if tx != 0 && ty != 0 {
            let sum = tx + ty;
            if sum <= 3 {
                return (sum << 30) | (x & 0x00FF_FFFF) | ((y & 0x00FF_FFFF) << (8 * tx));
            }
            // Both inline, combined length 4..=6 bytes: write straight to tape from registers.
            let len = sum as usize;
            let p = self.stop;
            let end = p + len;
            if end + TAPE_SLACK > self.v.len() && !self.grow_to(end) {
                return 0;
            }
            self.stop = end;
            let bx = x.to_le_bytes();
            let by = y.to_le_bytes();
            let lx = tx as usize;
            self.v[p..p + 4].copy_from_slice(&bx);
            self.v[p + lx..p + lx + 4].copy_from_slice(&by);
            return ((len as u32) << 19) | (p as u32);
        }
        self.put_slow(x, y, tx, ty)
    }

    #[inline(never)]
    fn put_slow(&mut self, x: u32, y: u32, tx: u32, ty: u32) -> u32 {
        let (ax, m) = if tx != 0 {
            (0usize, tx as usize)
        } else {
            self.tape_get(x)
        };
        let (by_off, n) = if ty != 0 {
            (0usize, ty as usize)
        } else {
            self.tape_get(y)
        };
        let len = m + n;
        let prefix = if len >= FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop + TAPE_SLACK > self.v.len() && !self.grow_to(stop) {
            return 0;
        }
        let p = self.stop + prefix;
        self.stop = stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        if tx != 0 {
            let bx = x.to_le_bytes();
            self.v[p..p + 4].copy_from_slice(&bx);
        } else if m <= INLINE {
            let u: [u8; INLINE] = self.v[ax..ax + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
        } else {
            self.v.copy_within(ax..ax + m, p);
        }
        if ty != 0 {
            let by = y.to_le_bytes();
            self.v[p + m..p + m + 4].copy_from_slice(&by);
        } else if n <= INLINE {
            let w: [u8; INLINE] = self.v[by_off..by_off + INLINE].try_into().unwrap();
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(by_off..by_off + n, p + m);
        }
        ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)
    }

    /// Seal one band `(node_word, byte c, width)` into `dict`, returning a temporary band code:
    /// - short (`1..=15` B): `idx` in `dict.raw_short`
    /// - `LONG` / 16B (`>= 16` B): `TEMP_LONG_BIT | idx` in `dict.long_spans`
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn seal_band(
        &self,
        nw: u32,
        c: u8,
        width: u32,
        u32_tab: &mut [u32],  // 2048 * 2 words (key, (len<<24)|code) or empty
        pair_tab: &mut [u32], // 1024 * 2 words (nw, (c<<24)|code) or empty
        long_tab: &mut [u32], // 1024 words (long_idx + 1) or empty
        dict: &mut PaDict,
    ) -> u32 {
        if nw == 0 {
            dict.raw_short_freq[usize::from(c)] += width;
            return u32::from(c);
        }
        let tag = nw >> 30;
        if tag != 0 {
            // 2..=4 byte final word right in a single u32 register!
            let final_len = tag + 1;
            let w32 = (nw & 0x00FF_FFFF) | (u32::from(c) << (8 * tag));
            if !u32_tab.is_empty() {
                let slot = ((((final_len) ^ w32.wrapping_mul(0x9E37_79B9)) >> 21) as usize & 2047) * 2;
                let meta = u32_tab[slot + 1];
                if meta != 0 && u32_tab[slot] == w32 && (meta >> 24) == final_len {
                    let old = meta & 0x00FF_FFFF;
                    dict.raw_short_freq[old as usize] += width;
                    return old;
                }
                let id = dict.raw_short.len() as u32;
                let mut arr = [0u8; INLINE];
                arr[..4].copy_from_slice(&w32.to_le_bytes());
                dict.raw_short.push((arr, final_len as u8));
                dict.raw_short_freq.push(width);
                u32_tab[slot] = w32;
                u32_tab[slot + 1] = (final_len << 24) | id;
                return id;
            }
            let id = dict.raw_short.len() as u32;
            let mut arr = [0u8; INLINE];
            arr[..4].copy_from_slice(&w32.to_le_bytes());
            dict.raw_short.push((arr, final_len as u8));
            dict.raw_short_freq.push(width);
            return id;
        }
        self.seal_tape_band(nw, c, width, pair_tab, long_tab, dict)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn seal_tape_band(
        &self,
        nw: u32,
        c: u8,
        width: u32,
        pair_tab: &mut [u32],
        long_tab: &mut [u32],
        dict: &mut PaDict,
    ) -> u32 {
        let (p, n) = self.tape_get(nw);
        let pslot = if !pair_tab.is_empty() {
            let h = (nw ^ (u32::from(c) << 17)).wrapping_mul(0x9E37_79B9);
            let s = ((h >> 22) as usize & 1023) * 2;
            let meta = pair_tab[s + 1];
            if meta != 0 && pair_tab[s] == nw && (meta >> 24) == u32::from(c) {
                let code = meta & 0x00FF_FFFF;
                if code & TEMP_LONG_BIT != 0 {
                    dict.long_freq[(code & !TEMP_LONG_BIT) as usize] += width;
                } else {
                    dict.raw_short_freq[code as usize] += width;
                }
                return code;
            }
            Some(s)
        } else {
            None
        };

        let code = if n < INLINE - 1 {
            // 5..=15 byte short word: zero-padded exact [u8; 16] via masked u128 load!
            let raw16: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            let mask = (1u128 << (8 * n)) - 1;
            let val = (u128::from_le_bytes(raw16) & mask) | (u128::from(c) << (8 * n));
            let id = dict.raw_short.len() as u32;
            dict.raw_short.push((val.to_le_bytes(), (n + 1) as u8));
            dict.raw_short_freq.push(width);
            id
        } else {
            // LONG or 16-byte word (>= 16 bytes): selective content dedup + compact into long_spelling!
            let total_len = n + 1;
            let body = &self.v[p..p + n];
            let lslot = if !long_tab.is_empty() {
                let h = long_hash(body, c, total_len);
                let s = (h as usize) & 1023;
                let old_plus1 = long_tab[s];
                if old_plus1 != 0 {
                    let old_idx = (old_plus1 - 1) as usize;
                    let (os, oe) = dict.long_spans[old_idx];
                    let existing = &dict.long_spelling[os as usize..oe as usize];
                    if existing.len() == total_len
                        && existing[total_len - 1] == c
                        && &existing[..n] == body
                    {
                        dict.long_freq[old_idx] += width;
                        let code = TEMP_LONG_BIT | (old_idx as u32);
                        if let Some(ps) = pslot {
                            pair_tab[ps] = nw;
                            pair_tab[ps + 1] = (u32::from(c) << 24) | code;
                        }
                        return code;
                    }
                }
                Some(s)
            } else {
                None
            };
            let idx = dict.long_spans.len();
            let start = dict.long_spelling.len() as u32;
            dict.long_spelling.extend_from_slice(body);
            dict.long_spelling.push(c);
            let end = dict.long_spelling.len() as u32;
            dict.long_spans.push((start, end));
            dict.long_freq.push(width);
            if let Some(ls) = lslot {
                long_tab[ls] = (idx as u32) + 1;
            }
            TEMP_LONG_BIT | (idx as u32)
        };

        if let Some(ps) = pslot {
            pair_tab[ps] = nw;
            pair_tab[ps + 1] = (u32::from(c) << 24) | code;
        }
        code
    }
}

#[inline(always)]
fn long_hash(body: &[u8], c: u8, total_len: usize) -> u64 {
    let n = body.len(); // >= 15
    let low = u64::from_le_bytes(body[0..8].try_into().unwrap());
    let mid_off = n / 2 - 4;
    let mid = u64::from_le_bytes(body[mid_off..mid_off + 8].try_into().unwrap());
    let high = u64::from_le_bytes(body[n - 8..n].try_into().unwrap());
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (u64::from(c) << 40 | total_len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

/// Reset `dict` for a new block before `seal_band`.
pub(super) fn begin_pa_dict(dict: &mut PaDict) {
    dict.long_spelling.clear();
    dict.long_spans.clear();
    dict.prefix_slots.clear();
    dict.hot_slots.clear();
    dict.cold_actions.clear();
    dict.raw_short.clear();
    dict.raw_short_freq.clear();
    dict.long_freq.clear();
    dict.is_freq_ranked = false;
    dict.hot_count = 0;

    if dict.raw_short.capacity() < 1536 {
        dict.raw_short.reserve(1536);
        dict.raw_short_freq.reserve(1536);
    }
    for b in 0..256usize {
        let mut arr = [0u8; INLINE];
        arr[0] = b as u8;
        dict.raw_short.push((arr, 1));
    }
    dict.raw_short_freq.resize(256, 0);
}

/// Finalize `PaDict` after `seal_band` and remap all `bands`:
/// 1. 256-bucket `u128` Prefix-Subsumption pass merges all short words (`1..=15` B) that are
///    prefixes (or exact duplicates!) of longer short words into maximal 16-byte `prefix_slots`.
/// 2. If `freq_ranked == false` (`PA_MS`, `PA_PT`):
///    Directly emits action code `(slot_id << 4) | len` (`len == 1..=15`) for short words and
///    `(long_idx << 4) | 0` for `LONG`/16B words. Returns `max_code + 1` (needed for `bits`/stop check).
/// 3. If `freq_ranked == true` (`PA_FB`):
///    Promotes up to `HOT_CODES` (`240`) most frequent unique short words into `hot_slots` (`3.75 KiB`,
///    with `len` embedded in byte 15!), packs remaining cold short + `LONG` words into `cold_actions`,
///    and remaps `bands` to `0..total_codes`.
pub(super) fn finalize_pa_dict(
    dict: &mut PaDict,
    bands: &mut [Band],
    freq_ranked: bool,
) -> Option<usize> {
    let n_raw = dict.raw_short.len();
    if n_raw > u16::MAX as usize {
        return None;
    }

    // Step 1: 256-bucket counting pass on first byte `arr[0]` over active short words.
    let mut counts = [0u32; 256];
    let mut active = 0usize;
    for i in 0..n_raw {
        if dict.raw_short_freq[i] != 0 {
            let b0 = dict.raw_short[i].0[0] as usize;
            counts[b0] += 1;
            active += 1;
        }
    }
    let mut starts = [0usize; 256];
    let mut off = 0usize;
    for b in 0..256 {
        starts[b] = off;
        off += counts[b] as usize;
    }
    let mut write_pos = starts;
    dict.short_items.resize(active, ShortItem::default());
    for i in 0..n_raw {
        if dict.raw_short_freq[i] != 0 {
            let (arr, len) = dict.raw_short[i];
            let b0 = arr[0] as usize;
            let dst = write_pos[b0];
            write_pos[b0] = dst + 1;
            dict.short_items[dst] = ShortItem {
                be: u128::from_be_bytes(arr),
                orig: i as u16,
                len,
            };
        }
    }

    dict.short_remap.clear();
    dict.short_remap.resize(n_raw, 0);
    dict.unique_short.clear();

    // Step 2: Per-bucket insertion sort by (be, len) + backward prefix-subsumption merge!
    for b in 0..256 {
        let lo = starts[b];
        let hi = write_pos[b];
        let bucket = &mut dict.short_items[lo..hi];
        // Insertion sort (avg 3.3 elements!)
        for i in 1..bucket.len() {
            let key = bucket[i];
            let mut j = i;
            while j > 0 {
                let prev = bucket[j - 1];
                if prev.be > key.be || (prev.be == key.be && prev.len > key.len) {
                    bucket[j] = prev;
                    j -= 1;
                } else {
                    break;
                }
            }
            bucket[j] = key;
        }
        if bucket.is_empty() {
            continue;
        }
        // Backward pass: assign maximal slot_id and deduplicate exact matches!
        let mut cur_slot = 0u32;
        let mut prev_be = 0u128;
        let mut prev_len = 0u8;
        let mut prev_unique_idx = 0usize;
        for idx in (0..bucket.len()).rev() {
            let it = bucket[idx];
            let shift = 128 - 8 * u32::from(it.len);
            let is_exact_dup = idx + 1 < bucket.len() && it.be == prev_be && it.len == prev_len;
            let is_prefix = idx + 1 < bucket.len()
                && it.len <= prev_len
                && ((it.be ^ prev_be) >> shift) == 0;
            if !is_prefix {
                cur_slot = dict.prefix_slots.len() as u32;
                dict.prefix_slots.push(it.be.to_be_bytes());
            }
            if freq_ranked {
                let f = dict.raw_short_freq[usize::from(it.orig)];
                if is_exact_dup {
                    dict.unique_short[prev_unique_idx].freq += f;
                    dict.short_remap[usize::from(it.orig)] = prev_unique_idx as u32;
                } else {
                    let uidx = dict.unique_short.len();
                    dict.unique_short.push(UniqueShort {
                        slot: cur_slot as u16,
                        len: it.len,
                        freq: f,
                    });
                    dict.short_remap[usize::from(it.orig)] = uidx as u32;
                    prev_unique_idx = uidx;
                }
            } else {
                // Direct action code: (slot_id << 4) | len
                let action = (cur_slot << 4) | u32::from(it.len);
                dict.short_remap[usize::from(it.orig)] = action;
            }
            prev_be = it.be;
            prev_len = it.len;
        }
    }

    if dict.prefix_slots.len() >= 4096 || dict.long_spans.len() >= 4096 {
        return None;
    }

    if !freq_ranked {
        // Action-encoded mode (`PA_MS`, `PA_PT`): remap every band to `(slot << 4) | len` or `(long_idx << 4) | 0`.
        let mut max_action = 0u32;
        for b in bands.iter_mut() {
            let raw = b.code();
            let act = if raw & TEMP_LONG_BIT != 0 {
                (raw & !TEMP_LONG_BIT) << 4
            } else {
                dict.short_remap[raw as usize]
            };
            if act > max_action {
                max_action = act;
            }
            *b = Band::new(b.end(), b.dst(), act);
        }
        dict.is_freq_ranked = false;
        return Some(max_action as usize + 1);
    }

    // Frequency-ranked mode (`PA_FB`): promote top-HOT_CODES unique short words to 0..hot_count!
    let n_uniq = dict.unique_short.len();
    dict.order_buf.clear();
    dict.order_buf.extend(0..n_uniq as u32);
    let hot_n = n_uniq.min(HOT_CODES);
    if n_uniq > HOT_CODES {
        let us = &dict.unique_short;
        dict.order_buf
            .select_nth_unstable_by(HOT_CODES, |&a, &b| us[b as usize].freq.cmp(&us[a as usize].freq));
    }
    dict.uniq_to_code.clear();
    dict.uniq_to_code.resize(n_uniq, 0);
    dict.hot_slots.reserve(hot_n);
    for (rank, &uidx) in dict.order_buf[..hot_n].iter().enumerate() {
        let u = dict.unique_short[uidx as usize];
        let mut arr = dict.prefix_slots[usize::from(u.slot)];
        debug_assert!(u.len >= 1 && u.len <= 15);
        arr[15] = u.len;
        dict.hot_slots.push(arr);
        dict.uniq_to_code[uidx as usize] = rank as u32;
    }
    dict.hot_count = hot_n;

    // Cold short words -> code = HOT_CODES + cold_actions.len()
    for &uidx in &dict.order_buf[hot_n..] {
        let u = dict.unique_short[uidx as usize];
        let cidx = dict.cold_actions.len();
        if cidx >= MAX_COLD_CODES {
            return None;
        }
        dict.cold_actions.push((u.slot << 4) | u16::from(u.len));
        dict.uniq_to_code[uidx as usize] = (HOT_CODES + cidx) as u32;
    }

    // LONG / 16B words -> code = HOT_CODES + cold_actions.len() (action = (long_idx << 4) | 0)
    dict.long_remap.clear();
    dict.long_remap.resize(dict.long_spans.len(), 0);
    for j in 0..dict.long_spans.len() {
        if dict.long_freq[j] == 0 {
            continue;
        }
        let cidx = dict.cold_actions.len();
        if cidx >= MAX_COLD_CODES {
            return None;
        }
        dict.cold_actions.push((j as u16) << 4);
        dict.long_remap[j] = (HOT_CODES + cidx) as u32;
    }

    let total_codes = if dict.cold_actions.is_empty() {
        hot_n.max(1)
    } else {
        HOT_CODES + dict.cold_actions.len()
    };

    for b in bands.iter_mut() {
        let raw = b.code();
        let code = if raw & TEMP_LONG_BIT != 0 {
            dict.long_remap[(raw & !TEMP_LONG_BIT) as usize]
        } else {
            let uidx = dict.short_remap[raw as usize] as usize;
            dict.uniq_to_code[uidx]
        };
        *b = Band::new(b.end(), b.dst(), code);
    }
    dict.is_freq_ranked = true;
    Some(total_codes)
}
