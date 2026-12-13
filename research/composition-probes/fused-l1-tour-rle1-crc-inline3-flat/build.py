"""Build isolated stock, overlay, diag, and test_edge binaries outside repository `src/`."""

import hashlib
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FACTORIAL_DIR = ROOT / "research" / "composition-probes" / "flat-spelling-tour-factorial"
BASE = ROOT / "target" / "fused-l1-tour" / "build"
BIN = ROOT / "target" / "fused-l1-tour" / "bin"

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
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path, diag: bool) -> None:
    """Apply the fused L1-tiled Tour + Inline3-CompactFlat + baseline FT overlay to scratch `src/`."""
    # 1. Copy new safe modules into scratch src/
    shutil.copy(HERE / "paged_tour.rs", src / "open" / "paged_tour.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(HERE / "inline3_arena.rs", ep_dir / "inline3_arena.rs")
    shutil.copy(FACTORIAL_DIR / "flat_arena.rs", ep_dir / "flat_arena.rs")

    # 2. Append baseline flat_induce.rs + our inline3_induce.rs to endpoint.rs
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (FACTORIAL_DIR / "flat_induce.rs").read_text(encoding="utf-8")
        + "\n"
        + (HERE / "inline3_induce.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 3. Expose `find_runs` as `pub(crate)` in rle.rs (zero code change)
    rle_rs = src / "rle.rs"
    swap(
        rle_rs,
        "fn find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {",
        "pub(crate) fn find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {",
    )

    # 4. Expose `Segmented::raw_tt_mut` and `InverseBwt::invert_runs_rle_crc` in bwt.rs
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
    ) -> bool {
        let _ = (r, n, orig_ptr, out, k);
        unreachable!("invert_runs on a kernel that doesn't read runs");
    }""",
        """    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {
        let _ = (r, n, orig_ptr, out, k);
        unreachable!("invert_runs on a kernel that doesn't read runs");
    }

    fn invert_runs_rle_crc(
        &mut self,
        _r: &crate::runs::Runs,
        _n: usize,
        _orig_ptr: u32,
        _scratch: &mut Vec<u8>,
        _out: &mut Vec<u8>,
        _use_out_for_outq: bool,
        _k: crate::Kernels,
    ) -> Option<Result<u32, crate::ErrorKind>> {
        None
    }""",
    )
    swap(
        bwt_rs,
        """pub struct Segmented {
    tt: TVector,
    seg: SegScratch,
}""",
        """pub struct Segmented {
    tt: TVector,
    seg: SegScratch,
}

impl Segmented {
    #[inline(always)]
    pub(crate) fn raw_tt_mut(&mut self) -> &mut Vec<u32> {
        &mut self.tt.0
    }
}""",
    )

    # 5. Parameterize lanes.rs with const FLAT_LONG: bool (for baseline FT fallback only)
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

    # 6. Wire modes into open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        """    lanes: lanes::Arena,
    tour: paged_tour::Arena,
    flat_scratch: Vec<u8>,
    baseline_flat_used: bool,
    flat_failed: bool,""",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let cur_mode = paged_tour::mode();
        let use_baseline_flat = INDUCE && cur_mode == paged_tour::MODE_FT;
        let use_inline3_flat = INDUCE && matches!(cur_mode, paged_tour::MODE_IF_PT | paged_tour::MODE_IFT_L1);
        self.baseline_flat_used = use_baseline_flat;
        self.flat_failed = false;
        paged_tour::record_open_entry(cur_mode);
        let need = if INDUCE {
            if use_baseline_flat || use_inline3_flat {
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
        if !use_baseline_flat {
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
            if use_baseline_flat {
                match self.induced_flat(ns, n, &thin, &mut stats) {
                    Some((c, stop)) => {
                        #[cfg(diag)]
                        paged_tour::record_diag_dict(self.lens.len(), stop, stop, 0, 0, 0, 0);
                        let _ = stop;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        paged_tour::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                }
            } else if use_inline3_flat {
                match self.induced_inline3_flat(ns, n, &thin, &mut stats) {
                    Some((c, stop, puts_tot, puts_i3, l_seals, l_hits)) => {
                        #[cfg(diag)]
                        paged_tour::record_diag_dict(
                            self.lens.len(),
                            self.spelling.len(),
                            stop,
                            puts_tot,
                            puts_i3,
                            l_seals,
                            l_hits,
                        );
                        let _ = (stop, puts_tot, puts_i3, l_seals, l_hits);
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        paged_tour::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                }
            } else {
                let c = self.induced(ns, n, &thin, &mut stats);
                #[cfg(diag)]
                paged_tour::record_diag_dict(self.lens.len(), self.spelling.len(), 0, 0, 0, 0, 0);
                c
            }
        }"""
    swap(open_rs, induce_anchor, induce_replacement)

    swap(
        open_rs,
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        let wire_ns = t_wire.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        paged_tour::record_diag_stages(0, induce_ns, wire_ns, 0, 0);
        paged_tour::record_capacities(
            self.spelling.capacity(),
            self.flat_scratch.capacity(),
            self.edges.capacity() * std::mem::size_of::<u32>(),
            self.inline16.capacity() * INLINE,
        );
        (stats, mark, bits)
    }""",
    )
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
        paged_tour::record_diag_stages(construct_ns, 0, 0, 0, 0);
        self.walk_with_pool(None, n, stats.retained, mark, bits, out);
        Some(stats)""",
    )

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
        }
        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::record_walk(
            use_lanes,
            t_walk.elapsed().as_nanos().min(u64::MAX as u128) as u64,
        );
    }""",
        """    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_run_with_pool<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        pool: Option<&mut Vec<u32>>,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<Counts> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        #[cfg(diag)]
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
        paged_tour::record_diag_stages(construct_ns, 0, 0, 0, 0);
        self.walk_with_pool(pool, n, stats.retained, mark, bits, out);
        Some(stats)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_run_fused(
        &mut self,
        pool: &mut Vec<u32>,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        scratch: &mut Vec<u8>,
        out: &mut Vec<u8>,
        use_out_for_outq: bool,
        k: Kernels,
    ) -> Option<Result<u32, crate::ErrorKind>> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let outq_buf = if use_out_for_outq { &mut *out } else { &mut *scratch };
        #[cfg(diag)]
        let t_c = std::time::Instant::now();
        let (stats, mark, bits) = self.construct_and_record::<true, true>(
            records, injective, n as u32, p, limit, cap, outq_buf,
        )?;
        #[cfg(diag)]
        let construct_ns = t_c.elapsed().as_nanos() as u64;
        if self.flat_failed {
            outq_buf.clear();
            return None;
        }
        #[cfg(diag)]
        paged_tour::record_diag_stages(construct_ns, 0, 0, 0, 0);
        if use_out_for_outq {
            out.clear();
        }
        let m = stats.retained;
        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        match self.tour.try_walk_paged_fused(
            Some(pool),
            &mut self.edges[..m],
            eligible,
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
            k,
        ) {
            paged_tour::FusedWalk::Done(crc) => Some(Ok(crc)),
            paged_tour::FusedWalk::RunUnfinished => Some(Err(crate::ErrorKind::RunUnfinished)),
            paged_tour::FusedWalk::Fallback => {
                // Finish this rare ineligible block (e.g. m < 96) without re-constructing Open
                let base_len = out.len();
                self.walk_inner::<false>(None, n, m, mark, bits, scratch);
                if let Err(kind) = crate::rle::unrle(scratch, out, k) {
                    out.truncate(base_len);
                    return Some(Err(kind));
                }
                let crc = crate::crc::crc32(&out[base_len..], k);
                Some(Ok(crc))
            }
        }
    }

    fn walk_with_pool(
        &mut self,
        pool: Option<&mut Vec<u32>>,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        if self.baseline_flat_used {
            self.walk_inner::<true>(pool, n, m, mark, bits, out);
        } else {
            self.walk_inner::<false>(pool, n, m, mark, bits, out);
        }
    }

    fn walk_inner<const FLAT_LONG: bool>(
        &mut self,
        pool: Option<&mut Vec<u32>>,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        if paged_tour::uses_baseline_tour() {
            if self.tour.try_walk_baseline::<FLAT_LONG>(
                &mut self.edges[..m],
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
        } else if paged_tour::uses_paged_tour() && !FLAT_LONG {
            if self.tour.try_walk_paged(
                pool,
                &mut self.edges[..m],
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
        #[cfg(diag)]
        let t_walk = std::time::Instant::now();
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            paged_tour::record_lanes_walk();
            lanes::walk::<FLAT_LONG>(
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
            paged_tour::record_fallback_walk();
            walk_slices::<FLAT_LONG>(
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
        paged_tour::record_diag_stages(0, 0, 0, t_walk.elapsed().as_nanos() as u64, 0);
    }""",
    )

    swap(
        open_rs,
        """            let ran = self.open.try_run_with::<true, true>(
                recs,
                records_injective(recs),
                n,
                p,
                LIMIT,
                cap,
                out,
            );""",
        """            if self.open.flat_failed {
                self.open.flat_failed = false;
                return self.fallback.invert_runs(r, n, p, out, k);
            }
            let ran = self.open.try_run_with_pool::<true, true>(
                Some(self.fallback.raw_tt_mut()),
                recs,
                records_injective(recs),
                n,
                p,
                LIMIT,
                cap,
                out,
            );""",
    )

    swap(
        open_rs,
        """    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        self.fallback.invert(l, c, p, out);
    }""",
        """    fn invert_runs_rle_crc(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        scratch: &mut Vec<u8>,
        out: &mut Vec<u8>,
        use_out_for_outq: bool,
        k: Kernels,
    ) -> Option<Result<u32, crate::ErrorKind>> {
        if !paged_tour::uses_fused_rle_crc() {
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
        self.open.try_run_fused(
            self.fallback.raw_tt_mut(),
            recs,
            records_injective(recs),
            n,
            p,
            LIMIT,
            cap,
            scratch,
            out,
            use_out_for_outq,
            k,
        )
    }

    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        self.fallback.invert(l, c, p, out);
    }""",
    )

    swap(
        open_rs,
        """fn walk_slices(
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    if let Some(before) = predecessor {
        emit_bidirectional(edges, spelling, inline16, lens, n, mark, before, bits, out);
        return;
    }
    emit(edges, extra, spelling, inline16, lens, n, mark, bits, out);
}""",
        """fn walk_slices<const FLAT_LONG: bool>(
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    if let Some(before) = predecessor {
        emit_bidirectional::<FLAT_LONG>(edges, spelling, inline16, lens, n, mark, before, bits, out);
        return;
    }
    emit::<FLAT_LONG>(edges, extra, spelling, inline16, lens, n, mark, bits, out);
}""",
    )
    swap(
        open_rs,
        "fn emit(\n    edges: &[u32],",
        "fn emit<const FLAT_LONG: bool>(\n    edges: &[u32],",
    )
    swap(
        open_rs,
        """        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }""",
        """        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
            if FLAT_LONG && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }
        }""",
    )
    swap(
        open_rs,
        "fn emit_bidirectional(\n    edges: &[u32],",
        "fn emit_bidirectional<const FLAT_LONG: bool>(\n    edges: &[u32],",
    )
    swap(
        open_rs,
        """            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }""",
        """            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
            if FLAT_LONG && lf == LONG && lo < hi {
                out[lo] = inline[cf][8];
                lo += 1;
            }
        }""",
    )
    swap(
        open_rs,
        """            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
        """            if FLAT_LONG && lb == LONG {
                let word = long_word(&inline[cb], spelling);
                if hi > lo {
                    hi -= 1;
                    out[hi] = inline[cb][8];
                }
                let take = word.len().min(hi - lo);
                out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
                hi -= take;
            } else {
                let word = if lb == LONG {
                    long_word(&inline[cb], spelling)
                } else {
                    &inline[cb][..usize::from(lb)]
                };
                let take = word.len().min(hi - lo);
                out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
                hi -= take;
            }""",
    )
    with open_rs.open("a", encoding="utf-8") as f:
        f.write("\npub(crate) mod paged_tour;\n")

    # 7. Hook fused `invert_runs_rle_crc` in `decode_block` and `decode_owned` in src/lib.rs
    lib_rs = src / "lib.rs"
    swap(
        lib_rs,
        "        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);",
        """        let out_start = out.len();
        if let Some(res) = s.inverse.invert_runs_rle_crc(
            &s.runs, n, b.orig_ptr, &mut s.ll, out, false, k,
        ) {
            return match res {
                Ok(computed) => {
                    if computed != b.crc {
                        out.truncate(out_start);
                        Err(ErrorKind::BlockCrc {
                            stored: b.crc,
                            computed,
                        })
                    } else {
                        Ok(computed)
                    }
                }
                Err(kind) => {
                    out.truncate(out_start);
                    Err(kind)
                }
            };
        }
        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);""",
    )
    swap(
        lib_rs,
        """        let mut out = take(n, std::mem::take(&mut b.syms));
        #[cfg(feature = "trace")]""",
        """        let mut out = take(n, std::mem::take(&mut b.syms));
        if let Some(res) = s.inverse.invert_runs_rle_crc(
            &s.runs, n, orig_ptr, &mut s.ll, &mut out, true, k,
        ) {
            let computed = res?;
            if computed != crc {
                return Err(ErrorKind::BlockCrc {
                    stored: crc,
                    computed,
                });
            }
            return Ok(out);
        }
        #[cfg(feature = "trace")]""",
    )
    if diag:
        swap(
            lib_rs,
            "            return finish(&s.ll, b.crc, k, out);",
            """            let _t_rc = std::time::Instant::now();
            let _res = finish(&s.ll, b.crc, k, out);
            crate::open::paged_tour::record_diag_rle_crc(_t_rc.elapsed().as_nanos() as u64);
            return _res;""",
        )
        swap(
            lib_rs,
            "        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);",
            """        let _t_rc = std::time::Instant::now();
        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);
        crate::open::paged_tour::record_diag_rle_crc(_t_rc.elapsed().as_nanos() as u64);""",
        )

    with lib_rs.open("a", encoding="utf-8") as f:
        f.write(
            "\npub use open::paged_tour::{configure as probe_configure, "
            "stats as probe_stats, diag_stats as probe_diag_stats, "
            "MODE_C, MODE_FT, MODE_PT, MODE_T_L1, MODE_IF_PT, MODE_IFT_L1};\n"
        )

    # 8. Diagnostic-only per-thread schedstat exit hooks (NEVER in timed binaries)
    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::paged_tour::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::paged_tour::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::paged_tour::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::paged_tour::record_thread_exit(0, _t0);
                })""",
        )
        pool = src / "pooled.rs"
        swap(
            pool,
            """                s.spawn(move || {
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    v
                })""",
            """                s.spawn(move || {
                    let _t0 = crate::open::paged_tour::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::paged_tour::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::paged_tour::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::paged_tour::record_thread_exit(1, _t0);
            });""",
        )


def build_variant(
    name: str, src: Path, extra_cfg: list[str], extra_bin: tuple[str, Path] | None = None
) -> None:
    """Compile a scratch `mibz2` rlib and driver binary (plus optional helper binary)."""
    lib = BASE / f"libmibz2_{name}.rlib"
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *extra_cfg,
            "--crate-type=rlib",
            "--crate-name=mibz2",
            src / "lib.rs",
            "-o",
            lib,
        ]
    )
    out_bin = BIN / name
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            "-Clto=fat",
            *extra_cfg,
            "--extern",
            f"mibz2={lib}",
            HERE / "driver.rs",
            "-o",
            out_bin,
        ]
    )
    if extra_bin is not None:
        bname, bsrc = extra_bin
        call(
            [
                "rustc",
                *COMMON_FLAGS,
                "-Clto=fat",
                *extra_cfg,
                "--extern",
                f"mibz2={lib}",
                bsrc,
                "-o",
                BIN / bname,
            ]
        )


def sha256(p: Path) -> str:
    """Return the lowercase hex SHA-256 digest of file `p`."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> None:
    """Build stock, overlay, diag, and test_edge binaries in `target/fused-l1-tour/`."""
    import os
    import sys

    patch_only = "--patch-only" in sys.argv
    rebuild_stock = os.environ.get("REBUILD_STOCK") == "1" or not (BIN / "stock").exists()

    if BASE.exists():
        shutil.rmtree(BASE)
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    # Timed overlay (no diag clocks/hooks)
    ov_src = BASE / "overlay_src"
    shutil.copytree(ROOT / "src", ov_src)
    patch_overlay(ov_src, diag=False)

    # Diagnostic dissection build (stage + per-thread schedstat + Inline3/RLE1 tile counters)
    diag_src = BASE / "diag_src"
    shutil.copytree(ROOT / "src", diag_src)
    patch_overlay(diag_src, diag=True)

    if patch_only:
        print("PATCH OK (overlay + diag)")
        return

    if rebuild_stock:
        stock_src = BASE / "stock_src"
        shutil.copytree(ROOT / "src", stock_src)
        build_variant("stock", stock_src, [])
    else:
        print("REUSING existing target/fused-l1-tour/bin/stock", flush=True)

    build_variant("overlay", ov_src, ["--cfg", "overlay"], ("test_edge", HERE / "test_edge.rs"))
    build_variant("diag", diag_src, ["--cfg", "overlay", "--cfg", "diag"])

    for b in ("stock", "overlay", "diag", "test_edge"):
        p = BIN / b
        print(f"BUILT {b:10s} {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")


if __name__ == "__main__":
    main()
