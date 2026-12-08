#![forbid(unsafe_code)]
//! Mechanism 2 (`zero-rle2-branch-u128-mtf-compose`, V2 rescue): `#![forbid(unsafe_code)]`
//! zero-RLE2-branch MTF + maximal-run consumer for [`crate::rle2_huff::TokenSink`].
//!
//! V2 rescue fixes Stage 1's two Callgrind-diagnosed obstructions:
//! 1. Replaces `u128` (which LLVM lowered to scalar 64-bit GPR-pair shifts + branches: `74.3M Ir`
//!    on `keyed_r13`, `113.4M Ir` on `text`) with a native single-register 64-bit `f0: u64`
//!    (indices `0..8`) + `f1: u64` (indices `8..16`) backed by `[u64; 32]` (all 256 bytes).
//! 2. Replaces `flat.copy_within(0..k, 1)` (which called glibc `memmove-vec-unaligned-erms`
//!    causing `135.7M Ir` and `4.30M Bcm` on `records`) with an inline 64-bit word-shift loop
//!    over `[u64; 32]` (zero external `memmove` calls).
//! 3. Marks each specialized consumer `#[inline(never)]` to eliminate Stage 1's `3,293-insn /
//!    465-rsp` `flush_tokens` register-pressure blow-up while preserving Stage 1's `-38.8%` `text`
//!    `Bcm` breakthrough via branchless 8-byte run-splat (`[c; 8]`).

use crate::rle2_huff::{TokenSink, RUN_BIG};
use denser_anchor_quadspell_cycle_pool::open_core::{OpenConfig, StreamParts, StreamPass};
use denser_anchor_quadspell_cycle_pool::stream_open::{StreamFinished, StreamMode, PROBE_ROWS};
use mibz2::ErrorKind;

const LO_MASK8: [u64; 8] = [
    0x0000_0000_0000_0000,
    0x0000_0000_0000_00FF,
    0x0000_0000_0000_FFFF,
    0x0000_0000_00FF_FFFF,
    0x0000_0000_FFFF_FFFF,
    0x0000_00FF_FFFF_FFFF,
    0x0000_FFFF_FFFF_FFFF,
    0x00FF_FFFF_FFFF_FFFF,
];

