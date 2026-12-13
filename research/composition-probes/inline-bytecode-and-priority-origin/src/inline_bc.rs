#![forbid(unsafe_code)]
//! Part A (`inline-literal-excursion-id-bytecode`):
//! Compact inline-literal + excursion-ID bytecode replacing `island-loans-i9`'s
//! 301 MB `(pool[lit+exc], chunked_32B_ops, stops)` programme.
//!
//! Format of `stream` (with 32-byte trailing guard):
//! - `0x00..=0x7F`: inline literal run of `len = tag + 1` (1..=128) bytes immediately following.
//! - `0x80..=0xDF`: 2-byte short excursion ID `((tag - 0x80) << 8) | next_byte` (0..24,575).
//! - `0xE0`: extended excursion ID followed by 4-byte LE `u32`.
//! - `0xF0`: sparse RLE1 count followed by 1-byte `count: u8` (fills `count` copies of `out[x-1]`).
//! - `0xF1`: long inline literal followed by 2-byte LE `u16` length + literal bytes.
//! - `0xFF`: end of stream.

use crate::island_ref::{classify_rle1_counts, Lap};
use mibz2::ErrorKind;
use std::collections::HashMap;

const SHORT_ID_LIMIT: usize = (0xE0 - 0x80) * 256; // 24,576

#[derive(Clone, Default)]
pub struct InlineProgram {
    /// Deduplicated wide excursions (`len >= min_exc`) + 32-byte trailing guard.
    pub dict_pool: Vec<u8>,
    /// Packed `(offset_u32 | (len_u32 << 32))` per excursion ID.
    pub dict_meta: Vec<u64>,
    /// Sequential bytecode stream (inline literals, excursion IDs, inline RLE1 count ops) + 32-byte guard.
    pub stream: Vec<u8>,
    pub stream_len: usize,
    pub n: usize,
    pub out_len: usize,
    pub peak: usize,
    pub crc: u32,
    pub end: Option<u32>,
    // Diagnostic accounting
    pub lit_bytes: usize,
    pub exc_refs: usize,
    pub stop_count: usize,
}

impl InlineProgram {
    /// Exact logical programme bytes comparable to `IslandTape::logical_prog_bytes()` (+96 B header).
    pub fn logical_prog_bytes(&self) -> usize {
        self.dict_pool.len() + 8 * self.dict_meta.len() + self.stream.len() + 96
    }

    /// Matched construction from `Lap` (identical `(literal, excursion)` pairs to `island-loans-i9`).
    pub fn from_lap(l: &Lap, h: u32, min_exc: usize, crc: u32) -> Self {
        let mut dict_pool = Vec::new();
        let mut dict_meta = Vec::new();
        let mut dict_map = HashMap::<Vec<u8>, usize>::new();
        let mut stream = Vec::new();

        let cuts = classify_rle1_counts(&l.bytes);
        let mut cut_idx = 0usize;
        let mut raw_pos = 0usize;
        let mut lit_bytes = 0usize;
        let mut exc_refs = 0usize;
        let mut stop_count = 0usize;
        let mut growth = 0isize;
        let n = l.bytes.len();
        let mut peak = n + 32;

        let emit_lit_slice = |s: &[u8], stream: &mut Vec<u8>, lit_bytes: &mut usize| {
            let mut off = 0;
            while off < s.len() {
                let rem = s.len() - off;
                if rem <= 128 {
                    stream.push((rem - 1) as u8);
                    stream.extend_from_slice(&s[off..]);
                    *lit_bytes += rem;
                    off += rem;
                } else {
                    let take = rem.min(u16::MAX as usize);
                    stream.push(0xF1);
                    stream.extend_from_slice(&(take as u16).to_le_bytes());
                    stream.extend_from_slice(&s[off..off + take]);
                    *lit_bytes += take;
                    off += take;
                }
            }
        };

        let emit_with_cuts = |w: &[u8],
                              is_literal: bool,
                              raw_pos: &mut usize,
                              cut_idx: &mut usize,
                              stream: &mut Vec<u8>,
                              dict_pool: &mut Vec<u8>,
                              dict_meta: &mut Vec<u64>,
                              dict_map: &mut HashMap<Vec<u8>, usize>,
                              lit_bytes: &mut usize,
                              exc_refs: &mut usize,
                              stop_count: &mut usize,
                              growth: &mut isize,
                              peak: &mut usize| {
            if w.is_empty() {
                return;
            }
            let end = *raw_pos + w.len();
            let has_cut = *cut_idx < cuts.len() && cuts[*cut_idx] < end;
            if !is_literal && !has_cut {
                let id = if let Some(&id) = dict_map.get(w) {
                    id
                } else {
                    let id = dict_meta.len();
                    let off = dict_pool.len() as u64;
                    dict_pool.extend_from_slice(w);
                    dict_meta.push(off | ((w.len() as u64) << 32));
                    dict_map.insert(w.to_vec(), id);
                    id
                };
                push_exc_op(stream, id);
                *exc_refs += 1;
                *raw_pos = end;
                return;
            }
            // Either literal or contains an RLE1 count cut: split at cuts and emit inline.
            let mut cur = 0usize;
            while *cut_idx < cuts.len() && cuts[*cut_idx] < end {
                let cpos = cuts[*cut_idx] - *raw_pos;
                if cpos > cur {
                    let sub = &w[cur..cpos];
                    if !is_literal && sub.len() >= min_exc {
                        let id = if let Some(&id) = dict_map.get(sub) {
                            id
                        } else {
                            let id = dict_meta.len();
                            let off = dict_pool.len() as u64;
                            dict_pool.extend_from_slice(sub);
                            dict_meta.push(off | ((sub.len() as u64) << 32));
                            dict_map.insert(sub.to_vec(), id);
                            id
                        };
                        push_exc_op(stream, id);
                        *exc_refs += 1;
                    } else {
                        emit_lit_slice(sub, stream, lit_bytes);
                    }
                }
                let cnt = w[cpos];
                stream.push(0xF0);
                stream.push(cnt);
                *stop_count += 1;
                *growth += cnt as isize - 1;
                let need = (n as isize + *growth) as usize + 32;
                if need > *peak {
                    *peak = need;
                }
                cur = cpos + 1;
                *cut_idx += 1;
            }
            if cur < w.len() {
                let sub = &w[cur..];
                if !is_literal && sub.len() >= min_exc {
                    let id = if let Some(&id) = dict_map.get(sub) {
                        id
                    } else {
                        let id = dict_meta.len();
                        let off = dict_pool.len() as u64;
                        dict_pool.extend_from_slice(sub);
                        dict_meta.push(off | ((sub.len() as u64) << 32));
                        dict_map.insert(sub.to_vec(), id);
                        id
                    };
                    push_exc_op(stream, id);
                    *exc_refs += 1;
                } else {
                    emit_lit_slice(sub, stream, lit_bytes);
                }
            }
            *raw_pos = end;
        };

        l.pairs(h, min_exc, |x, y| {
            emit_with_cuts(
                x,
                true,
                &mut raw_pos,
                &mut cut_idx,
                &mut stream,
                &mut dict_pool,
                &mut dict_meta,
                &mut dict_map,
                &mut lit_bytes,
                &mut exc_refs,
                &mut stop_count,
                &mut growth,
                &mut peak,
            );
            emit_with_cuts(
                y,
                false,
                &mut raw_pos,
                &mut cut_idx,
                &mut stream,
                &mut dict_pool,
                &mut dict_meta,
                &mut dict_map,
                &mut lit_bytes,
                &mut exc_refs,
                &mut stop_count,
                &mut growth,
                &mut peak,
            );
        });
        assert_eq!(raw_pos, n);
        assert_eq!(cut_idx, cuts.len());
        stream.push(0xFF);
        let stream_len = stream.len();
        stream.extend_from_slice(&[0u8; 32]);
        dict_pool.extend_from_slice(&[0u8; 32]);

        let out_len = (n as isize + growth) as usize;
        Self {
            dict_pool,
            dict_meta,
            stream,
            stream_len,
            n,
            out_len,
            peak,
            crc,
            end: None,
            lit_bytes,
            exc_refs,
            stop_count,
        }
    }

