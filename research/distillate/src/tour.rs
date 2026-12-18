//! A recorded copy of Open's walk as production's workers run it: the out-tail paged tour with
//! fused 8 KiB RLE1 + CRC settlement (`Arena::try_walk_settle` in `src/open/out_tail_tour.rs`
//! at 9a5bb2f5, reached through `decode_owned` -> `invert_and_unrle_runs` ->
//! `Kernel::try_run_with_settle`).
//!
//! The control flow, every bound and every early return are transcribed from that file; only
//! the arithmetic of the vector kernels (AVX2 RLE1 filters, PCLMULQDQ CRC) is replaced by
//! scalar code with the same result. Every load and store the original makes to a memory
//! array is recorded, at the address it has in the original's own buffers (the dump records
//! their pointers), with the earlier load its address was computed from. The vector kernels'
//! accesses are recorded at their documented widths: 64-byte blocks for the fused filter and
//! the folding CRC, four overlapping 32-byte loads per 32 positions for the run finder, 32-byte
//! chunks for the moves, and memcpy's chunks for slice copies. Arrays the original keeps on the
//! stack (`batch`, `initial`, the segment lists, `follower`) are recorded in a synthetic stack
//! region; registers are not memory and are not recorded.
//!
//! Safe Rust throughout: a bounds error here is a transcription error, never undefined
//! behaviour.
use crate::log::{Log, NONE};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;
const SETTLE_TARGET: usize = 8192;
const INLINE: usize = 16;
const LONG: u8 = u8::MAX;

pub const STAGES: &[&str] = &[
    "anchor",  // 0: the 96 anchors: read and replace their links
    "chase",   // 1: the 8-lane dependent chase over links, codes into the stack batch
    "page",    // 2: a lane's quantum of codes to its page in out's tail, the page list
    "restore", // 3: the anchors' links put back
    "spell",   // 4: codes read from the pages, widths and inline slots, words to out's head
    "long",    // 5: words longer than 16 bytes, from the long-word spelling
    "evac",    // 6: unread pages moved into the dead links buffer when the head meets them
    "settle",  // 7: each 8 KiB of out: RLE1 quartet filter, run expansion in place, CRC-32
    "grow",    // 8: out zero-extended (Vec::resize)
];
const ANCHOR: u8 = 0;
const CHASE: u8 = 1;
const PAGE: u8 = 2;
const RESTORE: u8 = 3;
const SPELL: u8 = 4;
const LONGW: u8 = 5;
const EVAC: u8 = 6;
const SETTLE: u8 = 7;
const GROW: u8 = 8;

/// Synthetic stack layout (byte offsets in the stack region)
const S_BATCH: usize = 0; // [[u16; 32]; 8]
const S_INITIAL: usize = 512; // [u32; 96]
const S_SEG_HEAD: usize = S_INITIAL + 4 * N; // [u16; 96]
const S_SEG_TAIL: usize = S_SEG_HEAD + 2 * N;
const S_SEG_TAIL_LEN: usize = S_SEG_TAIL + 2 * N;
const S_FOLLOWER: usize = S_SEG_TAIL_LEN + 2 * N; // [usize; 96]
const S_PATH: usize = S_FOLLOWER + 8 * N; // [usize; 96]
const S_BYTES: usize = S_PATH + 8 * N;
/// A typical x86-64 Linux stack address, page aligned (the original's is not recorded)
pub const STACK_BASE: u64 = 0x7ffc_0000_0000;

/// Regions, in the order `walk_settle` declares them
#[derive(Clone, Copy)]
struct Rg {
    links: u8,
    slots: u8,
    widths: u8,
    long: u8,
    out: u8,
    next: u8,
    stack: u8,
}

pub struct Input<'a> {
    pub n: usize,
    pub root: u32,
    pub bits: u32,
    pub links: Vec<u32>,
    pub slots: &'a [[u8; INLINE]],
    pub widths: &'a [u8],
    pub long: &'a [u8],
    pub out: Vec<u8>,
    /// region bases: the original's buffers
    pub base_links: u64,
    pub base_slots: u64,
    pub base_widths: u64,
    pub base_long: u64,
    pub base_out: u64,
    pub out_bytes: u64,
    pub base_next: u64,
}

