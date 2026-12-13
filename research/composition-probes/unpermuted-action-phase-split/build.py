"""Build isolated stock, overlay, diag, and edge-test binaries outside repository `src/`."""

import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FT_REF = ROOT / "research" / "composition-probes" / "flat-spelling-tour-factorial"
BASE = ROOT / "target" / "unpermuted-action-flat" / "build"
BIN = ROOT / "target" / "unpermuted-action-flat" / "bin"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
]

RLE_STREAM_SNIPPET = r"""
/// Safe prefix-only AVX2 RLE1 loop: exposes the existing audited `unrle_avx2_2load` 62-byte
/// loop stopping at its proven clean boundary `i` (never inside a run or at a count byte).
///
/// # Safety
/// - CPU supports AVX2 and BMI1 (enforced by `Kernels::avx2`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
unsafe fn unrle_avx2_prefix(rle: &[u8], out: &mut Vec<u8>) -> usize {
    use std::arch::x86_64::*;
    let n = rle.len();
    out.reserve(n + 64);
    let p = rle.as_ptr();
    let mut out_ptr = out.as_mut_ptr();
    let mut out_cap = out.capacity();
    let mut out_len = out.len();
    let mut i = 0usize;
    const HEAD: usize = 384;
    macro_rules! room {
        ($need:expr, $at:expr) => {
            if out_cap - out_len < $need {
                let r = n - $at;
                if out_len + (r - r / 5) > out_cap {
                    let (np, nc) = grow_out(out, out_len, HEAD);
                    out_ptr = np;
                    out_cap = nc;
                } else {
                    out.set_len(out_len);
                    return $at;
                }
            }
        };
    }
    while i + 96 <= n {
        room!(HEAD, i);
        let v0 = _mm256_loadu_si256(p.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(p.add(i + 1) as *const __m256i);
        let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v0, v1)) as u32 as u64;
        let v2 = _mm256_loadu_si256(p.add(i + 32) as *const __m256i);
        let v3 = _mm256_loadu_si256(p.add(i + 33) as *const __m256i);
        let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v2, v3)) as u32 as u64;
        let m = m0 | (m1 << 32);
        let tri = m & (m >> 1) & (m >> 2);
        if tri == 0 {
            _mm256_storeu_si256(out_ptr.add(out_len) as *mut __m256i, v0);
            _mm256_storeu_si256(out_ptr.add(out_len + 32) as *mut __m256i, v2);
            out_len += 62;
            i += 62;
            continue;
        }
        let mut mask = tri;
        let mut cur = i;
        let mut next_i = i + 62;
        while mask != 0 {
            room!(HEAD, cur);
            let tz = mask.trailing_zeros() as usize;
            let j = i + tz;
            let lit = j - cur;
            if lit > 0 {
                let a = _mm256_loadu_si256(p.add(cur) as *const __m256i);
                _mm256_storeu_si256(out_ptr.add(out_len) as *mut __m256i, a);
                if lit > 32 {
                    let b = _mm256_loadu_si256(p.add(cur + 32) as *const __m256i);
                    _mm256_storeu_si256(out_ptr.add(out_len + 32) as *mut __m256i, b);
                }
                out_len += lit;
            }
            let c = *p.add(j);
            let extra = *p.add(j + 4);
            let run = 4 + extra as usize;
            avx2_fill_run(out_ptr.add(out_len), c, run);
            out_len += run;
            cur = j + 5;
            let skip = tz + 5;
            if skip >= 62 {
                next_i = cur;
                break;
            }
            mask &= !((1u64 << skip) - 1);
        }
        if cur < next_i {
            room!(64, cur);
            let lit = next_i - cur;
            let a = _mm256_loadu_si256(p.add(cur) as *const __m256i);
            _mm256_storeu_si256(out_ptr.add(out_len) as *mut __m256i, a);
            if lit > 32 {
                let b = _mm256_loadu_si256(p.add(cur + 32) as *const __m256i);
                _mm256_storeu_si256(out_ptr.add(out_len + 32) as *mut __m256i, b);
            }
            out_len += lit;
        }
        i = next_i;
    }
    out.set_len(out_len);
    i
}

/// Exact 5-state chunked RLE1 stream feeding arbitrary slice boundaries through 1-pass AVX2
/// `unrle_avx2_prefix` on clean interiors and exact scalar state carry on left/right seams.
pub(crate) struct RleStream {
    run_byte: u8,
    /// `0` = clean, `1..=3` = pending identical literal bytes, `4` = next byte is RLE1 repeat count
    run_len: u8,
}

impl RleStream {
    pub(crate) fn new() -> Self {
        Self {
            run_byte: 0,
            run_len: 0,
        }
    }

    pub(crate) fn feed(&mut self, slice: &[u8], out: &mut Vec<u8>, k: Kernels) {
        if slice.is_empty() {
            return;
        }
        let mut i = 0usize;
        // 1. Left seam resolution (at most 1..4 bytes until state is clean)
        while i < slice.len() && self.run_len != 0 {
            let b = slice[i];
            if self.run_len == 4 {
                out.resize(out.len() + usize::from(b), self.run_byte);
                self.run_len = 0;
                i += 1;
            } else if b == self.run_byte {
                out.push(b);
                self.run_len += 1;
                i += 1;
            } else {
                self.run_len = 0;
                break;
            }
        }
        // 2. Clean interior 1-pass AVX2 fast path
        #[cfg(target_arch = "x86_64")]
        if self.run_len == 0 && k.avx2 && slice.len() - i >= 96 {
            // SAFETY: `k.avx2` guarantees AVX2+BMI1; `self.run_len == 0` guarantees clean entry.
            i += unsafe { unrle_avx2_prefix(&slice[i..], out) };
        }
        #[cfg(not(target_arch = "x86_64"))]
        let _ = k;
        // 3. Exact 5-state scalar right tail (`< 96` bytes when AVX2 ran)
        while i < slice.len() {
            let b = slice[i];
            i += 1;
            if self.run_len == 4 {
                out.resize(out.len() + usize::from(b), self.run_byte);
                self.run_len = 0;
            } else if self.run_len > 0 && b == self.run_byte {
                out.push(b);
                self.run_len += 1;
            } else {
                out.push(b);
                self.run_byte = b;
                self.run_len = 1;
            }
        }
    }

    pub(crate) fn finish(self) -> Result<(), ErrorKind> {
        if self.run_len == 4 {
            Err(ErrorKind::RunUnfinished)
        } else {
            Ok(())
        }
    }
}
"""


