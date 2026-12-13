"""Build isolated stock, probe, diag, and edge-test binaries outside repository `src/`."""

import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "frontier-drain" / "build"
BIN = ROOT / "target" / "frontier-drain" / "bin"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
]


def call(args):
    """Run a subprocess command and raise on failure."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    """Replace an exact expected number of occurrences of `old` with `new` in `path`."""
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(
            f"{path}: expected {expected} match(es) for {old!r:.140}, found {n}"
        )
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path, diag: bool) -> None:
    """Apply the Frontier-Drain + Fused RLE1/CRC + ActionFlat overlay to a scratch `src/` copy."""
    # 1. Copy new `#![forbid(unsafe_code)]` modules
    shutil.copy(HERE / "fused_rle_crc.rs", src / "open" / "fused_rle_crc.rs")
    shutil.copy(HERE / "frontier_tour.rs", src / "open" / "frontier_tour.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(HERE / "action_flat.rs", ep_dir / "action_flat.rs")

    # 2. Append FlatElim (RawFlat + ActionFlat) to endpoint.rs
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "action_flat_induce.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 3. Expose `find_runs_pub` in rle.rs (zero new unsafe code; reuses shipped AVX2 find_runs)
    rle_rs = src / "rle.rs"
    swap(
        rle_rs,
        "fn find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {",
        "pub(crate) fn find_runs_pub(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {\n"
        "    find_runs(rle, runs, k)\n"
        "}\n\n"
        "fn find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {",
    )

    # 4. Add default fused methods to `InverseBwt` trait in bwt.rs
    bwt_rs = src / "bwt.rs"
    swap(
        bwt_rs,
        "    fn reads_runs(&self) -> bool {\n        false\n    }",
        """    fn reads_runs(&self) -> bool {
        false
    }

    fn invert_runs_owned_fused(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> crate::open::frontier_tour::FusedOutcome {
        if self.invert_runs(r, n, orig_ptr, out, k) {
            crate::open::frontier_tour::FusedOutcome::RawDone
        } else {
            crate::open::frontier_tour::FusedOutcome::Failed
        }
    }

    fn invert_runs_block_fused(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        ll: &mut Vec<u8>,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> crate::open::frontier_tour::FusedOutcome {
        let _ = out;
        if self.invert_runs(r, n, orig_ptr, ll, k) {
            crate::open::frontier_tour::FusedOutcome::RawDone
        } else {
            crate::open::frontier_tour::FusedOutcome::Failed
        }
    }""",
    )

    # 5. Parameterize lanes.rs with `const FLAT_LONG: bool` (only for FT fallback parity)
    lanes = src / "open" / "lanes.rs"
    swap(lanes, "struct Walk<'a> {", "struct Walk<'a, const FLAT_LONG: bool> {")
    swap(
        lanes,
        "impl Walk<'_> {",
        "impl<const FLAT_LONG: bool> Walk<'_, FLAT_LONG> {",
    )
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

    # 6. Wire modes into open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n"
        "    unbounded_tour: frontier_tour::UnboundedArena,\n"
        "    shared_arena: Vec<u8>,\n"
        "    fused: fused_rle_crc::FusedScratch,\n"
        "    flat_mode: u8,\n"
        "    flat_failed: bool,\n"
        "    cur_kernels: Option<Kernels>,",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let mode = frontier_tour::active_mode();
        let flat_mode: u8 = if !INDUCE {
            0
        } else if frontier_tour::is_raw_flat(mode) {
            1
        } else if frontier_tour::is_action_flat(mode) {
            2
        } else {
            0
        };
        self.flat_mode = flat_mode;
        self.flat_failed = false;
        frontier_tour::record_open_entry(flat_mode != 0);
        let need = if INDUCE {
            if flat_mode != 0 {
                self.arena_words_flat(ns, m as usize)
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
        if flat_mode == 0 {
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
        let need_monoid = frontier_tour::is_monoid_mode(mode);
        let mut cursors = if INDUCE {
            if flat_mode == 1 {
                match self.induced_raw_flat(ns, n, &thin, &mut stats) {
                    Some((c, stop)) => {
                        #[cfg(diag)]
                        frontier_tour::record_diag_dict(self.lens.len(), stop);
                        let _ = stop;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        frontier_tour::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                }
            } else if flat_mode == 2 {
                match self.induced_action_flat(ns, n, &thin, &mut stats, self.cur_kernels.unwrap_or_else(Kernels::detect), need_monoid) {
                    Some((c, _stop, ltot, lhits)) => {
                        frontier_tour::record_long_dedup(ltot, lhits);
                        #[cfg(diag)]
                        frontier_tour::record_diag_dict(self.lens.len(), self.spelling.len());
                        c
                    }
                    None => {
                        // Overflow of 384 KiB ActionFlat temp tape -> fallback cleanly to stock induced!
                        self.flat_mode = 0;
                        frontier_tour::record_flat_overflow();
                        self.spelling.clear();
                        if n >= 65_536 {
                            self.spelling.reserve_exact(48 * 1024);
                        }
                        let c = self.induced(ns, n, &thin, &mut stats);
                        if need_monoid {
                            frontier_tour::compile_stock_actions(
                                &self.inline16,
                                &self.lens,
                                &self.spelling,
                                &mut self.fused.actions,
                                self.cur_kernels.unwrap_or_else(Kernels::detect),
                            );
                        }
                        #[cfg(diag)]
                        frontier_tour::record_diag_dict(self.lens.len(), self.spelling.len());
                        c
                    }
                }
            } else {
                let c = self.induced(ns, n, &thin, &mut stats);
                if need_monoid {
                    frontier_tour::compile_stock_actions(
                        &self.inline16,
                        &self.lens,
                        &self.spelling,
                        &mut self.fused.actions,
                        self.cur_kernels.unwrap_or_else(Kernels::detect),
                    );
                }
                #[cfg(diag)]
                frontier_tour::record_diag_dict(self.lens.len(), self.spelling.len());
                c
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
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        let wire_ns = t_wire.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        frontier_tour::record_diag_stages(0, induce_ns, wire_ns, 0);
        frontier_tour::record_capacities(
            self.spelling.capacity(),
            self.edges.capacity() * std::mem::size_of::<u32>(),
            self.shared_arena.capacity(),
            self.fused.capacity_bytes(),
        );
        (stats, mark, bits)
    }""",
    )
    # Parameterize emit, emit_bidirectional, and walk_slices with `const FLAT_LONG: bool`
    swap(
        open_rs,
        "fn emit(",
        "fn emit<const FLAT_LONG: bool>(",
    )
    swap(
        open_rs,
        """            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;""",
        """            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
            if FLAT_LONG && take == word.len() && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }""",
    )
    swap(
        open_rs,
        "fn emit_bidirectional(",
        "fn emit_bidirectional<const FLAT_LONG: bool>(",
    )
    swap(
        open_rs,
        """            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;""",
        """            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
            if FLAT_LONG && lf == LONG && take == word.len() && lo < hi {
                out[lo] = inline[cf][8];
                lo += 1;
            }""",
    )
    swap(
        open_rs,
        """            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
        """            if FLAT_LONG && lb == LONG && lo < hi {
                hi -= 1;
                out[hi] = inline[cb][8];
            }
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
    )
    swap(
        open_rs,
        "fn walk_slices(",
        "fn walk_slices<const FLAT_LONG: bool>(",
    )
    swap(
        open_rs,
        "        emit_bidirectional(edges, spelling, inline16, lens, n, mark, before, bits, out);",
        "        emit_bidirectional::<FLAT_LONG>(edges, spelling, inline16, lens, n, mark, before, bits, out);",
    )
    swap(
        open_rs,
        "    emit(edges, extra, spelling, inline16, lens, n, mark, bits, out);",
        "    emit::<FLAT_LONG>(edges, extra, spelling, inline16, lens, n, mark, bits, out);",
    )

    # Replace `walk(...)` and add `try_run_fused` in open.rs
    swap(
        open_rs,
        """    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        #[cfg(feature = "ideal-construction")]
        let t_walk = std::time::Instant::now();
        if use_lanes {
            lanes::walk(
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
            walk_slices(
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
        }""",
        """    /// Raw walk from the marked row (`C`, `FT`, `FD_64`, `FD_128`, or fallback).
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        let mode = frontier_tour::active_mode();
        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        if mode == frontier_tour::MODE_FT {
            let took = if self.flat_mode == 1 {
                self.unbounded_tour.try_walk::<true>(
                    &mut self.edges[..m],
                    eligible,
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                )
            } else {
                self.unbounded_tour.try_walk::<false>(
                    &mut self.edges[..m],
                    eligible,
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                )
            };
            if took {
                return;
            }
        } else if mode == frontier_tour::MODE_FD_64 || mode == frontier_tour::MODE_FD_128 {
            let cap_pages = if mode == frontier_tour::MODE_FD_64 { 128 } else { 256 };
            if frontier_tour::try_walk_bounded_raw(
                &mut self.edges[..m],
                &mut self.shared_arena,
                cap_pages,
                eligible,
                mark,
                bits,
                &self.inline16,
                &self.lens,
                &self.spelling,
                n,
                out,
            ) {
                return;
            }
        }
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            frontier_tour::record_lanes_walk();
            if self.flat_mode == 1 {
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
            }
        } else {
            frontier_tour::record_fallback_walk();
            if self.flat_mode == 1 {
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
        }""",
    )

    # Also update `try_run_with` to support `flat_failed` and add `try_run_fused_with`
    swap(
        open_rs,
        """        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)""",
        """        #[cfg(diag)]
        let t_c = std::time::Instant::now();
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        #[cfg(diag)]
        let construct_ns = t_c.elapsed().as_nanos() as u64;
        if self.flat_failed {
            out.clear();
            return None;
        }
        #[cfg(diag)]
        let t_w = std::time::Instant::now();
        self.walk(n, stats.retained, mark, bits, out);
        #[cfg(diag)]
        frontier_tour::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
        Some(stats)""",
    )

    # Add `try_run_owned_fused` and `try_run_block_fused` on Kernel right after `try_run_with`
    swap(
        open_rs,
        "    /// Runs `construct_capped` and, under `ideal-construction`,",
        """    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_run_owned_fused(
        &mut self,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> Option<frontier_tour::FusedOutcome> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        self.cur_kernels = Some(k);
        #[cfg(diag)]
        let t_c = std::time::Instant::now();
        let (stats, mark, bits) = self.construct_and_record::<true, true>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        #[cfg(diag)]
        let construct_ns = t_c.elapsed().as_nanos() as u64;
        if self.flat_failed {
            out.clear();
            return None;
        }
        let mode = frontier_tour::active_mode();
        #[cfg(diag)]
        let t_w = std::time::Instant::now();
        if frontier_tour::is_fused_mode(mode) {
            let eligible = self.predecessor.is_none() && self.extra.is_empty();
            out.clear();
            let res = if frontier_tour::is_monoid_mode(mode) {
                frontier_tour::try_walk_bounded_fused::<true>(
                    &mut self.edges[..stats.retained],
                    &mut self.shared_arena,
                    &mut self.fused,
                    256,
                    eligible,
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                    k,
                )
            } else {
                frontier_tour::try_walk_bounded_fused::<false>(
                    &mut self.edges[..stats.retained],
                    &mut self.shared_arena,
                    &mut self.fused,
                    256,
                    eligible,
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                    k,
                )
            };
            if let Some(crc_res) = res {
                #[cfg(diag)]
                frontier_tour::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
                return Some(frontier_tour::FusedOutcome::Fused(crc_res));
            }
        }
        self.walk(n, stats.retained, mark, bits, out);
        #[cfg(diag)]
        frontier_tour::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
        Some(frontier_tour::FusedOutcome::RawDone)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_run_block_fused(
        &mut self,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        ll: &mut Vec<u8>,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> Option<frontier_tour::FusedOutcome> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        self.cur_kernels = Some(k);
        #[cfg(diag)]
        let t_c = std::time::Instant::now();
        let (stats, mark, bits) = self.construct_and_record::<true, true>(
            records, injective, n as u32, p, limit, cap, ll,
        )?;
        #[cfg(diag)]
        let construct_ns = t_c.elapsed().as_nanos() as u64;
        if self.flat_failed {
            ll.clear();
            return None;
        }
        let mode = frontier_tour::active_mode();
        #[cfg(diag)]
        let t_w = std::time::Instant::now();
        if frontier_tour::is_fused_mode(mode) {
            let eligible = self.predecessor.is_none() && self.extra.is_empty();
            let res = if frontier_tour::is_monoid_mode(mode) {
                frontier_tour::try_walk_bounded_fused::<true>(
                    &mut self.edges[..stats.retained],
                    &mut self.shared_arena,
                    &mut self.fused,
                    256,
                    eligible,
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                    k,
                )
            } else {
                frontier_tour::try_walk_bounded_fused::<false>(
                    &mut self.edges[..stats.retained],
                    &mut self.shared_arena,
                    &mut self.fused,
                    256,
                    eligible,
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                    k,
                )
            };
            if let Some(crc_res) = res {
                #[cfg(diag)]
                frontier_tour::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
                return Some(frontier_tour::FusedOutcome::Fused(crc_res));
            }
        }
        self.walk(n, stats.retained, mark, bits, ll);
        #[cfg(diag)]
        frontier_tour::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
        Some(frontier_tour::FusedOutcome::RawDone)
    }

    /// Runs `construct_capped` and, under `ideal-construction`,""",
    )

    # Implement `invert_runs_owned_fused` and `invert_runs_block_fused` on `OpenCellsOf`
    swap(
        open_rs,
        "    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {",
        """    fn invert_runs_owned_fused(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> frontier_tour::FusedOutcome {
        let recs = r.records();
        if let Some(cap) = Self::cap(recs.len(), n, p) {
            if cap.m != u32::MAX
                && !crate::cells::lazy_counts_admit(recs.len(), n)
                && !within_cap(recs, p, LIMIT, cap)
            {
                return if self.fallback.invert_runs(r, n, p, out, k) {
                    frontier_tour::FusedOutcome::RawDone
                } else {
                    frontier_tour::FusedOutcome::Failed
                };
            }
            if let Some(outcome) = self.open.try_run_owned_fused(
                recs,
                records_injective(recs),
                n,
                p,
                LIMIT,
                cap,
                out,
                k,
            ) {
                return outcome;
            }
        }
        if self.fallback.invert_runs(r, n, p, out, k) {
            frontier_tour::FusedOutcome::RawDone
        } else {
            frontier_tour::FusedOutcome::Failed
        }
    }

    fn invert_runs_block_fused(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        ll: &mut Vec<u8>,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> frontier_tour::FusedOutcome {
        let recs = r.records();
        if let Some(cap) = Self::cap(recs.len(), n, p) {
            if cap.m != u32::MAX
                && !crate::cells::lazy_counts_admit(recs.len(), n)
                && !within_cap(recs, p, LIMIT, cap)
            {
                return if self.fallback.invert_runs(r, n, p, ll, k) {
                    frontier_tour::FusedOutcome::RawDone
                } else {
                    frontier_tour::FusedOutcome::Failed
                };
            }
            if let Some(outcome) = self.open.try_run_block_fused(
                recs,
                records_injective(recs),
                n,
                p,
                LIMIT,
                cap,
                ll,
                out,
                k,
            ) {
                return outcome;
            }
        }
        if self.fallback.invert_runs(r, n, p, ll, k) {
            frontier_tour::FusedOutcome::RawDone
        } else {
            frontier_tour::FusedOutcome::Failed
        }
    }

    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {""",
    )

    with open_rs.open("a", encoding="utf-8") as f:
        f.write("\npub mod frontier_tour;\npub mod fused_rle_crc;\n")

    # 7. Wire `invert_runs_block_fused` and `invert_runs_owned_fused` into lib.rs
    lib_rs = src / "lib.rs"
    swap(
        lib_rs,
        """        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if done {
            #[cfg(any(test, feature = "trace"))]
            s.record_allocation(
                if s.inverse.took_cells() {
                    trace::OutputRoute::Cells
                } else {
                    trace::OutputRoute::Runs
                },
                n,
                b.max_len,
                k,
            );
            return finish(&s.ll, b.crc, k, out);
        }""",
        """        match s.inverse.invert_runs_block_fused(&s.runs, n, b.orig_ptr, &mut s.ll, out, k) {
            open::frontier_tour::FusedOutcome::Fused(res) => {
                let computed = res?;
                if computed != b.crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: b.crc,
                        computed,
                    });
                }
                return Ok(computed);
            }
            open::frontier_tour::FusedOutcome::RawDone => {
                #[cfg(diag)]
                let t_rle = std::time::Instant::now();
                let res = finish(&s.ll, b.crc, k, out);
                #[cfg(diag)]
                open::frontier_tour::record_diag_rle(t_rle.elapsed().as_nanos() as u64);
                return res;
            }
            open::frontier_tour::FusedOutcome::Failed => {}
        }""",
    )
    swap(
        lib_rs,
        """        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if !done {
            debug_assert!(false, "the run records don't tile the block");
            return Err(ErrorKind::Internal(
                "the run records don't tile the block".into(),
            ));
        }""",
        """        match s.inverse.invert_runs_owned_fused(&s.runs, n, orig_ptr, &mut out, k) {
            open::frontier_tour::FusedOutcome::Fused(res) => {
                let computed = res?;
                if computed != crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: crc,
                        computed,
                    });
                }
                return Ok(out);
            }
            open::frontier_tour::FusedOutcome::RawDone => {}
            open::frontier_tour::FusedOutcome::Failed => {
                debug_assert!(false, "the run records don't tile the block");
                return Err(ErrorKind::Internal(
                    "the run records don't tile the block".into(),
                ));
            }
        }""",
    )
    if diag:
        swap(
            lib_rs,
            "        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);",
            """        let t_rle = std::time::Instant::now();
        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);
        open::frontier_tour::record_diag_rle(t_rle.elapsed().as_nanos() as u64);""",
        )

    with lib_rs.open("a", encoding="utf-8") as f:
        f.write(
            "\npub use open::frontier_tour::{\n"
            "    configure as probe_configure,\n"
            "    diag_stats as probe_diag_stats,\n"
            "    stats as probe_stats,\n"
            "    MODE_C, MODE_FT, MODE_FD_64, MODE_FD_128, MODE_FD_SF, MODE_FD_AM, MODE_FD_SF_AF, MODE_FD_AM_AF,\n"
            "};\n"
            "pub use open::fused_rle_crc::{compile_long_action, crc_shift, gf2_mul_mod_p};\n"
        )




def compile_rlib(src_dir: Path, out_rlib: Path, extra_flags: list[str]) -> None:
    """Compile `src/lib.rs` into an rlib."""
    call(
        [
            "rustc",
            "--crate-name",
            "mibz2",
            "--crate-type",
            "rlib",
            *COMMON_FLAGS,
            *extra_flags,
            str(src_dir / "lib.rs"),
            "-o",
            str(out_rlib),
        ]
    )


def compile_bin(rs_path: Path, rlib: Path, out_bin: Path, extra_flags: list[str]) -> None:
    """Compile a driver or test binary linking against `rlib` with fat LTO."""
    call(
        [
            "rustc",
            "--edition=2021",
            "-Copt-level=3",
            "-Ccodegen-units=1",
            "-Clto=fat",
            "-Cdebuginfo=line-tables-only",
            "--cfg",
            'feature="pooled-division"',
            *extra_flags,
            "--extern",
            f"mibz2={rlib}",
            str(rs_path),
            "-o",
            str(out_bin),
        ]
    )


def main() -> None:
    """Build stock, probe, diag, and test_edge binaries in target/frontier-drain/."""
    import sys

    targets = sys.argv[1:] or ["stock", "probe_lib", "probe", "test_edge", "diag_lib", "diag"]
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    stock_rlib = BASE / "libmibz2_stock.rlib"
    probe_rlib = BASE / "libmibz2_probe.rlib"
    diag_rlib = BASE / "libmibz2_diag.rlib"

    if "stock" in targets:
        stock_src = BASE / "src-stock"
        if stock_src.exists():
            shutil.rmtree(stock_src)
        shutil.copytree(ROOT / "src", stock_src)
        compile_rlib(stock_src, stock_rlib, [])
        compile_bin(HERE / "driver.rs", stock_rlib, BIN / "stock", [])

    if "probe_lib" in targets:
        probe_src = BASE / "src-probe"
        if probe_src.exists():
            shutil.rmtree(probe_src)
        shutil.copytree(ROOT / "src", probe_src)
        patch_overlay(probe_src, diag=False)
        compile_rlib(probe_src, probe_rlib, [])

    if "probe" in targets:
        compile_bin(HERE / "driver.rs", probe_rlib, BIN / "probe", ["--cfg", "overlay"])

    if "test_edge" in targets:
        call(
            [
                "rustc",
                "--edition=2021",
                "-Copt-level=2",
                "--cfg",
                'feature="pooled-division"',
                "--extern",
                f"mibz2={probe_rlib}",
                str(HERE / "test_edge.rs"),
                "-o",
                str(BIN / "test_edge"),
            ]
        )

    if "diag_lib" in targets:
        diag_src = BASE / "src-diag"
        if diag_src.exists():
            shutil.rmtree(diag_src)
        shutil.copytree(ROOT / "src", diag_src)
        patch_overlay(diag_src, diag=True)
        compile_rlib(diag_src, diag_rlib, ["--cfg", "diag"])

    if "diag" in targets:
        compile_bin(
            HERE / "driver.rs",
            diag_rlib,
            BIN / "diag",
            ["--cfg", "overlay", "--cfg", "diag"],
        )

    print("BUILD_OK:", targets, BIN)


if __name__ == "__main__":
    main()