const HI_MASK8: [u64; 8] = [
    0xFFFF_FFFF_FFFF_FF00,
    0xFFFF_FFFF_FFFF_0000,
    0xFFFF_FFFF_FF00_0000,
    0xFFFF_FFFF_0000_0000,
    0xFFFF_FF00_0000_0000,
    0xFFFF_0000_0000_0000,
    0xFF00_0000_0000_0000,
    0x0000_0000_0000_0000,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MtfStrategy {
    /// Ablation A1: inline `[u64; 32]` word-shift MTF + scalar fill (no register-pinned `f0`
    /// fast path or branchless 8B run-splat).
    FlatOnly,
    /// Full M2 V2: native 64-bit register-pinned `f0: u64` (`0..8`) + `f1: u64` (`8..16`) +
    /// zero-`memmove` `[u64; 32]` word-shift + branchless 8-byte run-splat on Non-Open `has_runs`.
    U128Adaptive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenEmitMode {
    BufferedBatch,
    DirectStream,
}

/// Unified `[u64; 32]` (256-byte) MTF list where `w[0]` is bytes `0..8` and `w[1]` is `8..16`.
/// Zero external `memmove` calls; `w[0]` hoists cleanly into a single x86-64 GPR in hot loops.
#[derive(Clone, Default)]
struct WordMtf {
    w: [u64; 32],
}

impl WordMtf {
    #[inline]
    fn init(&mut self, seq_to_unseq: &[u8; 256]) {
        for i in 0..32 {
            let off = i * 8;
            self.w[i] = u64::from_le_bytes(seq_to_unseq[off..off + 8].try_into().unwrap());
        }
    }

    #[inline(always)]
    fn front_byte(&self) -> u8 {
        self.w[0] as u8
    }

    /// Inline 64-bit word-shift for `k >= 8` (`w[0]` already passed in register `f0`).
    #[cold]
    #[inline(never)]
    fn mtf_ge8(&mut self, f0: u64, k: usize) -> (u8, u64) {
        let word_idx = k >> 3;
        let lane = k & 7;
        let target = self.w[word_idx];
        let b = (target >> (lane << 3)) as u8;
        if word_idx == 1 {
            let carry0 = f0 >> 56;
            let new_f0 = (f0 << 8) | (b as u64);
            self.w[0] = new_f0;
            self.w[1] = carry0 | ((target & LO_MASK8[lane]) << 8) | (target & HI_MASK8[lane]);
            return (b, new_f0);
        }
        let mut carry = f0 >> 56;
        let new_f0 = (f0 << 8) | (b as u64);
        self.w[0] = new_f0;
        for slot in &mut self.w[1..word_idx] {
            let cur = *slot;
            *slot = (cur << 8) | carry;
            carry = cur >> 56;
        }
        self.w[word_idx] = carry | ((target & LO_MASK8[lane]) << 8) | (target & HI_MASK8[lane]);
        (b, new_f0)
    }

    /// Flat word-shift MTF for high-entropy (`records`/`random`) blocks: zero `memmove`, inline
    /// 64-bit shifts directly over `self.w[0..=word_idx]`.
    #[inline(always)]
    fn mtf_flat_word(&mut self, idx: u8) -> u8 {
        let k = idx as usize;
        let word_idx = k >> 3;
        let lane = k & 7;
        let target = self.w[word_idx];
        let b = (target >> (lane << 3)) as u8;
        if word_idx == 0 {
            self.w[0] = (b as u64) | ((target & LO_MASK8[lane]) << 8) | (target & HI_MASK8[lane]);
            return b;
        }
        let mut carry = b as u64;
        for slot in &mut self.w[..word_idx] {
            let cur = *slot;
            *slot = (cur << 8) | carry;
            carry = cur >> 56;
        }
        self.w[word_idx] = carry | ((target & LO_MASK8[lane]) << 8) | (target & HI_MASK8[lane]);
        b
    }
}

#[inline(always)]
fn step_f0(f0: u64, k: usize) -> (u8, u64) {
    let b = (f0 >> (k << 3)) as u8;
    let nf0 = (b as u64) | ((f0 & LO_MASK8[k]) << 8) | (f0 & HI_MASK8[k]);
    (b, nf0)
}

pub struct Rle2MtfScratch {
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub maximal: Vec<u32>,
    pub total_rows: usize,
    pub cap127_recs: usize,
    mtf: WordMtf,
    use_flat_col: bool,
    probed_hi: bool,
}

impl Default for Rle2MtfScratch {
    fn default() -> Self {
        Self {
            ll: Vec::new(),
            counts: [0u32; 256],
            maximal: Vec::new(),
            total_rows: 0,
            cap127_recs: 0,
            mtf: WordMtf::default(),
            use_flat_col: false,
            probed_hi: false,
        }
    }
}

impl Rle2MtfScratch {
    #[inline]
    pub fn reset_for_block(&mut self, seq_to_unseq: &[u8; 256], strategy: MtfStrategy) {
        self.counts = [0u32; 256];
        self.maximal.clear();
        self.total_rows = 0;
        self.cap127_recs = 0;
        self.probed_hi = false;
        self.mtf.init(seq_to_unseq);
        self.use_flat_col = strategy == MtfStrategy::FlatOnly;
    }

    #[inline]
    fn ensure_ll_len(&mut self, max_len: usize) {
        let need = max_len + 16;
        if self.ll.len() < need {
            self.ll.resize(need, 0);
        }
    }
}

pub struct Rle2OpenSink<'a> {
    pub scratch: &'a mut Rle2MtfScratch,
    parts: Option<StreamParts<'a>>,
    pass: Option<StreamPass<'a>>,
    cfg: OpenConfig,
    strategy: MtfStrategy,
    emit_mode: OpenEmitMode,
    orig_ptr: u32,
    max_len: usize,
    injective: bool,
    pub mode: StreamMode,
    pub bailed_early: bool,
    pub started_column: bool,
    force_column: bool,
    prefix_rows: usize,
}

impl<'a> Rle2OpenSink<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        scratch: &'a mut Rle2MtfScratch,
        parts: Option<StreamParts<'a>>,
        orig_ptr: u32,
        cfg: OpenConfig,
        strategy: MtfStrategy,
        emit_mode: OpenEmitMode,
        force_column: bool,
    ) -> Self {
        Self {
            scratch,
            parts,
            pass: None,
            cfg,
            strategy,
            emit_mode,
            orig_ptr,
            max_len: 0,
            injective: true,
            mode: if force_column {
                StreamMode::ColumnDirect
            } else {
                StreamMode::ProbePrefix
            },
            bailed_early: false,
            started_column: force_column,
            force_column,
            prefix_rows: 0,
        }
    }

    pub fn finish(mut self) -> StreamFinished {
        if let Some(pass) = self.pass.take() {
            StreamFinished::OpenPassDone(pass.finish())
        } else if self.mode == StreamMode::ColumnDirect {
            self.scratch.ll.truncate(self.scratch.total_rows);
            StreamFinished::ColumnReady
        } else {
            StreamFinished::MaxRunsReady
        }
    }

    #[inline(never)]
    fn promote_prefix_to_open_stream(&mut self) {
        let parts = self.parts.take().expect("StreamParts available once");
        let cap_strips = self.max_len / (self.cfg.limit as usize + 1) + 2;
        let mut pass = StreamPass::from_parts(
            parts,
            self.orig_ptr,
            self.max_len as u32,
            cap_strips,
            self.cfg,
        );
        let chunk_sz = if self.cfg.limit > 16 || self.cfg.slot8 {
            256
        } else {
            512
        };
        for sub in self.scratch.maximal.chunks(chunk_sz) {
            pass.push_batch(sub, self.injective, None);
        }
        self.scratch.maximal.clear();
        self.pass = Some(pass);
        self.mode = StreamMode::DirectOpenPass1;
    }

    #[inline(never)]
    fn bail_prefix_to_column(&mut self) {
        let max_len = self.max_len;
        self.scratch.ensure_ll_len(max_len);
        let mut pos = 0usize;
        let ll = &mut self.scratch.ll;
        let counts = &mut self.scratch.counts;
        for &pk in &self.scratch.maximal {
            let c = (pk >> 24) as u8;
            let w = (pk & 0x00FF_FFFF) as usize;
            counts[c as usize] += w as u32;
            ll[pos..pos + w].fill(c);
            pos += w;
        }
        debug_assert_eq!(pos, self.scratch.total_rows);
        self.scratch.maximal.clear();
        self.parts = None;
        self.mode = StreamMode::ColumnDirect;
        self.bailed_early = true;
    }

    #[inline(never)]
    fn flush_to_maximal_vec(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        has_runs: bool,
    ) -> Result<(), ErrorKind> {
        let n = lits.len();
        if n == 0 {
            return Ok(());
        }
        let max_len = self.max_len;
        let mut total_rows = self.scratch.total_rows;
        let mut cap127 = self.scratch.cap127_recs;
        let maximal = &mut self.scratch.maximal;
        maximal.reserve(n);
        let mtf = &mut self.scratch.mtf;

        if self.strategy == MtfStrategy::FlatOnly {
            let mut bi = 0usize;
            for i in 0..n {
                let idx = lits[i];
                let (c, w) = if idx != 0 {
                    let c = mtf.mtf_flat_word(idx);
                    let extra = if has_runs {
                        let r = runs[i];
                        if r != RUN_BIG {
                            r as u32
                        } else {
                            let v = big_runs[bi];
                            bi += 1;
                            v
                        }
                    } else {
                        0
                    };
                    (c, extra + 1)
                } else {
                    let r = runs[i];
                    let w = if r != RUN_BIG {
                        r as u32
                    } else {
                        let v = big_runs[bi];
                        bi += 1;
                        v
                    };
                    (mtf.front_byte(), w)
                };
                total_rows = total_rows.saturating_add(w as usize);
                if total_rows > max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
                cap127 += if w <= 127 {
                    1
                } else {
                    ((w - 1) / 127 + 1) as usize
                };
                maximal.push(((c as u32) << 24) | w);
            }
        } else if !has_runs {
            if total_rows + n > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            total_rows += n;
            cap127 += n;
            let mut f0 = mtf.w[0];
            for &idx in lits {
                let k = idx as usize;
                let c = if k < 8 {
                    let (b, nf0) = step_f0(f0, k);
                    f0 = nf0;
                    b
                } else {
                    let (b, nf0) = mtf.mtf_ge8(f0, k);
                    f0 = nf0;
                    b
                };
                maximal.push(((c as u32) << 24) | 1);
            }
            mtf.w[0] = f0;
        } else {
            let mut bi = 0usize;
            let mut f0 = mtf.w[0];
            for i in 0..n {
                let idx = lits[i];
                let r = runs[i];
                let (c, w) = if idx != 0 {
                    let k = idx as usize;
                    let c = if k < 8 {
                        let (b, nf0) = step_f0(f0, k);
                        f0 = nf0;
                        b
                    } else {
                        let (b, nf0) = mtf.mtf_ge8(f0, k);
                        f0 = nf0;
                        b
                    };
                    let extra = if r != RUN_BIG {
                        r as u32
                    } else {
                        let v = big_runs[bi];
                        bi += 1;
                        v
                    };
                    (c, extra + 1)
                } else {
                    let w = if r != RUN_BIG {
                        r as u32
                    } else {
                        let v = big_runs[bi];
                        bi += 1;
                        v
                    };
                    (f0 as u8, w)
                };
                total_rows = total_rows.saturating_add(w as usize);
                if total_rows > max_len {
                    mtf.w[0] = f0;
                    return Err(ErrorKind::BlockTooLong);
                }
                cap127 += if w <= 127 {
                    1
                } else {
                    ((w - 1) / 127 + 1) as usize
                };
                maximal.push(((c as u32) << 24) | w);
            }
            mtf.w[0] = f0;
        }

        self.scratch.total_rows = total_rows;
        self.scratch.cap127_recs = cap127;
        Ok(())
    }

    #[inline(never)]
    fn flush_direct_open_pass1(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        has_runs: bool,
    ) -> Result<(), ErrorKind> {
        let n = lits.len();
        if n == 0 {
            return Ok(());
        }
        if self.emit_mode == OpenEmitMode::BufferedBatch {
            self.scratch.maximal.clear();
            self.flush_to_maximal_vec(lits, runs, big_runs, has_runs)?;
            let pass = self.pass.as_mut().unwrap();
            let chunk_sz = if self.cfg.limit > 16 || self.cfg.slot8 {
                256
            } else {
                512
            };
            for sub in self.scratch.maximal.chunks(chunk_sz) {
                pass.push_batch(sub, self.injective, None);
            }
            self.scratch.maximal.clear();
            return Ok(());
        }

        let max_len = self.max_len;
        let mut total_rows = self.scratch.total_rows;
        let mut cap127 = self.scratch.cap127_recs;
        let injective = self.injective;
        let pass = self.pass.as_mut().unwrap();
        let mtf = &mut self.scratch.mtf;
        let mut f0 = mtf.w[0];
        let mut batch = [0u32; 512];
        let mut bi = 0usize;
        let mut off = 0usize;

        while off < n {
            let take = (n - off).min(512);
            if !has_runs {
                if total_rows + take > max_len {
                    mtf.w[0] = f0;
                    return Err(ErrorKind::BlockTooLong);
                }
                total_rows += take;
                cap127 += take;
                let sub_lits = &lits[off..off + take];
                for j in 0..take {
                    let k = sub_lits[j] as usize;
                    let c = if k < 8 {
                        let (b, nf0) = step_f0(f0, k);
                        f0 = nf0;
                        b
                    } else {
                        let (b, nf0) = mtf.mtf_ge8(f0, k);
                        f0 = nf0;
                        b
                    };
                    batch[j] = ((c as u32) << 24) | 1;
                }
            } else {
                let sub_lits = &lits[off..off + take];
                let sub_runs = &runs[off..off + take];
                for j in 0..take {
                    let idx = sub_lits[j];
                    let r = sub_runs[j];
                    let (c, w) = if idx != 0 {
                        let k = idx as usize;
                        let c = if k < 8 {
                            let (b, nf0) = step_f0(f0, k);
                            f0 = nf0;
                            b
                        } else {
                            let (b, nf0) = mtf.mtf_ge8(f0, k);
                            f0 = nf0;
                            b
                        };
                        let extra = if r != RUN_BIG {
                            r as u32
                        } else {
                            let v = big_runs[bi];
                            bi += 1;
                            v
                        };
                        (c, extra + 1)
                    } else {
                        let w = if r != RUN_BIG {
                            r as u32
                        } else {
                            let v = big_runs[bi];
                            bi += 1;
                            v
                        };
                        (f0 as u8, w)
                    };
                    total_rows = total_rows.saturating_add(w as usize);
                    if total_rows > max_len {
                        mtf.w[0] = f0;
                        return Err(ErrorKind::BlockTooLong);
                    }
                    cap127 += if w <= 127 {
                        1
                    } else {
                        ((w - 1) / 127 + 1) as usize
                    };
                    batch[j] = ((c as u32) << 24) | w;
                }
            }
            pass.push_batch(&batch[..take], injective, None);
            off += take;
        }
        mtf.w[0] = f0;
        self.scratch.total_rows = total_rows;
        self.scratch.cap127_recs = cap127;
        Ok(())
    }

    #[inline(never)]
    fn flush_column_pure_lit(&mut self, lits: &[u8]) -> Result<(), ErrorKind> {
        let n = lits.len();
        let max_len = self.max_len;
        let mut pos = self.scratch.total_rows;
        if pos + n > max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let ll = &mut self.scratch.ll;
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;

        if self.scratch.use_flat_col {
            for &idx in lits {
                let c = mtf.mtf_flat_word(idx);
                ll[pos] = c;
                counts[c as usize] += 1;
                pos += 1;
            }
        } else {
            let mut f0 = mtf.w[0];
            for &idx in lits {
                let k = idx as usize;
                let c = if k < 8 {
                    let (b, nf0) = step_f0(f0, k);
                    f0 = nf0;
                    b
                } else {
                    let (b, nf0) = mtf.mtf_ge8(f0, k);
                    f0 = nf0;
                    b
                };
                ll[pos] = c;
                counts[c as usize] += 1;
                pos += 1;
            }
            mtf.w[0] = f0;
        }
        self.scratch.total_rows = pos;
        Ok(())
    }

    #[inline(never)]
    fn flush_column_has_runs(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
    ) -> Result<(), ErrorKind> {
        let n = lits.len();
        let max_len = self.max_len;
        let mut pos = self.scratch.total_rows;
        let ll = &mut self.scratch.ll;
        let counts = &mut self.scratch.counts;
        let mtf = &mut self.scratch.mtf;
        let mut bi = 0usize;

        if self.strategy == MtfStrategy::FlatOnly {
            for i in 0..n {
                let idx = lits[i];
                let r = runs[i];
                let (c, w) = if idx != 0 {
                    let c = mtf.mtf_flat_word(idx);
                    let extra = if r != RUN_BIG {
                        r as usize
                    } else {
                        let v = big_runs[bi] as usize;
                        bi += 1;
                        v
                    };
                    (c, extra + 1)
                } else {
                    let w = if r != RUN_BIG {
                        r as usize
                    } else {
                        let v = big_runs[bi] as usize;
                        bi += 1;
                        v
                    };
                    (mtf.front_byte(), w)
                };
                if pos.saturating_add(w) > max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
                counts[c as usize] += w as u32;
                if w == 1 {
                    ll[pos] = c;
                } else {
                    ll[pos..pos + w].fill(c);
                }
                pos += w;
            }
        } else if self.scratch.use_flat_col {
            for i in 0..n {
                let idx = lits[i];
                let r = runs[i];
                let (c, w) = if idx != 0 {
                    let c = mtf.mtf_flat_word(idx);
                    let extra = if r != RUN_BIG {
                        r as usize
                    } else {
                        let v = big_runs[bi] as usize;
                        bi += 1;
                        v
                    };
                    (c, extra + 1)
                } else {
                    let w = if r != RUN_BIG {
                        r as usize
                    } else {
                        let v = big_runs[bi] as usize;
                        bi += 1;
                        v
                    };
                    (mtf.front_byte(), w)
                };
                if pos.saturating_add(w) > max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
                counts[c as usize] += w as u32;
                if w <= 8 {
                    ll[pos..pos + 8].copy_from_slice(&[c; 8]);
                } else {
                    ll[pos..pos + w].fill(c);
                }
                pos += w;
            }
        } else {
            let mut f0 = mtf.w[0];
            for i in 0..n {
                let idx = lits[i];
                let r = runs[i];
                let (c, w) = if idx != 0 {
                    let k = idx as usize;
                    let c = if k < 8 {
                        let (b, nf0) = step_f0(f0, k);
                        f0 = nf0;
                        b
                    } else {
                        let (b, nf0) = mtf.mtf_ge8(f0, k);
                        f0 = nf0;
                        b
                    };
                    let extra = if r != RUN_BIG {
                        r as usize
                    } else {
                        let v = big_runs[bi] as usize;
                        bi += 1;
                        v
                    };
                    (c, extra + 1)
                } else {
                    let w = if r != RUN_BIG {
                        r as usize
                    } else {
                        let v = big_runs[bi] as usize;
                        bi += 1;
                        v
                    };
                    (f0 as u8, w)
                };
                if pos.saturating_add(w) > max_len {
                    mtf.w[0] = f0;
                    return Err(ErrorKind::BlockTooLong);
                }
                counts[c as usize] += w as u32;
                if w <= 8 {
                    ll[pos..pos + 8].copy_from_slice(&[c; 8]);
                } else {
                    ll[pos..pos + w].fill(c);
                }
                pos += w;
            }
            mtf.w[0] = f0;
        }
        self.scratch.total_rows = pos;
        Ok(())
    }

    fn flush_column_direct(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        has_runs: bool,
    ) -> Result<(), ErrorKind> {
        let n = lits.len();
        if n == 0 {
            return Ok(());
        }
        self.scratch.ensure_ll_len(self.max_len);

        if self.strategy == MtfStrategy::U128Adaptive && !self.scratch.probed_hi {
            self.scratch.probed_hi = true;
            let sample = n.min(256);
            let mut hi8 = 0usize;
            for &idx in &lits[..sample] {
                if idx >= 8 {
                    hi8 += 1;
                }
            }
            if hi8 * 2 >= sample {
                self.scratch.use_flat_col = true;
            }
        }

        if !has_runs {
            self.flush_column_pure_lit(lits)
        } else {
            self.flush_column_has_runs(lits, runs, big_runs)
        }
    }
}