pub enum Outcome {
    NotApplied,
    Finished(u32),
    RetryFromRuns,
}

pub struct Result {
    pub outcome: Outcome,
    pub out: Vec<u8>,
    pub log: Log,
    pub num_pages: usize,
    pub evacuated_at: Option<usize>,
    pub settles: usize,
    pub run_settles: usize,
}

struct Walk<'a> {
    log: Log,
    rg: Rg,
    n: usize,
    links: Vec<u32>,
    slots: &'a [[u8; INLINE]],
    widths: &'a [u8],
    long: &'a [u8],
    out: Vec<u8>,
    next_page: Vec<u16>,
    evacuated_at: Option<usize>,
    settles: usize,
    run_settles: usize,
}

fn page_start(n: usize, page_id: u16) -> usize {
    n - (usize::from(page_id) + 1) * U16_PAGE_BYTES
}

/// CRC-32 as bzip2 takes it (MSB first, polynomial 0x04C11DB7), no initial or final xor
fn crc_update(mut s: u32, data: &[u8]) -> u32 {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = (i as u32) << 24;
            for _ in 0..8 {
                c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
            }
            *e = c;
        }
        t
    });
    for &b in data {
        s = (s << 8) ^ t[((s >> 24) as u8 ^ b) as usize];
    }
    s
}

fn quartet_at(data: &[u8]) -> Option<usize> {
    (0..data.len().saturating_sub(3)).find(|&i| {
        let b = data[i];
        data[i + 1] == b && data[i + 2] == b && data[i + 3] == b
    })
}

/// `rle::find_runs`: the runs (start in `rle`, byte, count) as `unrle` reads them; Err at a
/// quartet with no count byte (the runs before it are kept, as the original leaves them)
fn find_runs(rle: &[u8], runs: &mut Vec<(u32, u8, u8)>) -> bool {
    runs.clear();
    let n = rle.len();
    let mut i = 0;
    while i + 3 < n {
        let c = rle[i];
        if rle[i + 1] == c && rle[i + 2] == c && rle[i + 3] == c {
            let Some(&extra) = rle.get(i + 4) else {
                return false;
            };
            runs.push((i as u32, c, extra));
            i += 5;
        } else {
            i += 1;
        }
    }
    true
}

enum Hit {
    Done(usize),
    Long { wi: usize, w: usize, d: usize, code: u32 },
}

/// `PageSettlement<'_, true>` (FUSED)
struct Settle {
    runs: Vec<(u32, u8, u8)>,
    at: usize,
    raw: usize,
    dest: usize,
    crc: u32,
}

impl Settle {
    fn ceiling(&self, raw_n: usize) -> usize {
        self.dest + (raw_n - self.raw)
    }
}