def call(args):
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path, diag: bool) -> None:
    """Apply WB_Flat, WB_L, UPW_4, UPW_8, HYB, and reference FT overlay to scratch `src/`."""
    # 1. Copy new `#![forbid(unsafe_code)]` modules + PR #3072 reference FT files
    for name in ("config.rs", "wb_flat.rs", "wb_lanes.rs", "unpermuted_wave.rs"):
        shutil.copy(HERE / name, src / "open" / name)
    shutil.copy(FT_REF / "sentinel_tour.rs", src / "open" / "sentinel_tour.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(FT_REF / "flat_arena.rs", ep_dir / "flat_arena.rs")

    # 2. Append WbElim + FlatElim (for FT reference) to scratch endpoint.rs
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (FT_REF / "flat_induce.rs").read_text(encoding="utf-8")
        + "\n"
        + (HERE / "wb_induce.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 3. Append RleStream to scratch rle.rs (zero new unsafe)
    rle_rs = src / "rle.rs"
    rle_rs.write_text(rle_rs.read_text(encoding="utf-8") + "\n" + RLE_STREAM_SNIPPET, encoding="utf-8")

    # 4. Add default `invert_runs_direct_rle` to InverseBwt in scratch bwt.rs
    bwt_rs = src / "bwt.rs"
    swap(
        bwt_rs,
        """    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {""",
        """    fn invert_runs_direct_rle(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        stage: &mut Vec<u8>,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> Option<Result<u32, crate::ErrorKind>> {
        let _ = (r, n, orig_ptr, stage, out, k);
        None
    }

    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {""",
    )

    # 5. Hook `invert_runs_direct_rle` into `decode_block` and `decode_owned` in scratch lib.rs
    lib_rs = src / "lib.rs"
    swap(
        lib_rs,
        "        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);",
        """        if let Some(res) = s.inverse.invert_runs_direct_rle(&s.runs, n, b.orig_ptr, &mut s.ll, out, k) {
            let computed = res?;
            if computed != b.crc {
                return Err(ErrorKind::BlockCrc {
                    stored: b.crc,
                    computed,
                });
            }
            return Ok(computed);
        }
        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);""",
    )
    swap(
        lib_rs,
        "        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);",
        """        if open::config::uses_direct_rle() {
            out.clear();
            if let Some(res) = s.inverse.invert_runs_direct_rle(&s.runs, n, orig_ptr, &mut s.ll, &mut out, k) {
                let computed = res?;
                if computed != crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: crc,
                        computed,
                    });
                }
                return Ok(out);
            }
        }
        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);""",
    )
    lib_rs.write_text(
        lib_rs.read_text(encoding="utf-8")
        + """
#[doc(hidden)]
pub fn probe_configure(arm: u8, slab_bytes: usize, quantum: usize, m_cut: usize) {
    open::config::configure(arm, slab_bytes, quantum, m_cut);
    let is_ft = arm == open::config::ARM_FT;
    open::sentinel_tour::configure(is_ft, is_ft);
}
#[doc(hidden)]
pub fn probe_stats() -> [usize; 16] {
    open::config::stats()
}
#[doc(hidden)]
pub fn probe_census_and_diag() -> [u64; 26] {
    open::config::census_and_diag()
}
""",
        encoding="utf-8",
    )

    # 6. Parameterize lanes.rs with const FLAT_LONG: bool for reference FT fallback
    lanes = src / "open" / "lanes.rs"
    swap(lanes, "struct Walk<'a> {", "struct Walk<'a, const FLAT_LONG: bool> {")
    swap(lanes, "impl Walk<'_> {", "impl<const FLAT_LONG: bool> Walk<'_, FLAT_LONG> {")
    swap(
        lanes,
        """            if word.is_empty() {
                return;
            }
        }
    }""",
        """            if word.is_empty() {
                break;
            }
        }
        if FLAT_LONG && len == LONG {
            let o = usize::from(lane.off);
            lane.slab[o] = self.inline[code][8];
            let next_o = o + 1;
            lane.off = next_o as u16;
            if next_o == SLAB {
                self.flush_full_chunk(lane);
            }
        }
    }""",
    )
    swap(
        lanes,
        """                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {""",
        """                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    let extra = usize::from(FLAT_LONG);
                    if wlen + extra <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        if FLAT_LONG {
                            lanes[i].slab[o + wlen] = inline[code][8];
                        }
                        off[i] = o + wlen + extra;
                    } else {""",
    )
    swap(lanes, "pub(super) fn walk(", "pub(super) fn walk<const FLAT_LONG: bool>(")
    swap(lanes, "    let mut w = Walk {", "    let mut w = Walk::<FLAT_LONG> {")
    swap(
        lanes,
        "        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);",
        "        emit::<FLAT_LONG>(edges, &[], spelling, inline, lens, n, mark, bits, out);",
        expected=2,
    )

    # 7. Wire all 6 arms cleanly into scratch open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        """    lanes: lanes::Arena,
    tour: sentinel_tour::Arena,
    wb: wb_flat::ActionTable,
    wb_lanes: wb_lanes::WbLanesArena,
    upw: unpermuted_wave::UpwArena,
    arm_mode: u8,
    flat_failed: bool,""",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let cur_arm = config::arm();
        self.arm_mode = cur_arm;
        self.flat_failed = false;
        let use_ft = INDUCE && cur_arm == config::ARM_FT;
        let use_wb = INDUCE && cur_arm >= config::ARM_WB_L;
        config::record_open_entry(use_wb, m as usize);
        let need = if INDUCE {
            if use_ft {
                self.arena_words_flat(ns, m as usize)
            } else if use_wb {
                self.arena_words_wb(ns, m as usize)
            } else {
                self.arena_words(ns, m as usize)
            }
        } else {
            4 * ns
        };""",
    )
    swap(
        open_rs,
        """        self.bands.clear();
        self.spelling.clear();
        if INDUCE && n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }""",
        """        self.bands.clear();
        if !use_ft {
            self.spelling.clear();
            if INDUCE && n >= 65_536 {
                self.spelling.reserve_exact(48 * 1024);
            }
        }""",
    )
    induce_anchor = """        let mut cursors = if INDUCE {
            #[cfg(feature = "a6b-endpoint-redesign")]
            if use_redesign {
                self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
            #[cfg(not(feature = "a6b-endpoint-redesign"))]
            self.induced(ns, n, &thin, &mut stats)
        }"""
    induce_replacement = """        #[cfg(diag)]
        let t_induce = std::time::Instant::now();
        let mut cursors = if INDUCE {
            if use_ft {
                match self.induced_flat(ns, n, &thin, &mut stats) {
                    Some((c, _stop)) => c,
                    None => {
                        self.flat_failed = true;
                        config::record_wb_overflow();
                        return (stats, mark, 1);
                    }
                }
            } else if use_wb {
                match self.induced_wb(ns, n, &thin, &mut stats) {
                    Some(c) => c,
                    None => {
                        self.flat_failed = true;
                        config::record_wb_overflow();
                        return (stats, mark, 1);
                    }
                }
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
        }"""
    swap(open_rs, induce_anchor, induce_replacement)

    swap(
        open_rs,
        "        stats.bands = self.bands.len();",
        """        #[cfg(diag)]
        let induce_ns = t_induce.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t_wire = std::time::Instant::now();
        stats.bands = self.bands.len();""",
    )
    swap(
        open_rs,
        "        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;",
        """        let n_words = if use_wb { self.wb.total } else { self.lens.len() };
        let wide = n_words.saturating_sub(1) > (u32::MAX >> bits) as usize;""",
    )
    swap(
        open_rs,
        "        let xor = !lanes::fits(wide, self.lens.len(), m, bits);",
        "        let xor = !use_wb && !lanes::fits(wide, n_words, m, bits);",
    )
    swap(
        open_rs,
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        {
            let wire_ns = t_wire.elapsed().as_nanos() as u64;
            config::record_diag_stages(0, induce_ns, wire_ns, 0, 0);
        }
        let (ls_cap, s16_cap) = self.wb.scratch_caps();
        let act_b = if use_wb {
            self.wb.live_table_bytes()
        } else {
            self.inline16.len() * INLINE + self.lens.len()
        };
        config::record_capacities(
            self.spelling.capacity(),
            ls_cap,
            s16_cap,
            act_b,
            self.edges.capacity() * 4,
        );
        (stats, mark, bits)
    }""",
    )
    # Handle overflow fallback in `construct_capped`
    swap(
        open_rs,
        """        Some(self.finish::<INDUCE, QUEUE, { outq::CHUNK }, { outq::STRIDE }>(
            records, n, p, limit, f, ns, heads, out,
        ))""",
        """        let res = self.finish::<INDUCE, QUEUE, { outq::CHUNK }, { outq::STRIDE }>(
            records, n, p, limit, f, ns, heads, out,
        );
        if self.flat_failed {
            return None;
        }
        Some(res)""",
    )
    # Parameterize `walk_slices`, `emit`, `emit_bidirectional`, and `Kernel::walk`
    swap(
        open_rs,
        "    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {",
        """    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        #[cfg(diag)]
        let t_walk = std::time::Instant::now();
        if self.arm_mode == config::ARM_WB_L {
            if wb_lanes::fits(!self.extra.is_empty(), self.wb.total, m as u32, bits) {
                wb_lanes::walk(
                    &mut self.edges[..m],
                    &self.spelling,
                    &self.wb,
                    n,
                    mark,
                    bits,
                    &mut self.wb_lanes,
                    out,
                );
            } else {
                config::record_fallback();
                wb_lanes::emit_wb(
                    &self.edges[..m],
                    &self.extra,
                    &self.spelling,
                    &self.wb,
                    n,
                    mark,
                    bits,
                    out,
                );
            }
            #[cfg(diag)]
            config::record_diag_stages(0, 0, 0, t_walk.elapsed().as_nanos() as u64, 0);
            return;
        }
        let is_ft = self.arm_mode == config::ARM_FT;
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if is_ft {
            let ran = self.tour.try_walk::<true>(
                &mut self.edges[..m],
                use_lanes,
                mark,
                bits,
                &self.inline16,
                &self.lens,
                &self.spelling,
                n,
                out,
            );
            if ran {
                let st = sentinel_tour::stats();
                config::record_ft_tour(m, st[5]);
                #[cfg(diag)]
                config::record_diag_stages(0, 0, 0, t_walk.elapsed().as_nanos() as u64, 0);
                return;
            }
            if use_lanes {
                lanes::walk::<true>(
                    &mut self.edges[..m],
                    &self.spelling,
                    &self.inline16,
                    &self.lens,
                    n,
                    mark,
                    bits,
                    &mut self.lanes,
                    out,
                );
            } else {
                walk_slices::<true>(
                    self.predecessor,
                    &self.edges[..m],
                    &self.extra,
                    &self.spelling,
                    &self.inline16,
                    &self.lens,
                    n,
                    mark,
                    bits,
                    out,
                );
            }
            #[cfg(diag)]
            config::record_diag_stages(0, 0, 0, t_walk.elapsed().as_nanos() as u64, 0);
            return;
        }
        if use_lanes {
            lanes::walk::<false>(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices::<false>(
                self.predecessor,
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }
        #[cfg(diag)]
        config::record_diag_stages(0, 0, 0, t_walk.elapsed().as_nanos() as u64, 0);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_run_direct_rle(
        &mut self,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        stage: &mut Vec<u8>,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> Option<Result<u32, crate::ErrorKind>> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let (stats, mark, bits) = self.construct_capped::<true, true>(
            records,
            injective,
            n as u32,
            p,
            limit,
            cap,
            stage,
        )?;
        let m = stats.retained;
        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        if let Some(res) = unpermuted_wave::try_direct_rle(
            self.arm_mode,
            &mut self.upw,
            &mut self.edges[..m],
            eligible,
            mark,
            bits,
            &self.wb,
            &self.spelling,
            n,
            stage,
            out,
            k,
        ) {
            return Some(res);
        }
        // Clean fallback for tiny/periodic/wide/malformed blocks without re-constructing
        config::record_fallback();
        wb_lanes::emit_wb(
            &self.edges[..m],
            &self.extra,
            &self.spelling,
            &self.wb,
            n,
            mark,
            bits,
            stage,
        );
        let start = out.len();
        if let Err(err) = crate::rle::unrle(stage, out, k) {
            return Some(Err(err));
        }
        Some(Ok(crate::crc::crc32(&out[start..], k)))
    }

    #[allow(dead_code)]
    fn _unused_orig_walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {""",
    )
    swap(
        open_rs,
        """            lanes::walk(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices(""",
        """            lanes::walk::<false>(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices::<false>(""",
    )
    swap(open_rs, "fn walk_slices(", "fn walk_slices<const FLAT_LONG: bool>(")
    swap(
        open_rs,
        "emit_bidirectional(edges, spelling, inline16, lens, n, mark, before, bits, out);",
        "emit_bidirectional::<FLAT_LONG>(edges, spelling, inline16, lens, n, mark, before, bits, out);",
    )
    swap(
        open_rs,
        "emit(edges, extra, spelling, inline16, lens, n, mark, bits, out);",
        "emit::<FLAT_LONG>(edges, extra, spelling, inline16, lens, n, mark, bits, out);",
    )
    swap(open_rs, "fn emit(", "fn emit<const FLAT_LONG: bool>(")
    swap(
        open_rs,
        "fn emit_bidirectional(",
        "fn emit_bidirectional<const FLAT_LONG: bool>(",
    )
    swap(
        open_rs,
        """            let w = long_word(&inline16[code], spelling);
            let take = w.len().min(n - out.len());
            out.extend_from_slice(&w[..take]);""",
        """            let w = long_word(&inline16[code], spelling);
            let take = w.len().min(n - out.len());
            out.extend_from_slice(&w[..take]);
            if FLAT_LONG && out.len() < n {
                out.push(inline16[code][8]);
            }""",
        expected=2,
    )
    # Implement `invert_runs_direct_rle` on OpenCellsOf
    swap(
        open_rs,
        "    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {",
        """    fn invert_runs_direct_rle(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        stage: &mut Vec<u8>,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> Option<Result<u32, crate::ErrorKind>> {
        if !config::uses_direct_rle() {
            return None;
        }
        let recs = r.records();
        let cap = Self::cap(recs.len(), n, p)?;
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {
            return None;
        }
        self.open.try_run_direct_rle(
            recs,
            records_injective(recs),
            n,
            p,
            LIMIT,
            cap,
            stage,
            out,
            k,
        )
    }

    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {""",
    )
    swap(
        open_rs,
        "mod lanes;",
        "pub(crate) mod config;\nmod lanes;\npub(crate) mod sentinel_tour;\nmod unpermuted_wave;\nmod wb_flat;\nmod wb_lanes;",
    )

    if diag:
        # Hook exact per-thread schedstat on BzReader scanner/workers and pooled workers
        par = src / "parallel.rs"
        swap(
            par,
            "                let mut sc = Scanner::new(src);",
            "                let _t0 = crate::open::config::read_thread_schedstat();\n                let mut sc = Scanner::new(src);",
        )
        swap(
            par,
            "                let _ = work_tx;",
            "                crate::open::config::record_thread_exit(0, _t0);\n                let _ = work_tx;",
        )
        swap(
            par,
            "                    let mut scratch = Scratch::<I>::default();",
            "                    let _t0 = crate::open::config::read_thread_schedstat();\n                    let mut scratch = Scratch::<I>::default();",
        )
        swap(
            par,
            "                    let _ = ready_tx;",
            "                    crate::open::config::record_thread_exit(1, _t0);\n                    let _ = ready_tx;",
        )


def build_variant(name: str, overlay: bool, diag: bool) -> Path:
    vdir = BASE / name
    if vdir.exists():
        shutil.rmtree(vdir)
    vdir.mkdir(parents=True)
    shutil.copytree(ROOT / "src", vdir / "src")
    if overlay:
        patch_overlay(vdir / "src", diag=diag)
    rlib = vdir / f"libmibz2_{name}.rlib"
    flags = list(COMMON_FLAGS)
    if diag:
        flags += ["--cfg", "diag"]
    call(
        [
            "rustc",
            "--crate-name",
            "mibz2",
            "--crate-type",
            "rlib",
            *flags,
            str(vdir / "src" / "lib.rs"),
            "-o",
            str(rlib),
        ]
    )
    return rlib


def build_bin(name: str, src_rs: Path, rlib: Path, overlay: bool, diag: bool) -> Path:
    BIN.mkdir(parents=True, exist_ok=True)
    out = BIN / name
    flags = [
        "--edition=2021",
        "-Copt-level=3",
        "-Ccodegen-units=1",
        "-Clto=fat",
        "-Cdebuginfo=line-tables-only",
        "--cfg",
        'feature="pooled-division"',
    ]
    if overlay:
        flags += ["--cfg", "overlay"]
    if diag:
        flags += ["--cfg", "diag"]
    call(["rustc", *flags, "--extern", f"mibz2={rlib}", str(src_rs), "-o", str(out)])
    return out


def main() -> None:
    rlib_stock = build_variant("stock", overlay=False, diag=False)
    rlib_ov = build_variant("overlay", overlay=True, diag=False)
    rlib_diag = build_variant("diag", overlay=True, diag=True)

    build_bin("stock", HERE / "driver.rs", rlib_stock, overlay=False, diag=False)
    build_bin("overlay", HERE / "driver.rs", rlib_ov, overlay=True, diag=False)
    build_bin("diag", HERE / "driver.rs", rlib_diag, overlay=True, diag=True)
    build_bin("test_edge", HERE / "test_edge.rs", rlib_ov, overlay=True, diag=False)
    print("BUILD COMPLETE:", BIN)


if __name__ == "__main__":
    main()