impl TokenSink for Rle2OpenSink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.scratch.reset_for_block(seq_to_unseq, self.strategy);
        self.max_len = max_len;
        self.prefix_rows = 0;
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
        if self.force_column
            || max_len > 900_000
            || self.parts.is_none()
            || 4 * est_syms > 3 * max_len
        {
            self.mode = StreamMode::ColumnDirect;
            self.started_column = true;
        } else {
            self.mode = StreamMode::ProbePrefix;
            self.started_column = false;
        }
    }

    fn flush_tokens(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        has_runs: bool,
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        match self.mode {
            StreamMode::ColumnDirect => self.flush_column_direct(lits, runs, big_runs, has_runs),
            StreamMode::DirectOpenPass1 => {
                self.flush_direct_open_pass1(lits, runs, big_runs, has_runs)
            }
            StreamMode::KeepMaxRuns => self.flush_to_maximal_vec(lits, runs, big_runs, has_runs),
            StreamMode::ProbePrefix => {
                self.flush_to_maximal_vec(lits, runs, big_runs, has_runs)?;
                self.prefix_rows = self.scratch.total_rows;
                if is_final {
                    self.mode = StreamMode::KeepMaxRuns;
                    return Ok(());
                }
                if self.prefix_rows >= PROBE_ROWS || self.scratch.maximal.len() >= 1024 {
                    let cap_recs = self.scratch.cap127_recs;
                    if cap_recs * 100 >= self.prefix_rows * 28 {
                        self.bail_prefix_to_column();
                    } else if cap_recs * 64 < self.prefix_rows {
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