impl Walk<'_> {
    fn grow(&mut self, to: usize) {
        if self.out.len() < to {
            let from = self.out.len();
            self.log.fill((self.rg.out, from), to - from, 64, GROW);
            self.out.resize(to, 0);
        }
    }

    /// `copy_long_slice(&mut out[d..d + len], &long[start..start + len])`
    fn copy_long(&mut self, d: usize, start: usize, len: usize, stage: u8, dep: u32) {
        let (lg, out) = (self.rg.long, self.rg.out);
        if len >= 16 {
            let mut i = 0;
            while i + 32 <= len {
                self.log.ld(lg, start + i, 32, stage, dep);
                self.log.st(out, d + i, 32, stage, dep);
                i += 32;
            }
            if i + 16 <= len {
                self.log.ld(lg, start + i, 16, stage, dep);
                self.log.st(out, d + i, 16, stage, dep);
            }
            self.log.ld(lg, start + len - 16, 16, stage, dep);
            self.log.st(out, d + len - 16, 16, stage, dep);
        } else {
            self.log.ld(lg, start, len, stage, dep);
            self.log.st(out, d, len, stage, dep);
        }
        self.out[d..d + len].copy_from_slice(&self.long[start..start + len]);
    }

    /// `long_word(&slots[w], long)`: the word's bounds, read from its slot
    fn long_word(&mut self, w: usize, dep: u32) -> (usize, usize, u32) {
        let s = &self.slots[w];
        let start = u32::from_le_bytes(s[..4].try_into().unwrap()) as usize;
        let end = u32::from_le_bytes(s[4..8].try_into().unwrap()) as usize;
        let r = self.log.ld(self.rg.slots, w * INLINE, 8, LONGW, dep);
        (start, end - start, r)
    }

    /// `spell_codes_until_long`, over codes held in `src` (out's tail or the evacuated links)
    fn spell_until_long(&mut self, src: (u8, usize), cnt: usize, start_wi: usize, d0: usize, page_dep: u32) -> Hit {
        let (sl, wd, out) = (self.rg.slots, self.rg.widths, self.rg.out);
        let code_at = |w: &Walk, i: usize| -> usize {
            let b = if src.0 == w.rg.out {
                [w.out[src.1 + 2 * i], w.out[src.1 + 2 * i + 1]]
            } else {
                let byte = src.1 + 2 * i;
                let word = w.links[byte / 4].to_le_bytes();
                [word[byte % 4], word[byte % 4 + 1]]
            };
            usize::from(u16::from_le_bytes(b))
        };
        let mut i = start_wi;
        let pair_end = start_wi + ((cnt - start_wi) & !1);
        let mut d = d0;
        while i < pair_end {
            let c = self.log.ld(src.0, src.1 + 2 * i, 4, SPELL, page_dep);
            let (w0, w1) = (code_at(self, i), code_at(self, i + 1));
            let r0 = self.log.ld(wd, w0, 1, SPELL, c);
            let r1 = self.log.ld(wd, w1, 1, SPELL, c);
            let (l0, l1) = (self.widths[w0], self.widths[w1]);
            if ((l0 | l1) & 0x80) == 0 {
                self.log.ld(sl, w0 * INLINE, INLINE, SPELL, c);
                self.log.st(out, d, INLINE, SPELL, r0);
                self.out[d..d + INLINE].copy_from_slice(&self.slots[w0]);
                d += usize::from(l0);
                self.log.ld(sl, w1 * INLINE, INLINE, SPELL, c);
                self.log.st(out, d, INLINE, SPELL, r1);
                self.out[d..d + INLINE].copy_from_slice(&self.slots[w1]);
                d += usize::from(l1);
                i += 2;
                continue;
            }
            if l0 != LONG {
                self.log.ld(sl, w0 * INLINE, INLINE, SPELL, c);
                self.log.st(out, d, INLINE, SPELL, r0);
                self.out[d..d + INLINE].copy_from_slice(&self.slots[w0]);
                d += usize::from(l0);
                return Hit::Long { wi: i + 1, w: w1, d, code: c };
            }
            return Hit::Long { wi: i, w: w0, d, code: c };
        }
        if i < cnt {
            let c = self.log.ld(src.0, src.1 + 2 * i, 2, SPELL, page_dep);
            let w = code_at(self, i);
            let r = self.log.ld(wd, w, 1, SPELL, c);
            let len = self.widths[w];
            if len == LONG {
                return Hit::Long { wi: i, w, d, code: c };
            }
            self.log.ld(sl, w * INLINE, INLINE, SPELL, c);
            self.log.st(out, d, INLINE, SPELL, r);
            self.out[d..d + INLINE].copy_from_slice(&self.slots[w]);
            d += usize::from(len);
        }
        Hit::Done(d)
    }

    /// `PageSettlement::page`
    fn page(&mut self, st: &mut Settle, d: &mut usize, top: Option<usize>, raw_n: usize) -> bool {
        *d - st.at < SETTLE_TARGET || self.settle(st, d, top, raw_n, false)
    }

    /// `PageSettlement::complete`
    fn complete(&mut self, st: &mut Settle, mut d: usize, raw_n: usize) -> Option<u32> {
        if st.raw + (d - st.dest) != raw_n || !self.settle(st, &mut d, None, raw_n, true) {
            return None;
        }
        self.out.truncate(d);
        Some(!st.crc)
    }

    /// `PageSettlement::<true>::settle`
    fn settle(&mut self, st: &mut Settle, d: &mut usize, top: Option<usize>, raw_n: usize, last: bool) -> bool {
        self.settles += 1;
        let o = self.rg.out;
        let raw = st.raw + (*d - st.dest);
        if raw > raw_n {
            return false;
        }
        let at = st.at;
        let len = *d - at;
        let carry_default = if last { 0 } else { len.min(4) };
        let commit_len = len - carry_default;
        let seam_start = commit_len.saturating_sub(3);
        // the seam's check: `crc::has_rle1_quartet(&data[seam_start..])`
        if len > seam_start {
            self.log.ld(o, at + seam_start, len - seam_start, SETTLE, NONE);
        }
        if quartet_at(&self.out[at + seam_start..*d]).is_none() {
            // `crc::try_update_clean_rle1_with`: the AVX2 + PCLMULQDQ single pass from 129
            // bytes (64-byte blocks, stopping at the first block holding a quartet), else
            // the scalar filter then the scalar CRC
            let data = &self.out[at..at + commit_len];
            let q = quartet_at(data);
            if commit_len >= 129 {
                let upto = q.map_or(commit_len, |i| ((i + 3) / 64 + 1) * 64).min(commit_len);
                self.log.scan((o, at), upto, 64, SETTLE);
            } else {
                self.log.scan((o, at), q.map_or(commit_len, |i| i + 4), 16, SETTLE);
                if q.is_none() {
                    self.log.scan((o, at), commit_len, 16, SETTLE);
                }
            }
            if q.is_none() {
                st.raw = raw;
                st.dest = *d;
                st.at = *d - carry_default;
                st.crc = crc_update(st.crc, &self.out[at..at + commit_len]);
                return true;
            }
        }
        self.run_settles += 1;
        // `rle::find_runs` (AVX2: four overlapping 32-byte loads per 32 positions)
        let mut i = 0;
        while i + 35 <= len {
            for k in 0..4 {
                self.log.ld(o, at + i + k, 32, SETTLE, NONE);
            }
            i += 32;
        }
        if i < len {
            self.log.ld(o, at + i, len - i, SETTLE, NONE);
        }
        let ok = find_runs(&self.out[at..*d], &mut st.runs);
        if !ok && last {
            return false;
        }
        st.raw = raw;
        st.dest = *d;
        let mut carry = carry_default;
        if let Some(&(first, _, _)) = st.runs.first() {
            let (mut excess, mut shift) = (0isize, 0isize);
            for &(_, _, e) in st.runs.iter() {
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
                self.grow(end + INLINE);
                self.log.copy((o, first), (o, first + shift), *d - first, 32, SETTLE, NONE);
                self.out.copy_within(first..*d, first + shift);
            }
            let (mut src, mut dst) = (first + shift, first);
            let runs = std::mem::take(&mut st.runs);
            for &(j, b, c) in runs.iter() {
                let next = at + shift + j as usize;
                if src != dst && src < next {
                    self.log.copy((o, src), (o, dst), next - src, 32, SETTLE, NONE);
                    self.out.copy_within(src..next, dst);
                }
                dst += next - src;
                let len = c as usize + 4;
                self.log.fill((o, dst), len, 32, SETTLE);
                self.out[dst..dst + len].fill(b);
                src = next + 5;
                dst += len;
            }
            st.runs = runs;
            if src != dst && src < end {
                self.log.copy((o, src), (o, dst), end - src, 32, SETTLE, NONE);
                self.out.copy_within(src..end, dst);
            }
            carry = carry.min(end - src);
            *d = dst + (end - src);
            st.dest = *d;
        }
        let new_at = *d - carry;
        // `crc::update_with`: PCLMULQDQ folding in 64-byte blocks from 128 bytes, else 16 at a time
        let k = new_at - at;
        self.log.scan((o, at), k, if k >= 128 { 64 } else { 16 }, SETTLE);
        st.crc = crc_update(st.crc, &self.out[at..new_at]);
        st.at = new_at;
        true
    }

    /// `Arena::run_out_u16_v2_fast` with the anchors of `chase_pages` around it
    #[allow(clippy::type_complexity)]
    fn chase(&mut self, root: u32, bits: u32, stop: u32, max_pages: usize) -> Option<([usize; N], usize, [u16; N], [u16; N], [u16; N])> {
        let (lk, st_, o, np) = (self.rg.links, self.rg.stack, self.rg.out, self.rg.next);
        let n = self.n;
        let m = self.links.len();
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let mut initial = [0u32; N];
        for i in 0..N {
            let a = at[i];
            self.log.ld(lk, a * 4, 4, ANCHOR, NONE);
            self.log.st(lk, a * 4, 4, ANCHOR, NONE);
            self.log.st(st_, S_INITIAL + 4 * i, 4, ANCHOR, NONE);
            initial[i] = std::mem::replace(&mut self.links[a], (stop << bits) | a as u32);
        }
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];
        // the segment lists start empty (the original's array initialisers)
        self.log.fill((st_, S_SEG_HEAD), 6 * N, 32, ANCHOR);

        let mask = (1u32 << bits) - 1;
        let mut follower = [N; N];
        self.log.fill((st_, S_FOLLOWER), 8 * N, 32, ANCHOR);
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state = [0u32; LANES];
        let mut dep = [NONE; LANES];
        for k in 0..LANES {
            dep[k] = self.log.ld(st_, S_INITIAL + 4 * k, 4, CHASE, NONE);
            state[k] = initial[k];
        }
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        let mut num_pages = 0usize;
        let result = 'run: {
            while complete < N {
                for step in 0..QUANTUM {
                    for lane in 0..LANES {
                        let x = state[lane];
                        batch[lane][step] = (x >> bits) as u16;
                        self.log.st(st_, S_BATCH + lane * 64 + step * 2, 2, CHASE, NONE);
                        let idx = (x & mask) as usize;
                        dep[lane] = self.log.ld(lk, idx * 4, 4, CHASE, dep[lane]);
                        state[lane] = self.links[idx];
                    }
                }
                for lane in 0..LANES {
                    let part = owner[lane];
                    if part == N {
                        continue;
                    }
                    let done = (state[lane] >> bits) == stop;
                    let len = if done {
                        batch[lane].iter().position(|&x| x == stop as u16).unwrap_or(QUANTUM)
                    } else {
                        QUANTUM
                    };
                    taken += len;
                    if taken > m || len == 0 {
                        break 'run None;
                    }
                    let tl = self.log.ld(st_, S_SEG_TAIL + 2 * part, 2, PAGE, NONE);
                    self.log.ld(st_, S_SEG_TAIL_LEN + 2 * part, 2, PAGE, NONE);
                    let mut tpage = seg_tail[part];
                    let mut tlen = usize::from(seg_tail_len[part]);
                    if tpage == NONE_PAGE || tlen == PAGE_CODES {
                        if num_pages >= max_pages {
                            break 'run None;
                        }
                        let p = num_pages as u16;
                        num_pages += 1;
                        self.log.st(np, 2 * usize::from(p), 2, PAGE, NONE);
                        self.next_page.push(NONE_PAGE);
                        if tpage == NONE_PAGE {
                            self.log.st(st_, S_SEG_HEAD + 2 * part, 2, PAGE, NONE);
                            seg_head[part] = p;
                        } else {
                            self.log.st(np, 2 * usize::from(tpage), 2, PAGE, tl);
                            self.next_page[usize::from(tpage)] = p;
                        }
                        self.log.st(st_, S_SEG_TAIL + 2 * part, 2, PAGE, NONE);
                        seg_tail[part] = p;
                        tpage = p;
                        tlen = 0;
                    }
                    let base = page_start(n, tpage) + tlen * 2;
                    self.log.ld(st_, S_BATCH + lane * 64, len * 2, PAGE, NONE);
                    self.log.st(o, base, len * 2, PAGE, tl);
                    for (j, &c) in batch[lane][..len].iter().enumerate() {
                        self.out[base + 2 * j..base + 2 * j + 2].copy_from_slice(&c.to_le_bytes());
                    }
                    self.log.st(st_, S_SEG_TAIL_LEN + 2 * part, 2, PAGE, NONE);
                    seg_tail_len[part] = (tlen + len) as u16;
                    if done {
                        let x = (state[lane] & mask) as usize;
                        let offset = (x + m - root as usize) % m;
                        let id = (offset * N).div_ceil(m);
                        if id >= N || id * m / N != offset {
                            break 'run None;
                        }
                        self.log.st(st_, S_FOLLOWER + 8 * part, 8, PAGE, NONE);
                        follower[part] = id;
                        complete += 1;
                        if next < N {
                            owner[lane] = next;
                            dep[lane] = self.log.ld(st_, S_INITIAL + 4 * next, 4, CHASE, NONE);
                            state[lane] = initial[next];
                            next += 1;
                        } else {
                            owner[lane] = N;
                        }
                    }
                }
            }
            if taken != m {
                break 'run None;
            }
            // `trace_cycle`
            let mut path = [0usize; N];
            let mut visited = [false; N];
            let mut part = 0usize;
            let mut ok = true;
            for (i, x) in path.iter_mut().enumerate() {
                if part >= N || visited[part] {
                    ok = false;
                    break;
                }
                visited[part] = true;
                *x = part;
                self.log.ld(st_, S_FOLLOWER + 8 * part, 8, PAGE, NONE);
                self.log.st(st_, S_PATH + 8 * i, 8, PAGE, NONE);
                part = follower[part];
            }
            if !ok || part != 0 {
                break 'run None;
            }
            Some((path, num_pages))
        };
        for i in 0..N {
            self.log.ld(st_, S_INITIAL + 4 * i, 4, RESTORE, NONE);
            self.log.st(lk, at[i] * 4, 4, RESTORE, NONE);
            self.links[at[i]] = initial[i];
        }
        let (path, num_pages) = result?;
        Some((path, num_pages, seg_head, seg_tail, seg_tail_len))
    }

    /// `Arena::evacuate_to_edges_u16`: returns the evacuated code count
    #[allow(clippy::too_many_arguments)]
    fn evacuate(&mut self, cur: (usize, usize), path: &[usize; N], cur_idx: usize, next_in_cur: u16, next_dep: u32,
        seg_head: &[u16; N], seg_tail: &[u16; N], seg_tail_len: &[u16; N]) -> usize {
        let (o, lk, np, st_) = (self.rg.out, self.rg.links, self.rg.next, self.rg.stack);
        let n = self.n;
        if self.evacuated_at.is_none() {
            self.evacuated_at = Some(self.log.recs.len());
        }
        let mut bytes_out: Vec<u8> = Vec::new();
        let mut bpos = 0usize;
        let mut put = |w: &mut Walk, from: usize, len: usize, bpos: &mut usize, dep: u32| {
            w.log.copy((o, from), (lk, *bpos), len, 64, EVAC, dep);
            bytes_out.extend_from_slice(&w.out[from..from + len]);
            *bpos += len;
        };
        put(self, cur.0, cur.1, &mut bpos, NONE);
        let mut p = next_in_cur;
        let mut pdep = next_dep;
        let cur_seg = path[cur_idx];
        while p != NONE_PAGE {
            self.log.ld(st_, S_SEG_TAIL + 2 * cur_seg, 2, EVAC, NONE);
            let cnt = if p == seg_tail[cur_seg] { usize::from(seg_tail_len[cur_seg]) } else { PAGE_CODES };
            let base = page_start(n, p);
            put(self, base, cnt * 2, &mut bpos, pdep);
            pdep = self.log.ld(np, 2 * usize::from(p), 2, EVAC, pdep);
            p = self.next_page[usize::from(p)];
        }
        for (k, &seg) in path[cur_idx + 1..].iter().enumerate() {
            self.log.ld(st_, S_PATH + 8 * (cur_idx + 1 + k), 8, EVAC, NONE);
            let mut q = seg_head[seg];
            let mut qdep = self.log.ld(st_, S_SEG_HEAD + 2 * seg, 2, EVAC, NONE);
            while q != NONE_PAGE {
                self.log.ld(st_, S_SEG_TAIL + 2 * seg, 2, EVAC, NONE);
                let cnt = if q == seg_tail[seg] { usize::from(seg_tail_len[seg]) } else { PAGE_CODES };
                let base = page_start(n, q);
                put(self, base, cnt * 2, &mut bpos, qdep);
                qdep = self.log.ld(np, 2 * usize::from(q), 2, EVAC, qdep);
                q = self.next_page[usize::from(q)];
            }
        }
        // the evacuated bytes now live in the dead links buffer
        for (i, ch) in bytes_out.chunks(4).enumerate() {
            let mut w = self.links[i].to_le_bytes();
            w[..ch.len()].copy_from_slice(ch);
            self.links[i] = u32::from_le_bytes(w);
        }
        bpos / 2
    }

    /// `spell_evac_u16_settle::<true>`
    fn spell_evac(&mut self, st: &mut Settle, evac_codes: usize, mut d: usize, raw_n: usize) -> Option<u32> {
        let lk = self.rg.links;
        if !self.page(st, &mut d, None, raw_n) {
            return None;
        }
        let mut chunk_at = 0usize; // byte offset in the evacuated links
        let total = evac_codes * 2;
        while chunk_at < total {
            let clen = U16_PAGE_BYTES.min(total - chunk_at);
            let cnt = clen / 2;
            let ceiling = st.ceiling(raw_n);
            if self.out.len() < ceiling + INLINE {
                self.grow(ceiling + INLINE);
            }
            if d + cnt * INLINE <= ceiling {
                let mut wi = 0usize;
                while wi < cnt {
                    match self.spell_until_long((lk, chunk_at), cnt, wi, d, NONE) {
                        Hit::Done(nd) => {
                            d = nd;
                            break;
                        }
                        Hit::Long { wi: lwi, w, d: ld, code } => {
                            let (start, len, r) = self.long_word(w, code);
                            let end = ld + len;
                            if end > ceiling {
                                return None;
                            }
                            self.copy_long(ld, start, len, LONGW, r);
                            d = end;
                            wi = lwi + 1;
                            if d + (cnt - wi) * INLINE > ceiling {
                                for j in wi..cnt {
                                    if d >= ceiling {
                                        return None;
                                    }
                                    let (d2, ok) = self.spell_checked((lk, chunk_at), j, d, ceiling)?;
                                    d = d2;
                                    if !ok {
                                        return None;
                                    }
                                }
                                break;
                            }
                        }
                    }
                }
            } else {
                for j in 0..cnt {
                    if d >= ceiling {
                        return None;
                    }
                    let (d2, ok) = self.spell_checked((lk, chunk_at), j, d, ceiling)?;
                    d = d2;
                    if !ok {
                        return None;
                    }
                }
            }
            if !self.page(st, &mut d, None, raw_n) {
                return None;
            }
            chunk_at += clen;
        }
        self.complete(st, d, raw_n)
    }

    /// One code spelled with every bound checked (the evacuated speller's per-code path):
    /// `Some((d, true))` spelled, `Some((d, false))` past the ceiling
    fn spell_checked(&mut self, src: (u8, usize), j: usize, d: usize, ceiling: usize) -> Option<(usize, bool)> {
        let byte = src.1 + 2 * j;
        let word = self.links[byte / 4].to_le_bytes();
        let cw = usize::from(u16::from_le_bytes([word[byte % 4], word[byte % 4 + 1]]));
        let c = self.log.ld(src.0, byte, 2, SPELL, NONE);
        let r = self.log.ld(self.rg.widths, cw, 1, SPELL, c);
        let len = self.widths[cw];
        if len == LONG {
            let (start, l, rs) = self.long_word(cw, c);
            if d + l > ceiling {
                return Some((d, false));
            }
            self.copy_long(d, start, l, LONGW, rs);
            Some((d + l, true))
        } else {
            self.log.ld(self.rg.slots, cw * INLINE, INLINE, SPELL, c);
            self.log.st(self.rg.out, d, INLINE, SPELL, r);
            self.out[d..d + INLINE].copy_from_slice(&self.slots[cw]);
            Some((d + usize::from(len), true))
        }
    }

    /// `Arena::spell_direct_settle::<true>`
    #[allow(clippy::too_many_arguments)]
    fn spell_direct(&mut self, st: &mut Settle, path: &[usize; N], seg_head: &[u16; N], seg_tail: &[u16; N],
        seg_tail_len: &[u16; N], safe_top: usize) -> Option<u32> {
        let (o, np, st_) = (self.rg.out, self.rg.next, self.rg.stack);
        let n = self.n;
        let mut d = 0usize;
        for (idx, &seg) in path.iter().enumerate() {
            self.log.ld(st_, S_PATH + 8 * idx, 8, SPELL, NONE);
            let mut p = seg_head[seg];
            let mut pdep = self.log.ld(st_, S_SEG_HEAD + 2 * seg, 2, SPELL, NONE);
            while p != NONE_PAGE {
                self.log.ld(st_, S_SEG_TAIL + 2 * seg, 2, SPELL, NONE);
                let cnt = if p == seg_tail[seg] {
                    self.log.ld(st_, S_SEG_TAIL_LEN + 2 * seg, 2, SPELL, NONE);
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let ndep = self.log.ld(np, 2 * usize::from(p), 2, SPELL, pdep);
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(n, p);
                if d + cnt * INLINE > safe_top {
                    let ev = self.evacuate((base, cnt * 2), path, idx, next_p, ndep, seg_head, seg_tail, seg_tail_len);
                    return self.spell_evac(st, ev, d, n);
                }
                let mut wi = 0usize;
                while wi < cnt {
                    match self.spell_until_long((o, base), cnt, wi, d, pdep) {
                        Hit::Done(nd) => {
                            d = nd;
                            break;
                        }
                        Hit::Long { wi: lwi, w, d: ld, code } => {
                            let (start, len, r) = self.long_word(w, code);
                            let end = ld + len;
                            let ceiling = st.ceiling(n);
                            if end > ceiling {
                                return None;
                            }
                            if end + (cnt - lwi - 1) * INLINE > safe_top {
                                let from = base + (lwi + 1) * 2;
                                let ev = self.evacuate((from, base + cnt * 2 - from), path, idx, next_p, ndep, seg_head, seg_tail, seg_tail_len);
                                self.grow(end + INLINE);
                                self.copy_long(ld, start, len, LONGW, r);
                                return self.spell_evac(st, ev, end, n);
                            }
                            self.copy_long(ld, start, len, LONGW, r);
                            d = end;
                            wi = lwi + 1;
                        }
                    }
                }
                if !self.page(st, &mut d, Some(safe_top), n) {
                    return None;
                }
                p = next_p;
                pdep = ndep;
            }
        }
        self.complete(st, d, n)
    }
}

