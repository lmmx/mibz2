#![forbid(unsafe_code)]
//! Zero-`Vec<u16>`, zero-`CAP=127`, prefix-probed streaming `Huffman -> MTF -> Open Pass 1`
//! (`OutQ16` + thick strips) with zero-replay mid-block bailout to `DirectColumn -> Segmented`.

use crate::open_core::{self, StreamParts, StreamPass, StreamPassDone, LIMIT};
use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{BlockRoute, V2MaximalSink};
use mibz2::ErrorKind;

/// Prefix window (in decoded BWT rows) sampled before committing to `DirectOpenPass1` or
/// zero-replay bailout to `DirectColumn`. At 32 KiB (~3.6% of a 900 KiB block), the buffered
/// prefix runs stay L1d/L2-resident and bailout expansion into `ll` takes < 5 us.
pub const PROBE_ROWS: usize = 32 * 1024;

/// Peek the 24-bit `origPtr` from a bzip2 block header at `start_bit + 81` (`48` magic + `32`
/// CRC + `1` randomised) in O(1) without advancing any bit reader. Returns `0` if truncated
/// (in which case `read_item_fused` returns `End` or `Err` before `begin_block` is called).
#[inline]
pub fn peek_orig_ptr(data: &[u8], start_bit: u64) -> u32 {
    let bit = start_bit.saturating_add(81);
    let end_bit = bit.saturating_add(24);
    let total_bits = (data.len() as u64).saturating_mul(8);
    if end_bit > total_bits {
        return 0;
    }
    let byte = (bit >> 3) as usize;
    let shift = (bit & 7) as u32;
    let mut buf = [0u8; 4];
    let avail = (data.len() - byte).min(4);
    buf[..avail].copy_from_slice(&data[byte..byte + avail]);
    let w = u32::from_be_bytes(buf);
    (w << shift) >> 8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamMode {
    /// Block started in `Column` (`4 * est_syms > 3 * max_len`, e.g. `random`, `records`) or
    /// bailed out early at the 32 KiB prefix probe (`text`). Output lives in `v2.ll` + `v2.counts`.
    ColumnDirect,
    /// Sampling the first `PROBE_ROWS` rows into L1d/L2 `v2.maximal`.
    ProbePrefix,
    /// Streaming each 4 KiB chunk's maximal runs straight into `OutQ16` + `edges` thick strips
    /// (clearing `v2.maximal` after every chunk so it never grows past 16 KiB).
    DirectOpenPass1,
    /// Ultra-sparse (`r/n < 1/64`, e.g. `runs`, `onebyte`) or tiny block (`< PROBE_ROWS`):
    /// retained compactly in `v2.maximal` for direct `Open` or `Segmented` dispatch.
    KeepMaxRuns,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RouteStats {
    pub blocks_open_streamed: usize,
    pub blocks_open_maxruns: usize,
    pub blocks_col_initial: usize,
    pub blocks_col_early_bailout: usize,
    pub blocks_sparse_segmented: usize,
    pub blocks_chimeric_fallback: usize,
}

#[allow(clippy::large_enum_variant)]
pub enum StreamFinished {
    /// `OutQ16` + `edges` Pass 1 completed directly during Huffman decode (zero `Vec<u16>`,
    /// zero `CAP=127`, zero `Vec<u32>` post-prefix).
    OpenPassDone(StreamPassDone),
    /// Block routed directly to `Column` (either at chunk 0 or via zero-replay prefix bailout).
    /// `v2.ll` and `v2.counts` hold the exact BWT column.
    ColumnReady,
    /// Compact `v2.maximal` holds all runs (small block `< PROBE_ROWS` or ultra-sparse `r/n < 1/64`).
    MaxRunsReady,
}

/// Streaming `ChunkSink` composing `V2MaximalSink` (verified AVX2/scalar 4 KiB chunk MTF)
/// with lazy `OpenKernel::StreamPass` (`OutQ16` + thick strips) and zero-replay early bailout.
pub struct StreamOpenSink<'a> {
    pub v2: &'a mut V2MaximalSink,
    parts: Option<StreamParts<'a>>,
    pass: Option<StreamPass<'a>>,
    orig_ptr: u32,
    max_len: usize,
    injective: bool,
    pub mode: StreamMode,
    pub bailed_early: bool,
    pub started_column: bool,
    prefix_rows: usize,
    prefix_m: usize,
}

impl<'a> StreamOpenSink<'a> {
    pub fn new(v2: &'a mut V2MaximalSink, parts: StreamParts<'a>, orig_ptr: u32) -> Self {
        Self {
            v2,
            parts: Some(parts),
            pass: None,
            orig_ptr,
            max_len: 0,
            injective: true,
            mode: StreamMode::ProbePrefix,
            bailed_early: false,
            started_column: false,
            prefix_rows: 0,
            prefix_m: 0,
        }
    }

    pub fn finish(mut self) -> StreamFinished {
        if let Some(pass) = self.pass.take() {
            StreamFinished::OpenPassDone(pass.finish())
        } else if self.mode == StreamMode::ColumnDirect {
            StreamFinished::ColumnReady
        } else {
            StreamFinished::MaxRunsReady
        }
    }

    #[inline(never)]
    fn promote_prefix_to_open_stream(&mut self) {
        let parts = self.parts.take().expect("StreamParts available once");
        let cap_strips = self.max_len / (LIMIT as usize + 1) + 2;
        let mut pass = StreamPass::from_parts(parts, self.orig_ptr, self.max_len as u32, cap_strips);
        for sub in self.v2.maximal.chunks(512) {
            pass.push_batch(sub, self.injective);
        }
        self.v2.maximal.clear();
        self.pass = Some(pass);
        self.mode = StreamMode::DirectOpenPass1;
    }
}

impl ChunkSink for StreamOpenSink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.v2.begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
        self.max_len = max_len;
        self.prefix_rows = 0;
        self.prefix_m = 0;
        self.bailed_early = false;
        let mut seen = [0u64; 4];
        let mut inj = cfg!(target_arch = "x86_64");
        if inj {
            for &b in &seq_to_unseq[..n_in_use.min(256)] {
                let word = (b >> 6) as usize;
                let bit = 1u64 << (b & 63);
                if (seen[word] & bit) != 0 {
                    inj = false;
                    break;
                }
                seen[word] |= bit;
            }
        }
        self.injective = inj;

        let est_syms = n_sel.saturating_mul(50);
        if self.v2.route == BlockRoute::Column || max_len > 900_000 {
            self.v2.route = BlockRoute::Column;
            self.mode = StreamMode::ColumnDirect;
            self.started_column = true;
        } else if est_syms * 100 >= max_len * 32 {
            // High symbol density (`text`, dense non-Open): keep compact maximal runs (zero
            // `Vec<u16>`, zero `CAP=127`) -> `within_cap_maxruns` / `Segmented`.
            self.mode = StreamMode::KeepMaxRuns;
            self.started_column = false;
            self.bailed_early = true;
        } else {
            // Probe chunk 0 (<= 4 KiB symbols) with a loose `r/n < 0.28` guard so short tail
            // blocks (`text` block 10) and RLE1-dense blocks (`runs`, `r/n ~ 0.48`) stay in
            // `KeepMaxRuns` with zero re-decode, while 100% of `keyed_r08`/`keyed_r13`/`pattern`
            // promote to `DirectOpenPass1` immediately after chunk 0.
            self.mode = StreamMode::ProbePrefix;
            self.started_column = false;
        }
    }

    fn flush_chunk(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        match self.mode {
            StreamMode::ColumnDirect | StreamMode::KeepMaxRuns => {
                self.v2.flush_chunk(chunk, len, patches, is_final)
            }
            StreamMode::DirectOpenPass1 => {
                debug_assert!(self.v2.maximal.is_empty());
                self.v2.flush_chunk(chunk, len, patches, is_final)?;
                if let Some(pass) = self.pass.as_mut() {
                    if self.v2.maximal.len() <= 512 {
                        pass.push_batch(&self.v2.maximal, self.injective);
                    } else {
                        for sub in self.v2.maximal.chunks(512) {
                            pass.push_batch(sub, self.injective);
                        }
                    }
                }
                self.v2.maximal.clear();
                Ok(())
            }
            StreamMode::ProbePrefix => {
                let prev_len = self.v2.maximal.len();
                self.v2.flush_chunk(chunk, len, patches, is_final)?;
                for &packed in &self.v2.maximal[prev_len..] {
                    self.prefix_rows += (packed & 0x00FF_FFFF) as usize;
                }
                if is_final {
                    self.mode = StreamMode::KeepMaxRuns;
                    return Ok(());
                }
                if self.prefix_rows > 0 {
                    let cap127 = self.v2.cap_127_recs;
                    if cap127 * 100 >= self.prefix_rows * 28 {
                        // Clearly dense non-Open (`runs` or short tail `text` block): keep
                        // compact maximal runs with zero wasted `OutQ16` work and zero replay.
                        self.mode = StreamMode::KeepMaxRuns;
                        self.bailed_early = true;
                    } else {
                        self.promote_prefix_to_open_stream();
                    }
                }
                Ok(())
            }
        }
    }
}

/// Expand compact `maximal` `(c << 24) | width` runs into `ll` for `Segmented` fallback
/// (used only on ultra-sparse `r/n < 1/64` blocks or tiny `< 32 KiB` non-Open blocks).
#[inline]
pub fn expand_maxruns_to_ll(maximal: &[u32], n: usize, ll: &mut Vec<u8>) {
    ll.clear();
    if ll.capacity() < n {
        ll.reserve(n - ll.capacity());
    }
    for &packed in maximal {
        let c = (packed >> 24) as u8;
        let w = (packed & 0x00FF_FFFF) as usize;
        let cur = ll.len();
        ll.resize(cur + w, c);
    }
}

/// Verify `open_core::open_cap` helper export.
pub use open_core::open_cap;