    /// Evaluate directly into `out[base..]` with real RLE1 expansion and zero `temp` buffer.
    #[inline]
    pub fn eval_into(&self, out: &mut Vec<u8>, base: usize) {
        let need = base + self.peak;
        if out.len() < need {
            out.resize(need, 0);
        }
        let dst = out.as_mut_slice();
        let stream = self.stream.as_slice();
        let dict_pool = self.dict_pool.as_slice();
        let dict_meta = self.dict_meta.as_slice();

        let mut x = base;
        let mut sp = 0usize;
        loop {
            let tag = stream[sp];
            sp += 1;
            if tag < 0x80 {
                let len = (tag as usize) + 1;
                if len <= 32 {
                    dst[x..x + 32].copy_from_slice(&stream[sp..sp + 32]);
                } else {
                    dst[x..x + len].copy_from_slice(&stream[sp..sp + len]);
                }
                sp += len;
                x += len;
            } else if tag < 0xE0 {
                let id = (((tag - 0x80) as usize) << 8) | (stream[sp] as usize);
                sp += 1;
                let meta = dict_meta[id];
                let off = (meta & 0xFFFF_FFFF) as usize;
                let len = (meta >> 32) as usize;
                x = copy_guarded(dst, x, dict_pool, off, len);
            } else if tag == 0xF0 {
                let cnt = stream[sp] as usize;
                sp += 1;
                let b = dst[x - 1];
                dst[x..x + cnt].fill(b);
                x += cnt;
            } else if tag == 0xF1 {
                let len = u16::from_le_bytes([stream[sp], stream[sp + 1]]) as usize;
                sp += 2;
                dst[x..x + len].copy_from_slice(&stream[sp..sp + len]);
                sp += len;
                x += len;
            } else if tag == 0xE0 {
                let id = u32::from_le_bytes([
                    stream[sp],
                    stream[sp + 1],
                    stream[sp + 2],
                    stream[sp + 3],
                ]) as usize;
                sp += 4;
                let meta = dict_meta[id];
                let off = (meta & 0xFFFF_FFFF) as usize;
                let len = (meta >> 32) as usize;
                x = copy_guarded(dst, x, dict_pool, off, len);
            } else {
                debug_assert_eq!(tag, 0xFF);
                break;
            }
        }
        debug_assert_eq!(x - base, self.out_len);
        out.truncate(x);
    }
}

#[inline(always)]
fn push_exc_op(stream: &mut Vec<u8>, id: usize) {
    if id < SHORT_ID_LIMIT {
        stream.push(0x80 + (id >> 8) as u8);
        stream.push((id & 0xFF) as u8);
    } else {
        stream.push(0xE0);
        stream.extend_from_slice(&(id as u32).to_le_bytes());
    }
}

#[inline(always)]
fn copy_guarded(dst: &mut [u8], mut x: usize, src: &[u8], mut off: usize, mut len: usize) -> usize {
    if len <= 32 {
        dst[x..x + 32].copy_from_slice(&src[off..off + 32]);
        return x + len;
    }
    while len >= 32 {
        dst[x..x + 32].copy_from_slice(&src[off..off + 32]);
        x += 32;
        off += 32;
        len -= 32;
    }
    if len > 0 {
        dst[x..x + 32].copy_from_slice(&src[off..off + 32]);
        x += len;
    }
    x
}

// ============================================================================
// Zero-HashMap, Zero-Dense-LF Paid Run-Exchange Constructor (`IB_run`)
// ============================================================================

#[derive(Clone, Copy)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

#[derive(Clone, Copy)]
struct Tile {
    end: u32,
    delta: u32,
    symbol: u16, // 0..=255 byte, 256 = TERMINAL (retained row)
}

#[derive(Clone, Copy)]
struct Band {
    src_end: u32,
    dst: u32,
    word_id: u32,
}

#[derive(Clone, Copy, Default)]
struct WordMeta {
    /// Offset in `word_pool` (reversed = forward text order)
    off: u32,
    /// Length of thick excursion (excluding trailing thin byte)
    exc_len: u32,
    /// Trailing thin byte
    thin_byte: u8,
    /// Assigned dictionary ID in `InlineProgram` if `exc_len >= min_exc` (u32::MAX if unset)
    dict_id: u32,
    /// Precomputed RLE1 summary on the thick excursion slice `word_pool[off..off+exc_len]`
    has_quad: bool,
    first_byte: u8,
    prefix_run: u8,
    last_byte: u8,
    suffix_run: u8,
}

#[derive(Default)]
pub struct RunExchangeScratch {
    strips: Vec<Strip>,
    image_order: Vec<u32>,
    tiles: Vec<Tile>,
    dir: Vec<u32>,
    bands: Vec<Band>,
    word_pool: Vec<u8>,
    words: Vec<WordMeta>,
    edges: Vec<u32>,
    edge_word: Vec<u32>,
    trace_buf: Vec<u8>,
    lit_buf: Vec<u8>,
    /// Reusable block-local `InlineProgram` for ephemeral streaming mode
    pub prog: InlineProgram,
}

const TERMINAL: u16 = 256;
const PAGE: usize = 256;

#[inline]
pub fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat")
        .or_else(|_| std::fs::read_to_string("/proc/self/schedstat"))
        .unwrap_or_default();
    s.split_ascii_whitespace()
        .next()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RunExchangeTimings {
    pub pass1_ns: u64,
    pub tiles_dir_ns: u64,
    pub trace_ns: u64,
    pub wire_ns: u64,
    pub cycle_emit_ns: u64,
}

impl RunExchangeTimings {
    pub fn add_assign(&mut self, other: Self) {
        self.pass1_ns += other.pass1_ns;
        self.tiles_dir_ns += other.tiles_dir_ns;
        self.trace_ns += other.trace_ns;
        self.wire_ns += other.wire_ns;
        self.cycle_emit_ns += other.cycle_emit_ns;
    }
}

impl RunExchangeScratch {
    /// Shared paid run-space interval exchange graph construction (`pass1 + tiles + trace + wire`),
    /// returning `(mark, timings)`.
    fn build_graph_from_runs(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        h: u32,
        min_exc: usize,
        record_cpu: bool,
    ) -> Result<(u32, RunExchangeTimings), ErrorKind> {
        if n == 0 || (orig_ptr as usize) >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        let mut tim = RunExchangeTimings::default();
        let t0 = if record_cpu { thread_cpu_ns() } else { 0 };
        let n32 = n as u32;
        self.strips.clear();
        let mut thin = [0u32; 256];
        let mut thick_rows = [0u32; 256];
        let mut thick_cnt = [0u32; 256];
        let mut m = 0u32;
        let mut mark = 0u32;

        // Pass 1: coalesce maximal runs and classify thin (<= h) vs thick (> h), splitting at orig_ptr.
        {
            let mut pos = 0u32;
            let mut i = 0usize;
            while i < records.len() {
                let rec = records[i];
                let c = (rec >> 8) as u8;
                let mut w = u32::from(rec & 255);
                i += 1;
                while i < records.len() && (records[i] >> 8) as u8 == c {
                    w += u32::from(records[i] & 255);
                    i += 1;
                }
                let a = c as usize;
                let end = pos + w;
                if w <= h {
                    if pos <= orig_ptr && orig_ptr < end {
                        mark = m + (orig_ptr - pos);
                    }
                    thin[a] += w;
                    m += w;
                } else if pos <= orig_ptr && orig_ptr < end {
                    if pos < orig_ptr {
                        let lw = orig_ptr - pos;
                        self.strips.push(Strip {
                            from: pos,
                            to: thin[a] + thick_rows[a],
                            width: lw,
                            byte: c,
                        });
                        thick_rows[a] += lw;
                        thick_cnt[a] += 1;
                    }
                    mark = m;
                    thin[a] += 1;
                    m += 1;
                    if orig_ptr + 1 < end {
                        let rw = end - orig_ptr - 1;
                        self.strips.push(Strip {
                            from: orig_ptr + 1,
                            to: thin[a] + thick_rows[a],
                            width: rw,
                            byte: c,
                        });
                        thick_rows[a] += rw;
                        thick_cnt[a] += 1;
                    }
                } else {
                    self.strips.push(Strip {
                        from: pos,
                        to: thin[a] + thick_rows[a],
                        width: w,
                        byte: c,
                    });
                    thick_rows[a] += w;
                    thick_cnt[a] += 1;
                }
                pos = end;
            }
            debug_assert_eq!(pos, n32);
        }
        let t1 = if record_cpu { thread_cpu_ns() } else { 0 };
        tim.pass1_ns = t1.saturating_sub(t0);

        // Prefix sums for F-starts and thick-strip image order.
        let mut first = [0u32; 256];
        let mut all = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            first[a] = sum;
            all[a] = thin[a] + thick_rows[a];
            sum += all[a];
        }
        debug_assert_eq!(sum, n32);