/// `Arena::try_walk_settle` with `eligible` true (the caller checks `predecessor.is_none() &&
/// extra.is_empty()`)
pub fn walk_settle(inp: Input) -> Result {
    let mut log = Log::new(STAGES);
    let m = inp.links.len();
    let rg = Rg {
        links: log.region("links", inp.base_links, 4 * m as u64),
        slots: log.region("slots", inp.base_slots, (INLINE * inp.slots.len()) as u64),
        widths: log.region("widths", inp.base_widths, inp.widths.len() as u64),
        long: log.region("long", inp.base_long, inp.long.len().max(1) as u64),
        out: log.region("out", inp.base_out, inp.out_bytes),
        next: log.region("next_page", inp.base_next, 2 * (m / PAGE_CODES + N + 2) as u64),
        stack: log.region("stack", STACK_BASE, S_BYTES as u64),
    };
    let mut w = Walk {
        log,
        rg,
        n: inp.n,
        links: inp.links,
        slots: inp.slots,
        widths: inp.widths,
        long: inp.long,
        out: inp.out,
        next_page: Vec::new(),
        evacuated_at: None,
        settles: 0,
        run_settles: 0,
    };
    let (n, root, bits) = (inp.n, inp.root, inp.bits);
    let fin = |w: Walk, outcome, num_pages| Result {
        outcome,
        out: w.out,
        log: w.log,
        num_pages,
        evacuated_at: w.evacuated_at,
        settles: w.settles,
        run_settles: w.run_settles,
    };
    // `phase1_setup`
    if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) || w.slots.len() != w.widths.len() {
        return fin(w, Outcome::NotApplied, 0);
    }
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    if w.widths.len() > stop as usize || m > (1usize << bits) {
        return fin(w, Outcome::NotApplied, 0);
    }
    let max_pages = m / PAGE_CODES + N + 2;
    if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
        return fin(w, Outcome::NotApplied, 0);
    }
    w.grow(n + INLINE);
    let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) = w.chase(root, bits, stop, max_pages) else {
        return fin(w, Outcome::NotApplied, 0);
    };
    let back_top = n - num_pages * U16_PAGE_BYTES;
    let mut st = Settle { runs: Vec::new(), at: 0, raw: 0, dest: 0, crc: !0u32 };
    let r = w.spell_direct(&mut st, &path, &seg_head, &seg_tail, &seg_tail_len, back_top);
    let outcome = match r {
        Some(crc) => Outcome::Finished(crc),
        None => Outcome::RetryFromRuns,
    };
    fin(w, outcome, num_pages)
}