        let ns = self.strips.len();
        self.image_order.resize(ns, 0);
        let mut write = [0u32; 256];
        let mut wsum = 0u32;
        for a in 0..256 {
            write[a] = wsum;
            wsum += thick_cnt[a];
        }

        // Build tiles covering [0, n) and image_order by F-bucket.
        self.tiles.clear();
        let mut last_x = 0u32;
        let mut retained_x = 0u32;
        for i in 0..ns {
            let s = &mut self.strips[i];
            let a = s.byte as usize;
            s.to += first[a];
            self.image_order[write[a] as usize] = i as u32;
            write[a] += 1;
            if s.from > last_x {
                self.tiles.push(Tile {
                    end: s.from,
                    delta: retained_x.wrapping_sub(last_x),
                    symbol: TERMINAL,
                });
                retained_x += s.from - last_x;
            }
            last_x = s.from + s.width;
            self.tiles.push(Tile {
                end: last_x,
                delta: s.to.wrapping_sub(s.from),
                symbol: u16::from(s.byte),
            });
        }
        if last_x < n32 {
            self.tiles.push(Tile {
                end: n32,
                delta: retained_x.wrapping_sub(last_x),
                symbol: TERMINAL,
            });
        }
        self.dir.clear();
        let mut ti = 0usize;
        for x in (0..n).step_by(PAGE) {
            let x32 = x as u32;
            while self.tiles[ti].end <= x32 {
                ti += 1;
            }
            self.dir.push(ti as u32);
        }
        let t2 = if record_cpu { thread_cpu_ns() } else { 0 };
        tim.tiles_dir_ns = t2.saturating_sub(t1);

        // Trace F-gaps between thick strip images to obtain bands + deduplicated excursion words.
        self.bands.clear();
        self.word_pool.clear();
        self.words.clear();
        let mut cursors = [0usize; 256];
        let mut k_rank = 0u32;
        let mut si = 0usize;
        for a in 0..256 {
            cursors[a] = self.bands.len();
            let mut x = first[a];
            let end_si = write[a] as usize;
            while si < end_si {
                let s = self.strips[self.image_order[si] as usize];
                if x < s.to {
                    self.trace_interval(x, s.to, a as u8, &mut k_rank, min_exc);
                }
                x = s.to + s.width;
                si += 1;
            }
            let bucket_end = first[a] + all[a];
            if x < bucket_end {
                self.trace_interval(x, bucket_end, a as u8, &mut k_rank, min_exc);
            }
        }
        debug_assert_eq!(k_rank, m);
        let t3 = if record_cpu { thread_cpu_ns() } else { 0 };
        tim.trace_ns = t3.saturating_sub(t2);

        // Wire forward edges[0..m] and edge_word[0..m] from thin runs + bands.
        let m_usize = m as usize;
        self.edges.resize(m_usize, 0);
        self.edge_word.resize(m_usize, 0);
        let mut stream_rank = [0u32; 256];
        let mut tsum = 0u32;
        for a in 0..256 {
            stream_rank[a] = tsum;
            tsum += thin[a];
        }
        let mut j = 0u32;
        {
            let mut pos = 0u32;
            let mut i = 0usize;
            while i < records.len() {
                let rec = records[i];
                let c = (rec >> 8) as u8;
                let mut w = u32::from(rec & 255);
                i += 1;
                while i < records.len() && (records[i] >> 8) as u8 == c {
                    w += u32::from(records[i] & 255);
                    i += 1;
                }
                let end = pos + w;
                let keep_w = if w <= h {
                    w
                } else if pos <= orig_ptr && orig_ptr < end {
                    1
                } else {
                    0
                };
                if keep_w > 0 {
                    let a = c as usize;
                    let mut z = stream_rank[a];
                    let z_end = z + keep_w;
                    while z < z_end {
                        let ci = cursors[a];
                        let b = self.bands[ci];
                        let bend = b.src_end;
                        let bstart = if ci == 0 {
                            0
                        } else {
                            self.bands[ci - 1].src_end
                        };
                        let span = (z_end.min(bend) - z) as usize;
                        let dst = (b.dst + (z - bstart)) as usize;
                        let wid = b.word_id;
                        for offset in 0..span {
                            self.edges[dst + offset] = j + offset as u32;
                            self.edge_word[dst + offset] = wid;
                        }
                        j += span as u32;
                        z += span as u32;
                        if z == bend {
                            cursors[a] += 1;
                        }
                    }
                    stream_rank[a] = z_end;
                }
                pos = end;
            }
            debug_assert_eq!(j, m);
        }
        let t4 = if record_cpu { thread_cpu_ns() } else { 0 };
        tim.wire_ns = t4.saturating_sub(t3);
        Ok((mark, tim))
    }

    /// Construct `InlineProgram` directly from paid `mibz2::runs::Runs::records()`
    /// WITHOUT dense `LF` (`Vec<(u32, u32, u8)>`), WITHOUT `HashMap`, and WITHOUT
    /// scanning `209.7 MB` of pre-RLE1 bytes!
    pub fn build_from_runs(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        h: u32,
        min_exc: usize,
        crc: u32,
    ) -> Result<(), ErrorKind> {
        self.build_from_runs_timed(records, n, orig_ptr, h, min_exc, crc, false)
            .map(|_| ())
    }

    pub fn build_from_runs_timed(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        h: u32,
        min_exc: usize,
        crc: u32,
        record_cpu: bool,
    ) -> Result<RunExchangeTimings, ErrorKind> {
        let (mark, mut tim) =
            self.build_graph_from_runs(records, n, orig_ptr, h, min_exc, record_cpu)?;
        let tc0 = if record_cpu { thread_cpu_ns() } else { 0 };

        // Walk the m-entry retained cycle from `mark`, emitting `InlineProgram` directly
        // with zero HashMap and zero full pre-RLE1 scan!
        self.prog.dict_pool.clear();
        self.prog.dict_meta.clear();
        self.prog.stream.clear();
        self.prog.n = n;
        self.prog.crc = crc;
        self.prog.end = None;
        self.prog.lit_bytes = 0;
        self.prog.exc_refs = 0;
        self.prog.stop_count = 0;

        self.lit_buf.clear();
        let mut run_byte = 0u8;
        let mut run_len = 0u8; // 0..=4 (4 means next pre-RLE1 byte is an RLE1 count!)
        let mut growth = 0isize;
        let mut peak = n + 32;
        let mut emitted_raw = 0usize;
        let mut cur = mark;

        while emitted_raw < n {
            let wid = self.edge_word[cur as usize] as usize;
            let next = self.edges[cur as usize];
            let wm = self.words[wid];
            let exc_len = wm.exc_len as usize;
            let remaining = n - emitted_raw;
            let full_step = exc_len + 1;

            if full_step <= remaining && exc_len >= min_exc {
                // Check fast-path: no internal quad in excursion and no boundary quad trigger.
                let fast_ok = !wm.has_quad
                    && run_len < 4
                    && (run_len == 0 || wm.first_byte != run_byte || (run_len + wm.prefix_run) < 4);
                if fast_ok {
                    // Flush any accumulated literal island first.
                    if !self.lit_buf.is_empty() {
                        flush_lit(
                            &mut self.lit_buf,
                            &mut self.prog.stream,
                            &mut self.prog.lit_bytes,
                        );
                    }
                    let dict_id = if wm.dict_id != u32::MAX {
                        wm.dict_id as usize
                    } else {
                        let id = self.prog.dict_meta.len();
                        let off = self.prog.dict_pool.len() as u64;
                        let s = wm.off as usize;
                        self.prog
                            .dict_pool
                            .extend_from_slice(&self.word_pool[s..s + exc_len]);
                        self.prog.dict_meta.push(off | ((exc_len as u64) << 32));
                        self.words[wid].dict_id = id as u32;
                        id
                    };
                    push_exc_op(&mut self.prog.stream, dict_id);
                    self.prog.exc_refs += 1;
                    run_byte = wm.last_byte;
                    run_len = wm.suffix_run;
                    emitted_raw += exc_len;
                    // Now process the trailing thin byte.
                    push_rle1_byte(
                        wm.thin_byte,
                        &mut run_byte,
                        &mut run_len,
                        &mut self.lit_buf,
                        &mut self.prog.stream,
                        &mut self.prog.lit_bytes,
                        &mut self.prog.stop_count,
                        &mut growth,
                        &mut peak,
                        n,
                    );
                    emitted_raw += 1;
                    cur = next;
                    continue;
                }
            }

            // General / short-excursion / RLE1-active / final-truncated path:
            // feed excursion bytes + thin byte into literal island + exact RLE1 state machine.
            let take_exc = exc_len.min(remaining);
            let s = wm.off as usize;
            for idx in 0..take_exc {
                let b = self.word_pool[s + idx];
                push_rle1_byte(
                    b,
                    &mut run_byte,
                    &mut run_len,
                    &mut self.lit_buf,
                    &mut self.prog.stream,
                    &mut self.prog.lit_bytes,
                    &mut self.prog.stop_count,
                    &mut growth,
                    &mut peak,
                    n,
                );
            }
            emitted_raw += take_exc;
            if emitted_raw < n {
                push_rle1_byte(
                    wm.thin_byte,
                    &mut run_byte,
                    &mut run_len,
                    &mut self.lit_buf,
                    &mut self.prog.stream,
                    &mut self.prog.lit_bytes,
                    &mut self.prog.stop_count,
                    &mut growth,
                    &mut peak,
                    n,
                );
                emitted_raw += 1;
            }
            cur = next;
        }

        if run_len == 4 {
            return Err(ErrorKind::RunUnfinished);
        }
        if !self.lit_buf.is_empty() {
            flush_lit(
                &mut self.lit_buf,
                &mut self.prog.stream,
                &mut self.prog.lit_bytes,
            );
        }
        self.prog.stream.push(0xFF);
        self.prog.stream_len = self.prog.stream.len();
        self.prog.stream.extend_from_slice(&[0u8; 32]);
        self.prog.dict_pool.extend_from_slice(&[0u8; 32]);
        self.prog.out_len = (n as isize + growth) as usize;
        self.prog.peak = peak;
        let tc1 = if record_cpu { thread_cpu_ns() } else { 0 };
        tim.cycle_emit_ns = tc1.saturating_sub(tc0);
        Ok(tim)
    }

    /// Post-#3183 Stage 4 Direct-Emission Arm (`IB_run_direct`):
    /// Uses the identical paid run-exchange graph (`pass1 + tiles + trace + wire`),
    /// then emits directly into final post-RLE1 `out` during the retained-cycle walk
    /// using `WordMeta`'s `has_quad` fast path — eliminating both the intermediate
    /// bytecode stream and the second evaluation pass.
    pub fn decode_direct_from_runs(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        h: u32,
        min_exc: usize,
        out: &mut Vec<u8>,
        record_cpu: bool,
    ) -> Result<RunExchangeTimings, ErrorKind> {
        let (mark, mut tim) =
            self.build_graph_from_runs(records, n, orig_ptr, h, min_exc, record_cpu)?;
        let tc0 = if record_cpu { thread_cpu_ns() } else { 0 };

        out.clear();
        if out.capacity() < n + 64 {
            out.reserve(n + 64 - out.capacity());
        }
        let mut run_byte = 0u8;
        let mut run_len = 0u8;
        let mut emitted_raw = 0usize;
        let mut cur = mark;

        while emitted_raw < n {
            let wid = self.edge_word[cur as usize] as usize;
            let next = self.edges[cur as usize];
            let wm = self.words[wid];
            let exc_len = wm.exc_len as usize;
            let remaining = n - emitted_raw;
            let full_step = exc_len + 1;

            if full_step <= remaining && exc_len >= min_exc {
                let fast_ok = !wm.has_quad
                    && run_len < 4
                    && (run_len == 0 || wm.first_byte != run_byte || (run_len + wm.prefix_run) < 4);
                if fast_ok {
                    let s = wm.off as usize;
                    out.extend_from_slice(&self.word_pool[s..s + exc_len]);
                    run_byte = wm.last_byte;
                    run_len = wm.suffix_run;
                    emitted_raw += exc_len;
                    push_direct_rle1_byte(wm.thin_byte, &mut run_byte, &mut run_len, out);
                    emitted_raw += 1;
                    cur = next;
                    continue;
                }
            }

            let take_exc = exc_len.min(remaining);
            let s = wm.off as usize;
            for idx in 0..take_exc {
                let b = self.word_pool[s + idx];
                push_direct_rle1_byte(b, &mut run_byte, &mut run_len, out);
            }
            emitted_raw += take_exc;
            if emitted_raw < n {
                push_direct_rle1_byte(wm.thin_byte, &mut run_byte, &mut run_len, out);
                emitted_raw += 1;
            }
            cur = next;
        }
        if run_len == 4 {
            return Err(ErrorKind::RunUnfinished);
        }
        let tc1 = if record_cpu { thread_cpu_ns() } else { 0 };
        tim.cycle_emit_ns = tc1.saturating_sub(tc0);
        Ok(tim)
    }

    fn trace_interval(
        &mut self,
        mut x: u32,
        hi: u32,
        thin_byte: u8,
        k_rank: &mut u32,
        min_exc: usize,
    ) {
        while x < hi {
            let mut cur = x;
            let mut w = hi - x;
            self.trace_buf.clear();
            let dst = loop {
                let mut ti = self.dir[(cur as usize) / PAGE] as usize;
                while self.tiles[ti].end <= cur {
                    ti += 1;
                }
                let t = self.tiles[ti];
                let avail = t.end - cur;
                if avail < w {
                    w = avail;
                }
                if t.symbol == TERMINAL {
                    break cur.wrapping_add(t.delta);
                }
                self.trace_buf.push(t.symbol as u8);
                cur = cur.wrapping_add(t.delta);
            };
            // `trace_buf` holds the thick excursion in reverse text order; reverse into `word_pool`.
            let exc_len = self.trace_buf.len();
            let off = self.word_pool.len() as u32;
            for &b in self.trace_buf.iter().rev() {
                self.word_pool.push(b);
            }
            let (has_quad, first_byte, prefix_run, last_byte, suffix_run) = if exc_len >= min_exc {
                summarize_word_rle1(&self.word_pool[off as usize..off as usize + exc_len])
            } else {
                (false, 0, 0, 0, 0)
            };
            let word_id = self.words.len() as u32;
            self.words.push(WordMeta {
                off,
                exc_len: exc_len as u32,
                thin_byte,
                dict_id: u32::MAX,
                has_quad,
                first_byte,
                prefix_run,
                last_byte,
                suffix_run,
            });
            *k_rank += w;
            self.bands.push(Band {
                src_end: *k_rank,
                dst,
                word_id,
            });
            x += w;
        }
    }
}

#[inline]
fn summarize_word_rle1(w: &[u8]) -> (bool, u8, u8, u8, u8) {
    let first = w[0];
    let mut pre = 1usize;
    while pre < w.len() && pre < 4 && w[pre] == first {
        pre += 1;
    }
    let last = w[w.len() - 1];
    let mut suf = 1usize;
    while suf < w.len() && suf < 4 && w[w.len() - 1 - suf] == last {
        suf += 1;
    }
    let mut has_quad = false;
    let mut rb = w[0];
    let mut rl = 1usize;
    for &b in &w[1..] {
        if b == rb {
            rl += 1;
            if rl == 4 {
                has_quad = true;
                break;
            }
        } else {
            rb = b;
            rl = 1;
        }
    }
    (has_quad, first, pre as u8, last, suf as u8)
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn push_rle1_byte(
    b: u8,
    run_byte: &mut u8,
    run_len: &mut u8,
    lit_buf: &mut Vec<u8>,
    stream: &mut Vec<u8>,
    lit_bytes: &mut usize,
    stop_count: &mut usize,
    growth: &mut isize,
    peak: &mut usize,
    n: usize,
) {
    if *run_len == 4 {
        if !lit_buf.is_empty() {
            flush_lit(lit_buf, stream, lit_bytes);
        }
        stream.push(0xF0);
        stream.push(b);
        *stop_count += 1;
        *growth += b as isize - 1;
        let need = (n as isize + *growth) as usize + 32;
        if need > *peak {
            *peak = need;
        }
        *run_len = 0;
        return;
    }
    lit_buf.push(b);
    if *run_len > 0 && b == *run_byte {
        *run_len += 1;
    } else {
        *run_byte = b;
        *run_len = 1;
    }
}

#[inline(always)]
fn push_direct_rle1_byte(b: u8, run_byte: &mut u8, run_len: &mut u8, out: &mut Vec<u8>) {
    if *run_len == 4 {
        let cnt = b as usize;
        if cnt > 0 {
            out.resize(out.len() + cnt, *run_byte);
        }
        *run_len = 0;
        return;
    }
    out.push(b);
    if *run_len > 0 && b == *run_byte {
        *run_len += 1;
    } else {
        *run_byte = b;
        *run_len = 1;
    }
}

#[inline]
fn flush_lit(lit_buf: &mut Vec<u8>, stream: &mut Vec<u8>, lit_bytes: &mut usize) {
    let s = lit_buf.as_slice();
    let mut off = 0;
    while off < s.len() {
        let rem = s.len() - off;
        if rem <= 128 {
            stream.push((rem - 1) as u8);
            stream.extend_from_slice(&s[off..]);
            *lit_bytes += rem;
            off += rem;
        } else {
            let take = rem.min(u16::MAX as usize);
            stream.push(0xF1);
            stream.extend_from_slice(&(take as u16).to_le_bytes());
            stream.extend_from_slice(&s[off..off + take]);
            *lit_bytes += take;
            off += take;
        }
    }
    lit_buf.clear();
}

// ============================================================================
// Stage 2 Rescue: Branchless Zero-Indirection `IB_pair32`
// ============================================================================
// Packs each `(literal_island, wide_excursion)` pair into ONE 4-byte `u32`:
//   bits  0..6  : lit_len (0..=63 bytes, read linearly from `lit_stream`)
//   bits  6..13 : exc_len (0..=127 bytes, read from `dict_pool[exc_off..]`)
//   bits 13..32 : exc_off (0..524,287 byte offset in `dict_pool`, 512 KiB cap)
// Eliminates opcode switch, eliminates `dict_meta` indirection, and keeps
// sparse RLE1 count stops in a tiny sideband `(stop_op: u32, count: u8)`!

#[derive(Clone, Default)]
pub struct Pair32Program {
    pub dict_pool: Vec<u8>,
    pub lit_stream: Vec<u8>,
    pub ops: Vec<u32>,
    /// Sparse RLE1 stops: `(stop_before_op_idx, count_byte)` (5 B logical, 8 B struct)
    pub stops: Vec<(u32, u8)>,
    pub n: usize,
    pub out_len: usize,
    pub peak: usize,
    pub crc: u32,
    pub end: Option<u32>,
}

impl Pair32Program {
    pub fn logical_prog_bytes(&self) -> usize {
        self.dict_pool.len()
            + self.lit_stream.len()
            + 4 * self.ops.len()
            + 8 * self.stops.len()
            + 96
    }

    pub fn from_lap(l: &Lap, h: u32, min_exc: usize, crc: u32) -> Self {
        let mut dict_pool = Vec::new();
        let mut lit_stream = Vec::new();
        let mut ops = Vec::new();
        let mut stops = Vec::new();
        let mut dict_map = HashMap::<Vec<u8>, usize>::new();

        let cuts = classify_rle1_counts(&l.bytes);
        let mut cut_idx = 0usize;
        let mut raw_pos = 0usize;
        let mut growth = 0isize;
        let n = l.bytes.len();
        let mut peak = n + 64;

        // Pending literal slice waiting to pair with the next excursion (or flush before a stop).
        let mut pend_lit = 0usize;

        let flush_pend_lit = |pend_lit: &mut usize, ops: &mut Vec<u32>| {
            while *pend_lit > 0 {
                let take = (*pend_lit).min(63);
                ops.push(take as u32);
                *pend_lit -= take;
            }
        };

        let emit_exc_clean = |sub: &[u8],
                              pend_lit: &mut usize,
                              dict_pool: &mut Vec<u8>,
                              dict_map: &mut HashMap<Vec<u8>, usize>,
                              ops: &mut Vec<u32>| {
            let mut off = if let Some(&p) = dict_map.get(sub) {
                p
            } else {
                let p = dict_pool.len();
                dict_pool.extend_from_slice(sub);
                dict_map.insert(sub.to_vec(), p);
                p
            };
            let mut rem = sub.len();
            while *pend_lit > 63 {
                ops.push(63u32);
                *pend_lit -= 63;
            }
            while rem > 0 {
                let l_take = *pend_lit;
                *pend_lit = 0;
                let e_take = rem.min(127);
                assert!(off < (1 << 19), "dict_pool offset exceeded 512 KiB");
                ops.push((l_take as u32) | ((e_take as u32) << 6) | ((off as u32) << 13));
                off += e_take;
                rem -= e_take;
            }
        };

        l.pairs(h, min_exc, |x, y| {
            // Process literal island `x` (splitting at any RLE1 count sites)
            if !x.is_empty() {
                let end = raw_pos + x.len();
                let mut cur = 0usize;
                while cut_idx < cuts.len() && cuts[cut_idx] < end {
                    let cpos = cuts[cut_idx] - raw_pos;
                    if cpos > cur {
                        lit_stream.extend_from_slice(&x[cur..cpos]);
                        pend_lit += cpos - cur;
                    }
                    flush_pend_lit(&mut pend_lit, &mut ops);
                    let cnt = x[cpos];
                    stops.push((ops.len() as u32, cnt));
                    growth += cnt as isize - 1;
                    let need = (n as isize + growth) as usize + 64;
                    if need > peak {
                        peak = need;
                    }
                    cur = cpos + 1;
                    cut_idx += 1;
                }
                if cur < x.len() {
                    lit_stream.extend_from_slice(&x[cur..]);
                    pend_lit += x.len() - cur;
                }
                raw_pos = end;
            }
            // Process wide excursion `y` (splitting only if an RLE1 count falls inside `y`)
            if !y.is_empty() {
                let end = raw_pos + y.len();
                if cut_idx >= cuts.len() || cuts[cut_idx] >= end {
                    emit_exc_clean(y, &mut pend_lit, &mut dict_pool, &mut dict_map, &mut ops);
                } else {
                    let mut cur = 0usize;
                    while cut_idx < cuts.len() && cuts[cut_idx] < end {
                        let cpos = cuts[cut_idx] - raw_pos;
                        if cpos > cur {
                            let sub = &y[cur..cpos];
                            if sub.len() >= min_exc {
                                emit_exc_clean(
                                    sub,
                                    &mut pend_lit,
                                    &mut dict_pool,
                                    &mut dict_map,
                                    &mut ops,
                                );
                            } else {
                                lit_stream.extend_from_slice(sub);
                                pend_lit += sub.len();
                            }
                        }
                        flush_pend_lit(&mut pend_lit, &mut ops);
                        let cnt = y[cpos];
                        stops.push((ops.len() as u32, cnt));
                        growth += cnt as isize - 1;
                        let need = (n as isize + growth) as usize + 64;
                        if need > peak {
                            peak = need;
                        }
                        cur = cpos + 1;
                        cut_idx += 1;
                    }
                    if cur < y.len() {
                        let sub = &y[cur..];
                        if sub.len() >= min_exc {
                            emit_exc_clean(
                                sub,
                                &mut pend_lit,
                                &mut dict_pool,
                                &mut dict_map,
                                &mut ops,
                            );
                        } else {
                            lit_stream.extend_from_slice(sub);
                            pend_lit += sub.len();
                        }
                    }
                }
                raw_pos = end;
            }
        });
        assert_eq!(raw_pos, n);
        assert_eq!(cut_idx, cuts.len());
        flush_pend_lit(&mut pend_lit, &mut ops);
        lit_stream.extend_from_slice(&[0u8; 64]);
        dict_pool.extend_from_slice(&[0u8; 32]);
        let out_len = (n as isize + growth) as usize;
        Self {
            dict_pool,
            lit_stream,
            ops,
            stops,
            n,
            out_len,
            peak,
            crc,
            end: None,
        }
    }

    #[inline]
    pub fn eval_into(&self, out: &mut Vec<u8>, base: usize) {
        let need = base + self.peak;
        if out.len() < need {
            out.resize(need, 0);
        }
        let dst = out.as_mut_slice();
        let lit = self.lit_stream.as_slice();
        let dict = self.dict_pool.as_slice();
        let ops = self.ops.as_slice();

        let mut x = base;
        let mut lp = 0usize;
        let mut start = 0usize;
        for &(stop, cnt) in &self.stops {
            let stop = stop as usize;
            (x, lp) = burst_pair32(&ops[start..stop], lit, dict, dst, x, lp);
            let b = dst[x - 1];
            let c = cnt as usize;
            dst[x..x + c].fill(b);
            x += c;
            start = stop;
        }
        (x, _) = burst_pair32(&ops[start..], lit, dict, dst, x, lp);
        debug_assert_eq!(x - base, self.out_len);
        out.truncate(x);
    }

    /// Stage 4 Rescue (`IB_pair32_fast`): identical 201.47 MB format, replacing the 4-branch
    /// inner loop with a single-bitmask fast path (`l <= 31 && elen <= 31`).
    #[inline]
    pub fn eval_into_fast(&self, out: &mut Vec<u8>, base: usize) {
        let need = base + self.peak + 32;
        if out.len() < need {
            out.resize(need, 0);
        }
        let dst = out.as_mut_slice();
        let lit = self.lit_stream.as_slice();
        let dict = self.dict_pool.as_slice();
        let ops = self.ops.as_slice();

        let mut x = base;
        let mut lp = 0usize;
        let mut start = 0usize;
        for &(stop, cnt) in &self.stops {
            let stop = stop as usize;
            (x, lp) = burst_pair32_fast(&ops[start..stop], lit, dict, dst, x, lp);
            let b = dst[x - 1];
            let c = cnt as usize;
            dst[x..x + c].fill(b);
            x += c;
            start = stop;
        }
        (x, _) = burst_pair32_fast(&ops[start..], lit, dict, dst, x, lp);
        debug_assert_eq!(x - base, self.out_len);
        out.truncate(x);
    }
}

#[inline]
fn burst_pair32_fast(
    ops: &[u32],
    lit: &[u8],
    dict: &[u8],
    dst: &mut [u8],
    mut x: usize,
    mut lp: usize,
) -> (usize, usize) {
    // Bit 5 set => l >= 32; bits 11..13 set => elen >= 32.
    const OVERFLOW_MASK: u32 = (1 << 5) | (3 << 11);
    for &op in ops {
        let l = (op & 63) as usize;
        let elen = ((op >> 6) & 127) as usize;
        let off = (op >> 13) as usize;
        if (op & OVERFLOW_MASK) == 0 {
            dst[x..x + 32].copy_from_slice(&lit[lp..lp + 32]);
            x += l;
            lp += l;
            dst[x..x + 32].copy_from_slice(&dict[off..off + 32]);
            x += elen;
        } else {
            if l > 0 {
                dst[x..x + 32].copy_from_slice(&lit[lp..lp + 32]);
                if l > 32 {
                    dst[x + 32..x + 64].copy_from_slice(&lit[lp + 32..lp + 64]);
                }
                x += l;
                lp += l;
            }
            if elen > 0 {
                let mut poff = off;
                let end = x + elen;
                dst[x..x + 32].copy_from_slice(&dict[poff..poff + 32]);
                if elen > 32 {
                    x += 32;
                    poff += 32;
                    while x < end {
                        dst[x..x + 32].copy_from_slice(&dict[poff..poff + 32]);
                        x += 32;
                        poff += 32;
                    }
                }
                x = end;
            }
        }
    }
    (x, lp)
}

#[inline]
fn burst_pair32(
    ops: &[u32],
    lit: &[u8],
    dict: &[u8],
    dst: &mut [u8],
    mut x: usize,
    mut lp: usize,
) -> (usize, usize) {
    for &op in ops {
        let l = (op & 63) as usize;
        if l > 0 {
            dst[x..x + 32].copy_from_slice(&lit[lp..lp + 32]);
            if l > 32 {
                dst[x + 32..x + 64].copy_from_slice(&lit[lp + 32..lp + 64]);
            }
            x += l;
            lp += l;
        }
        let elen = ((op >> 6) & 127) as usize;
        if elen > 0 {
            let mut off = (op >> 13) as usize;
            let end = x + elen;
            dst[x..x + 32].copy_from_slice(&dict[off..off + 32]);
            if elen > 32 {
                x += 32;
                off += 32;
                while x < end {
                    dst[x..x + 32].copy_from_slice(&dict[off..off + 32]);
                    x += 32;
                    off += 32;
                }
            }
            x = end;
        }
    }
    (x, lp)
}

// ============================================================================
// Stage 4 Rescue: 255-Byte Excursion Pair32 (`IB_pair32_256`)
// ============================================================================
// Packs each `(literal_island, wide_excursion)` pair into ONE 4-byte `u32`:
//   bits  0..6  : lit_len (0..=63 bytes, read linearly from `lit_stream`)
//   bits  6..14 : exc_len (0..=255 bytes, read from `dict_pool[exc_off..]`)
//   bits 14..32 : exc_off (0..262,143 byte offset in `dict_pool`, 256 KiB cap;
//                          if a block's dict_pool ever reaches 256 KiB, excess
//                          excursions spill cleanly into `lit_stream` for 100% exactness.)

#[derive(Clone, Default)]
pub struct Pair32BigProgram {
    pub dict_pool: Vec<u8>,
    pub lit_stream: Vec<u8>,
    pub ops: Vec<u32>,
    pub stops: Vec<(u32, u8)>,
    pub n: usize,
    pub out_len: usize,
    pub peak: usize,
    pub crc: u32,
    pub end: Option<u32>,
    pub spilled_excursions: usize,
}

impl Pair32BigProgram {
    pub fn logical_prog_bytes(&self) -> usize {
        self.dict_pool.len()
            + self.lit_stream.len()
            + 4 * self.ops.len()
            + 8 * self.stops.len()
            + 96
    }

    pub fn from_lap(l: &Lap, h: u32, min_exc: usize, crc: u32) -> Self {
        const DICT_CAP: usize = 1 << 18; // 262,144 B
        let mut dict_pool = Vec::new();
        let mut lit_stream = Vec::new();
        let mut ops = Vec::new();
        let mut stops = Vec::new();
        let mut dict_map = HashMap::<Vec<u8>, usize>::new();
        let mut spilled_excursions = 0usize;

        let cuts = classify_rle1_counts(&l.bytes);
        let mut cut_idx = 0usize;
        let mut raw_pos = 0usize;
        let mut growth = 0isize;
        let n = l.bytes.len();
        let mut peak = n + 96;
        let mut pend_lit = 0usize;

        let flush_pend_lit = |pend_lit: &mut usize, ops: &mut Vec<u32>| {
            while *pend_lit > 0 {
                let take = (*pend_lit).min(63);
                ops.push(take as u32);
                *pend_lit -= take;
            }
        };

        let emit_exc_clean = |sub: &[u8],
                              pend_lit: &mut usize,
                              dict_pool: &mut Vec<u8>,
                              lit_stream: &mut Vec<u8>,
                              dict_map: &mut HashMap<Vec<u8>, usize>,
                              ops: &mut Vec<u32>,
                              spilled: &mut usize| {
            let off_opt = if let Some(&p) = dict_map.get(sub) {
                Some(p)
            } else if dict_pool.len() + sub.len() <= DICT_CAP {
                let p = dict_pool.len();
                dict_pool.extend_from_slice(sub);
                dict_map.insert(sub.to_vec(), p);
                Some(p)
            } else {
                None
            };
            let Some(mut off) = off_opt else {
                *spilled += 1;
                lit_stream.extend_from_slice(sub);
                *pend_lit += sub.len();
                return;
            };
            let mut rem = sub.len();
            while *pend_lit > 63 {
                ops.push(63u32);
                *pend_lit -= 63;
            }
            while rem > 0 {
                let l_take = *pend_lit;
                *pend_lit = 0;
                let e_take = rem.min(255);
                debug_assert!(off < DICT_CAP);
                ops.push((l_take as u32) | ((e_take as u32) << 6) | ((off as u32) << 14));
                off += e_take;
                rem -= e_take;
            }
        };

        l.pairs(h, min_exc, |x, y| {
            if !x.is_empty() {
                let end = raw_pos + x.len();
                let mut cur = 0usize;
                while cut_idx < cuts.len() && cuts[cut_idx] < end {
                    let cpos = cuts[cut_idx] - raw_pos;
                    if cpos > cur {
                        lit_stream.extend_from_slice(&x[cur..cpos]);
                        pend_lit += cpos - cur;
                    }
                    flush_pend_lit(&mut pend_lit, &mut ops);
                    let cnt = x[cpos];
                    stops.push((ops.len() as u32, cnt));
                    growth += cnt as isize - 1;
                    let need = (n as isize + growth) as usize + 96;
                    if need > peak {
                        peak = need;
                    }
                    cur = cpos + 1;
                    cut_idx += 1;
                }
                if cur < x.len() {
                    lit_stream.extend_from_slice(&x[cur..]);
                    pend_lit += x.len() - cur;
                }
                raw_pos = end;
            }
            if !y.is_empty() {
                let end = raw_pos + y.len();
                if cut_idx >= cuts.len() || cuts[cut_idx] >= end {
                    emit_exc_clean(
                        y,
                        &mut pend_lit,
                        &mut dict_pool,
                        &mut lit_stream,
                        &mut dict_map,
                        &mut ops,
                        &mut spilled_excursions,
                    );
                } else {
                    let mut cur = 0usize;
                    while cut_idx < cuts.len() && cuts[cut_idx] < end {
                        let cpos = cuts[cut_idx] - raw_pos;
                        if cpos > cur {
                            let sub = &y[cur..cpos];
                            if sub.len() >= min_exc {
                                emit_exc_clean(
                                    sub,
                                    &mut pend_lit,
                                    &mut dict_pool,
                                    &mut lit_stream,
                                    &mut dict_map,
                                    &mut ops,
                                    &mut spilled_excursions,
                                );
                            } else {
                                lit_stream.extend_from_slice(sub);
                                pend_lit += sub.len();
                            }
                        }
                        flush_pend_lit(&mut pend_lit, &mut ops);
                        let cnt = y[cpos];
                        stops.push((ops.len() as u32, cnt));
                        growth += cnt as isize - 1;
                        let need = (n as isize + growth) as usize + 96;
                        if need > peak {
                            peak = need;
                        }
                        cur = cpos + 1;
                        cut_idx += 1;
                    }
                    if cur < y.len() {
                        let sub = &y[cur..];
                        if sub.len() >= min_exc {
                            emit_exc_clean(
                                sub,
                                &mut pend_lit,
                                &mut dict_pool,
                                &mut lit_stream,
                                &mut dict_map,
                                &mut ops,
                                &mut spilled_excursions,
                            );
                        } else {
                            lit_stream.extend_from_slice(sub);
                            pend_lit += sub.len();
                        }
                    }
                }
                raw_pos = end;
            }
        });
        assert_eq!(raw_pos, n);
        assert_eq!(cut_idx, cuts.len());
        flush_pend_lit(&mut pend_lit, &mut ops);
        lit_stream.extend_from_slice(&[0u8; 64]);
        dict_pool.extend_from_slice(&[0u8; 32]);
        let out_len = (n as isize + growth) as usize;
        Self {
            dict_pool,
            lit_stream,
            ops,
            stops,
            n,
            out_len,
            peak,
            crc,
            end: None,
            spilled_excursions,
        }
    }

    #[inline]
    pub fn eval_into(&self, out: &mut Vec<u8>, base: usize) {
        let need = base + self.peak;
        if out.len() < need {
            out.resize(need, 0);
        }
        let dst = out.as_mut_slice();
        let lit = self.lit_stream.as_slice();
        let dict = self.dict_pool.as_slice();
        let ops = self.ops.as_slice();

        let mut x = base;
        let mut lp = 0usize;
        let mut start = 0usize;
        for &(stop, cnt) in &self.stops {
            let stop = stop as usize;
            (x, lp) = burst_pair32_256(&ops[start..stop], lit, dict, dst, x, lp);
            let b = dst[x - 1];
            let c = cnt as usize;
            dst[x..x + c].fill(b);
            x += c;
            start = stop;
        }
        (x, _) = burst_pair32_256(&ops[start..], lit, dict, dst, x, lp);
        debug_assert_eq!(x - base, self.out_len);
        out.truncate(x);
    }
}

#[inline]
fn burst_pair32_256(
    ops: &[u32],
    lit: &[u8],
    dict: &[u8],
    dst: &mut [u8],
    mut x: usize,
    mut lp: usize,
) -> (usize, usize) {
    // Bit 5 set => l >= 32; bits 11..14 set => elen >= 32.
    const OVERFLOW_MASK: u32 = (1 << 5) | (7 << 11);
    for &op in ops {
        let l = (op & 63) as usize;
        let elen = ((op >> 6) & 255) as usize;
        let off = (op >> 14) as usize;
        if (op & OVERFLOW_MASK) == 0 {
            dst[x..x + 32].copy_from_slice(&lit[lp..lp + 32]);
            x += l;
            lp += l;
            dst[x..x + 32].copy_from_slice(&dict[off..off + 32]);
            x += elen;
        } else {
            if l > 0 {
                dst[x..x + 32].copy_from_slice(&lit[lp..lp + 32]);
                if l > 32 {
                    dst[x + 32..x + 64].copy_from_slice(&lit[lp + 32..lp + 64]);
                }
                x += l;
                lp += l;
            }
            if elen > 0 {
                let mut poff = off;
                let end = x + elen;
                dst[x..x + 32].copy_from_slice(&dict[poff..poff + 32]);
                if elen > 32 {
                    x += 32;
                    poff += 32;
                    while x < end {
                        dst[x..x + 32].copy_from_slice(&dict[poff..poff + 32]);
                        x += 32;
                        poff += 32;
                    }
                }
                x = end;
            }
        }
    }
    (x, lp)
}

// ============================================================================
// Stage 2b Rescue: Zero-Branch Fused 32B Literal + 32B Excursion (`IB_fused32`)
// ============================================================================
// Every `u32` op performs TWO unconditional guarded 32-byte copies (ZERO branches!):
//   bits  0..6  : lit_len (0..=32 bytes from sequential `lit_stream`)
//   bits  6..12 : exc_len (0..=32 bytes from `dict_pool[exc_off..]`)
//   bits 12..32 : exc_off (0..1,048,575 byte offset in `dict_pool`)

#[derive(Clone, Default)]
pub struct Fused32Program {
    pub dict_pool: Vec<u8>,
    pub lit_stream: Vec<u8>,
    pub ops: Vec<u32>,
    pub stops: Vec<(u32, u8)>,
    pub n: usize,
    pub out_len: usize,
    pub peak: usize,
    pub crc: u32,
    pub end: Option<u32>,
}

impl Fused32Program {
    pub fn logical_prog_bytes(&self) -> usize {
        self.dict_pool.len()
            + self.lit_stream.len()
            + 4 * self.ops.len()
            + 8 * self.stops.len()
            + 96
    }

    pub fn from_lap(l: &Lap, h: u32, min_exc: usize, crc: u32) -> Self {
        let mut dict_pool = Vec::new();
        let mut lit_stream = Vec::new();
        let mut ops = Vec::new();
        let mut stops = Vec::new();
        let mut dict_map = HashMap::<Vec<u8>, usize>::new();

        let cuts = classify_rle1_counts(&l.bytes);
        let mut cut_idx = 0usize;
        let mut raw_pos = 0usize;
        let mut growth = 0isize;
        let n = l.bytes.len();
        let mut peak = n + 64;
        let mut pend_lit = 0usize;

        let flush_pend = |pend_lit: &mut usize, ops: &mut Vec<u32>| {
            while *pend_lit > 0 {
                let take = (*pend_lit).min(32);
                ops.push(take as u32);
                *pend_lit -= take;
            }
        };

        let emit_exc = |sub: &[u8],
                        pend_lit: &mut usize,
                        dict_pool: &mut Vec<u8>,
                        dict_map: &mut HashMap<Vec<u8>, usize>,
                        ops: &mut Vec<u32>| {
            let mut off = if let Some(&p) = dict_map.get(sub) {
                p
            } else {
                let p = dict_pool.len();
                dict_pool.extend_from_slice(sub);
                dict_map.insert(sub.to_vec(), p);
                p
            };
            let mut rem = sub.len();
            while *pend_lit > 32 {
                ops.push(32u32);
                *pend_lit -= 32;
            }
            while rem > 0 {
                let l_take = *pend_lit;
                *pend_lit = 0;
                let e_take = rem.min(32);
                assert!(off < (1 << 20), "dict_pool offset exceeded 1 MiB");
                ops.push((l_take as u32) | ((e_take as u32) << 6) | ((off as u32) << 12));
                off += e_take;
                rem -= e_take;
            }
        };

        l.pairs(h, min_exc, |x, y| {
            if !x.is_empty() {
                let end = raw_pos + x.len();
                let mut cur = 0usize;
                while cut_idx < cuts.len() && cuts[cut_idx] < end {
                    let cpos = cuts[cut_idx] - raw_pos;
                    if cpos > cur {
                        lit_stream.extend_from_slice(&x[cur..cpos]);
                        pend_lit += cpos - cur;
                    }
                    flush_pend(&mut pend_lit, &mut ops);
                    let cnt = x[cpos];
                    stops.push((ops.len() as u32, cnt));
                    growth += cnt as isize - 1;
                    let need = (n as isize + growth) as usize + 64;
                    if need > peak {
                        peak = need;
                    }
                    cur = cpos + 1;
                    cut_idx += 1;
                }
                if cur < x.len() {
                    lit_stream.extend_from_slice(&x[cur..]);
                    pend_lit += x.len() - cur;
                }
                raw_pos = end;
            }
            if !y.is_empty() {
                let end = raw_pos + y.len();
                if cut_idx >= cuts.len() || cuts[cut_idx] >= end {
                    emit_exc(y, &mut pend_lit, &mut dict_pool, &mut dict_map, &mut ops);
                } else {
                    let mut cur = 0usize;
                    while cut_idx < cuts.len() && cuts[cut_idx] < end {
                        let cpos = cuts[cut_idx] - raw_pos;
                        if cpos > cur {
                            let sub = &y[cur..cpos];
                            if sub.len() >= min_exc {
                                emit_exc(
                                    sub,
                                    &mut pend_lit,
                                    &mut dict_pool,
                                    &mut dict_map,
                                    &mut ops,
                                );
                            } else {
                                lit_stream.extend_from_slice(sub);
                                pend_lit += sub.len();
                            }
                        }
                        flush_pend(&mut pend_lit, &mut ops);
                        let cnt = y[cpos];
                        stops.push((ops.len() as u32, cnt));
                        growth += cnt as isize - 1;
                        let need = (n as isize + growth) as usize + 64;
                        if need > peak {
                            peak = need;
                        }
                        cur = cpos + 1;
                        cut_idx += 1;
                    }
                    if cur < y.len() {
                        let sub = &y[cur..];
                        if sub.len() >= min_exc {
                            emit_exc(sub, &mut pend_lit, &mut dict_pool, &mut dict_map, &mut ops);
                        } else {
                            lit_stream.extend_from_slice(sub);
                            pend_lit += sub.len();
                        }
                    }
                }
                raw_pos = end;
            }
        });
        assert_eq!(raw_pos, n);
        assert_eq!(cut_idx, cuts.len());
        flush_pend(&mut pend_lit, &mut ops);
        lit_stream.extend_from_slice(&[0u8; 32]);
        dict_pool.extend_from_slice(&[0u8; 32]);
        let out_len = (n as isize + growth) as usize;
        Self {
            dict_pool,
            lit_stream,
            ops,
            stops,
            n,
            out_len,
            peak,
            crc,
            end: None,
        }
    }

    #[inline]
    pub fn eval_into(&self, out: &mut Vec<u8>, base: usize) {
        let need = base + self.peak;
        if out.len() < need {
            out.resize(need, 0);
        }
        let dst = out.as_mut_slice();
        let lit = self.lit_stream.as_slice();
        let dict = self.dict_pool.as_slice();
        let ops = self.ops.as_slice();

        let mut x = base;
        let mut lp = 0usize;
        let mut start = 0usize;
        for &(stop, cnt) in &self.stops {
            let stop = stop as usize;
            (x, lp) = burst_fused32(&ops[start..stop], lit, dict, dst, x, lp);
            let b = dst[x - 1];
            let c = cnt as usize;
            dst[x..x + c].fill(b);
            x += c;
            start = stop;
        }
        (x, _) = burst_fused32(&ops[start..], lit, dict, dst, x, lp);
        debug_assert_eq!(x - base, self.out_len);
        out.truncate(x);
    }
}

#[inline]
fn burst_fused32(
    ops: &[u32],
    lit: &[u8],
    dict: &[u8],
    dst: &mut [u8],
    mut x: usize,
    mut lp: usize,
) -> (usize, usize) {
    for &op in ops {
        let l = (op & 63) as usize;
        dst[x..x + 32].copy_from_slice(&lit[lp..lp + 32]);
        x += l;
        lp += l;
        let e = ((op >> 6) & 63) as usize;
        let p = (op >> 12) as usize;
        dst[x..x + 32].copy_from_slice(&dict[p..p + 32]);
        x += e;
    }
    (x, lp)
}
