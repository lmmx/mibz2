// Scratch-only research overlay appended to `target/rel-seg-loans/build/src/open.rs`.
// Never modifies repository `src/`.

pub mod coalesce;
pub mod crc_combine;
pub mod rel_lanes;

use crate::block::Symbols;
use crate::ErrorKind;
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default)]
pub struct StageTimings {
    pub mtf_ns: u64,
    pub open_construct_ns: u64,
    pub open_walk_ns: u64,
    pub seam_combine_ns: u64,
    pub gather_ns: u64,
    pub fallback_invert_ns: u64,
    pub unrle_ns: u64,
    pub crc_ns: u64,
    pub open_blocks: u64,
    pub fallback_blocks: u64,
    pub rel_stats: rel_lanes::RelBlockStats,
}

impl StageTimings {
    pub fn add(&mut self, other: &Self) {
        self.mtf_ns += other.mtf_ns;
        self.open_construct_ns += other.open_construct_ns;
        self.open_walk_ns += other.open_walk_ns;
        self.seam_combine_ns += other.seam_combine_ns;
        self.gather_ns += other.gather_ns;
        self.fallback_invert_ns += other.fallback_invert_ns;
        self.unrle_ns += other.unrle_ns;
        self.crc_ns += other.crc_ns;
        self.open_blocks += other.open_blocks;
        self.fallback_blocks += other.fallback_blocks;
        self.rel_stats.add(&other.rel_stats);
    }
}

/// Reusable per-worker decoder state supporting BOTH shipped `B0` and relative-segment
/// `S1A`/`S1B`/`S2`/`S1B_NOFAST` over the identical paid MTF/Runs + OpenCells construction path.
pub struct WorkerState {
    pub runs: Runs,
    pub open: OpenCells,
    pub rel_arena: rel_lanes::RelArena,
    pub scratch_raw: Vec<u8>,
    pub scratch_l: Vec<u8>,
    pub outq_scratch: Vec<u8>,
}

impl Default for WorkerState {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkerState {
    pub fn new() -> Self {
        Self {
            runs: Runs::default(),
            open: OpenCells::default(),
            rel_arena: rel_lanes::RelArena::new(),
            scratch_raw: Vec::new(),
            scratch_l: Vec::new(),
            outq_scratch: Vec::new(),
        }
    }

    pub fn worker_scratch_capacity_bytes(&self) -> usize {
        self.rel_arena.scratch_capacity_bytes()
            + self.scratch_raw.capacity()
            + self.scratch_l.capacity()
            + self.outq_scratch.capacity()
    }

    /// Decode one block via shipped `B0` (`OpenCells` + `lanes::walk` permute/shift or `Segmented`
    /// -> dense `rle::unrle` -> dense `crc32`), delivering into `loan.contiguous`.
    pub fn decode_block_shipped(
        &mut self,
        b: &Symbols,
        k: Kernels,
        loan: &mut rel_lanes::RelLoan,
        record_timing: bool,
    ) -> Result<StageTimings, ErrorKind> {
        let mut st = StageTimings::default();
        loan.clear_for_block();
        let takes_runs = crate::runs::takes_runs(b);

        let t0 = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        let (n, used_runs) = if takes_runs {
            let n = crate::runs::front(b, &mut self.runs, k)?;
            (n, true)
        } else {
            let mut c = [0u32; 256];
            crate::mtf::mtf(b, &mut self.scratch_l, &mut c, k)?;
            let n = self.scratch_l.len();
            if let Some(t) = t0 {
                st.mtf_ns = t.elapsed().as_nanos() as u64;
            }
            if (b.orig_ptr as usize) >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            let t_inv = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            self.scratch_raw.clear();
            self.open
                .fallback
                .invert(&self.scratch_l, &c, b.orig_ptr, &mut self.scratch_raw);
            if let Some(t) = t_inv {
                st.fallback_invert_ns = t.elapsed().as_nanos() as u64;
            }
            st.fallback_blocks = 1;
            let t_rle = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            crate::rle::unrle(&self.scratch_raw, &mut loan.contiguous, k)?;
            if let Some(t) = t_rle {
                st.unrle_ns = t.elapsed().as_nanos() as u64;
            }
            let t_crc = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            loan.crc = crate::crc::crc32(&loan.contiguous, k);
            if let Some(t) = t_crc {
                st.crc_ns = t.elapsed().as_nanos() as u64;
            }
            loan.total_len = loan.contiguous.len();
            loan.slices
                .push(rel_lanes::SliceRef::Contig(0, loan.total_len as u32));
            return Ok(st);
        };
        if let Some(t) = t0 {
            st.mtf_ns = t.elapsed().as_nanos() as u64;
        }
        debug_assert!(used_runs);
        if (b.orig_ptr as usize) >= n {
            return Err(ErrorKind::BadOrigPtr);
        }

        // Check OpenCells admission identically to `OpenCells::invert_runs`.
        let recs = self.runs.records();
        let mut opened = false;
        if let Some(cap) = OpenCells::cap(recs.len(), n, b.orig_ptr) {
            let pass_pre = cap.m == u32::MAX
                || crate::cells::lazy_counts_admit(recs.len(), n)
                || within_cap(recs, b.orig_ptr, LIMIT, cap);
            if pass_pre {
                let t_c = if record_timing {
                    Some(Instant::now())
                } else {
                    None
                };
                let built = self.open.open.construct_and_record::<true, true>(
                    recs,
                    records_injective(recs),
                    n as u32,
                    b.orig_ptr,
                    LIMIT,
                    cap,
                    &mut self.scratch_raw,
                );
                if let Some(t) = t_c {
                    st.open_construct_ns = t.elapsed().as_nanos() as u64;
                }
                if let Some((counts, mark, bits)) = built {
                    let t_w = if record_timing {
                        Some(Instant::now())
                    } else {
                        None
                    };
                    self.open
                        .open
                        .walk(n, counts.retained, mark, bits, &mut self.scratch_raw);
                    if let Some(t) = t_w {
                        st.open_walk_ns = t.elapsed().as_nanos() as u64;
                    }
                    st.open_blocks = 1;
                    opened = true;
                }
            }
        }
        if !opened {
            let t_fb = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            self.scratch_raw.clear();
            self.open
                .fallback
                .invert_runs(&self.runs, n, b.orig_ptr, &mut self.scratch_raw, k);
            if let Some(t) = t_fb {
                st.fallback_invert_ns = t.elapsed().as_nanos() as u64;
            }
            st.fallback_blocks = 1;
        }

        let t_rle = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        crate::rle::unrle(&self.scratch_raw, &mut loan.contiguous, k)?;
        if let Some(t) = t_rle {
            st.unrle_ns = t.elapsed().as_nanos() as u64;
        }
        let t_crc = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        loan.crc = crate::crc::crc32(&loan.contiguous, k);
        if let Some(t) = t_crc {
            st.crc_ns = t.elapsed().as_nanos() as u64;
        }
        loan.total_len = loan.contiguous.len();
        loan.slices
            .push(rel_lanes::SliceRef::Contig(0, loan.total_len as u32));
        Ok(st)
    }

    /// Decode one block via relative-destination post-RLE1 segment emission (`S1A`/`S1B`/`S2`/`S1B_NOFAST`).
    pub fn decode_block_rel(
        &mut self,
        b: &Symbols,
        layout: rel_lanes::LayoutMode,
        use_fastpath: bool,
        reuse_loan_outq: bool,
        k: Kernels,
        loan: &mut rel_lanes::RelLoan,
        record_timing: bool,
    ) -> Result<StageTimings, ErrorKind> {
        let mut st = StageTimings::default();
        loan.clear_for_block();
        let takes_runs = crate::runs::takes_runs(b);

        let t0 = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        if !takes_runs {
            let mut c = [0u32; 256];
            crate::mtf::mtf(b, &mut self.scratch_l, &mut c, k)?;
            let n = self.scratch_l.len();
            if let Some(t) = t0 {
                st.mtf_ns = t.elapsed().as_nanos() as u64;
            }
            if (b.orig_ptr as usize) >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            let t_inv = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            self.scratch_raw.clear();
            self.open
                .fallback
                .invert(&self.scratch_l, &c, b.orig_ptr, &mut self.scratch_raw);
            if let Some(t) = t_inv {
                st.fallback_invert_ns = t.elapsed().as_nanos() as u64;
            }
            st.fallback_blocks = 1;
            let t_rle = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            crate::rle::unrle(&self.scratch_raw, &mut loan.contiguous, k)?;
            if let Some(t) = t_rle {
                st.unrle_ns = t.elapsed().as_nanos() as u64;
            }
            let t_crc = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            loan.crc = crate::crc::crc32(&loan.contiguous, k);
            if let Some(t) = t_crc {
                st.crc_ns = t.elapsed().as_nanos() as u64;
            }
            loan.total_len = loan.contiguous.len();
            loan.slices
                .push(rel_lanes::SliceRef::Contig(0, loan.total_len as u32));
            return Ok(st);
        }

        let n = crate::runs::front(b, &mut self.runs, k)?;
        if let Some(t) = t0 {
            st.mtf_ns = t.elapsed().as_nanos() as u64;
        }
        if (b.orig_ptr as usize) >= n {
            return Err(ErrorKind::BadOrigPtr);
        }

        let recs = self.runs.records();
        let mut opened = false;
        if let Some(cap) = OpenCells::cap(recs.len(), n, b.orig_ptr) {
            let pass_pre = cap.m == u32::MAX
                || crate::cells::lazy_counts_admit(recs.len(), n)
                || within_cap(recs, b.orig_ptr, LIMIT, cap);
            if pass_pre {
                let t_c = if record_timing {
                    Some(Instant::now())
                } else {
                    None
                };
                let outq_buf = if reuse_loan_outq {
                    &mut loan.flat_arena
                } else {
                    &mut self.outq_scratch
                };
                let built = self.open.open.construct_and_record::<true, true>(
                    recs,
                    records_injective(recs),
                    n as u32,
                    b.orig_ptr,
                    LIMIT,
                    cap,
                    outq_buf,
                );
                if let Some(t) = t_c {
                    st.open_construct_ns = t.elapsed().as_nanos() as u64;
                }
                if let Some((counts, mark, bits)) = built {
                    let m = counts.retained;
                    let use_lanes = self.open.open.predecessor.is_none()
                        && rel_lanes::fits(
                            !self.open.open.extra.is_empty(),
                            self.open.open.lens.len(),
                            m as u32,
                            bits,
                        );
                    if use_lanes {
                        let rs = rel_lanes::walk_rel(
                            &mut self.open.open.edges[..m],
                            &self.open.open.spelling,
                            &self.open.open.inline16,
                            &self.open.open.lens,
                            n,
                            mark,
                            bits,
                            layout,
                            use_fastpath,
                            k,
                            &mut self.rel_arena,
                            loan,
                            record_timing,
                        )?;
                        st.open_walk_ns = rs.walk_and_inwalk_ns;
                        st.seam_combine_ns = rs.seam_and_combine_ns;
                        st.gather_ns = rs.gather_ns;
                        st.rel_stats = rs;
                        st.open_blocks = 1;
                        return Ok(st);
                    } else {
                        // Rare Open block unsuitable for 4-lane walk: use Open's scalar walk + unrle + crc.
                        let t_w = if record_timing {
                            Some(Instant::now())
                        } else {
                            None
                        };
                        self.open.open.walk(n, m, mark, bits, &mut self.scratch_raw);
                        if let Some(t) = t_w {
                            st.open_walk_ns = t.elapsed().as_nanos() as u64;
                        }
                        st.open_blocks = 1;
                        opened = true;
                    }
                }
            }
        }
        if !opened {
            let t_fb = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            self.scratch_raw.clear();
            self.open
                .fallback
                .invert_runs(&self.runs, n, b.orig_ptr, &mut self.scratch_raw, k);
            if let Some(t) = t_fb {
                st.fallback_invert_ns = t.elapsed().as_nanos() as u64;
            }
            st.fallback_blocks = 1;
        }

        let t_rle = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        crate::rle::unrle(&self.scratch_raw, &mut loan.contiguous, k)?;
        if let Some(t) = t_rle {
            st.unrle_ns = t.elapsed().as_nanos() as u64;
        }
        let t_crc = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        loan.crc = crate::crc::crc32(&loan.contiguous, k);
        if let Some(t) = t_crc {
            st.crc_ns = t.elapsed().as_nanos() as u64;
        }
        loan.total_len = loan.contiguous.len();
        loan.slices
            .push(rel_lanes::SliceRef::Contig(0, loan.total_len as u32));
        Ok(st)
    }

    /// Direct test helper for arbitrary BWT last column `l` and primary `p` (used by `test_exact.rs`).
    pub fn test_rel_from_column(
        &mut self,
        l: &[u8],
        p: u32,
        limit: u32,
        layout: rel_lanes::LayoutMode,
        use_fastpath: bool,
        k: Kernels,
        loan: &mut rel_lanes::RelLoan,
    ) -> Result<bool, ErrorKind> {
        let mut recs = Vec::<u16>::new();
        for &b in l {
            if let Some(last) = recs.last_mut() {
                if (*last >> 8) as u8 == b && (*last & 255) < 127 {
                    *last += 1;
                    continue;
                }
            }
            recs.push((u16::from(b) << 8) | 1);
        }
        let cap = Cap {
            m: u32::MAX,
            strips: usize::MAX,
        };
        let n = l.len();
        let Some((counts, mark, bits)) = self.open.open.construct_and_record::<true, true>(
            &recs,
            records_injective(&recs),
            n as u32,
            p,
            limit,
            cap,
            &mut self.outq_scratch,
        ) else {
            return Ok(false);
        };
        let m = counts.retained;
        if self.open.open.predecessor.is_none()
            && rel_lanes::fits(
                !self.open.open.extra.is_empty(),
                self.open.open.lens.len(),
                m as u32,
                bits,
            )
        {
            rel_lanes::walk_rel(
                &mut self.open.open.edges[..m],
                &self.open.open.spelling,
                &self.open.open.inline16,
                &self.open.open.lens,
                n,
                mark,
                bits,
                layout,
                use_fastpath,
                k,
                &mut self.rel_arena,
                loan,
                false,
            )?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Construct OpenCells once for an Open-admitted block, returning `(n, m, mark, bits)`
    /// so post-construction evaluation (`B0` vs `S1A`/`S1B`/`S2`/`S1B_NOFAST`) can be compared
    /// on the exact same constructed graph with zero construction variance.
    pub fn prepare_open_graph(
        &mut self,
        b: &Symbols,
        k: Kernels,
    ) -> Option<(usize, usize, u32, u32)> {
        if !crate::runs::takes_runs(b) {
            return None;
        }
        let n = crate::runs::front(b, &mut self.runs, k).ok()?;
        let recs = self.runs.records();
        let cap = OpenCells::cap(recs.len(), n, b.orig_ptr)?;
        let (counts, mark, bits) = self.open.open.construct_and_record::<true, true>(
            recs,
            records_injective(recs),
            n as u32,
            b.orig_ptr,
            LIMIT,
            cap,
            &mut self.outq_scratch,
        )?;
        let m = counts.retained;
        let use_lanes = self.open.open.predecessor.is_none()
            && rel_lanes::fits(
                !self.open.open.extra.is_empty(),
                self.open.open.lens.len(),
                m as u32,
                bits,
            );
        use_lanes.then_some((n, m, mark, bits))
    }

    pub fn walk_built_only(&mut self, n: usize, m: usize, mark: u32, bits: u32) {
        self.open.open.walk(n, m, mark, bits, &mut self.scratch_raw);
    }

    pub fn eval_built_shipped(
        &mut self,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        k: Kernels,
        loan: &mut rel_lanes::RelLoan,
    ) -> Result<(), ErrorKind> {
        loan.clear_for_block();
        self.open.open.walk(n, m, mark, bits, &mut self.scratch_raw);
        crate::rle::unrle(&self.scratch_raw, &mut loan.contiguous, k)?;
        loan.crc = crate::crc::crc32(&loan.contiguous, k);
        loan.total_len = loan.contiguous.len();
        loan.slices
            .push(rel_lanes::SliceRef::Contig(0, loan.total_len as u32));
        Ok(())
    }

    pub fn eval_built_rel(
        &mut self,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        layout: rel_lanes::LayoutMode,
        use_fastpath: bool,
        k: Kernels,
        loan: &mut rel_lanes::RelLoan,
    ) -> Result<rel_lanes::RelBlockStats, ErrorKind> {
        rel_lanes::walk_rel(
            &mut self.open.open.edges[..m],
            &self.open.open.spelling,
            &self.open.open.inline16,
            &self.open.open.lens,
            n,
            mark,
            bits,
            layout,
            use_fastpath,
            k,
            &mut self.rel_arena,
            loan,
            false,
        )
    }

    /// Rescue arm (`S1C_*`): zero-`memset` shared `loan.flat_arena` reuse + single-pass direct
    /// AVX2 `rle::unrle` + coarse slab `S` + adjacent-chunk merging.
    #[allow(clippy::too_many_arguments)]
    pub fn decode_block_rel_direct<const S: usize>(
        &mut self,
        b: &Symbols,
        gather: bool,
        k: Kernels,
        loan: &mut rel_lanes::RelLoan,
        record_timing: bool,
    ) -> Result<StageTimings, ErrorKind> {
        let mut st = StageTimings::default();
        loan.clear_for_block_keep_flat();
        let takes_runs = crate::runs::takes_runs(b);

        let t0 = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        if !takes_runs {
            let mut c = [0u32; 256];
            crate::mtf::mtf(b, &mut self.scratch_l, &mut c, k)?;
            let n = self.scratch_l.len();
            if let Some(t) = t0 {
                st.mtf_ns = t.elapsed().as_nanos() as u64;
            }
            if (b.orig_ptr as usize) >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            let t_inv = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            self.scratch_raw.clear();
            self.open
                .fallback
                .invert(&self.scratch_l, &c, b.orig_ptr, &mut self.scratch_raw);
            if let Some(t) = t_inv {
                st.fallback_invert_ns = t.elapsed().as_nanos() as u64;
            }
            st.fallback_blocks = 1;
            let t_rle = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            crate::rle::unrle(&self.scratch_raw, &mut loan.contiguous, k)?;
            if let Some(t) = t_rle {
                st.unrle_ns = t.elapsed().as_nanos() as u64;
            }
            let t_crc = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            loan.crc = crate::crc::crc32(&loan.contiguous, k);
            if let Some(t) = t_crc {
                st.crc_ns = t.elapsed().as_nanos() as u64;
            }
            loan.total_len = loan.contiguous.len();
            loan.slices
                .push(rel_lanes::SliceRef::Contig(0, loan.total_len as u32));
            return Ok(st);
        }

        let n = crate::runs::front(b, &mut self.runs, k)?;
        if let Some(t) = t0 {
            st.mtf_ns = t.elapsed().as_nanos() as u64;
        }
        if (b.orig_ptr as usize) >= n {
            return Err(ErrorKind::BadOrigPtr);
        }

        let recs = self.runs.records();
        let mut opened = false;
        if let Some(cap) = OpenCells::cap(recs.len(), n, b.orig_ptr) {
            let pass_pre = cap.m == u32::MAX
                || crate::cells::lazy_counts_admit(recs.len(), n)
                || within_cap(recs, b.orig_ptr, LIMIT, cap);
            if pass_pre {
                let t_c = if record_timing {
                    Some(Instant::now())
                } else {
                    None
                };
                let built = self.open.open.construct_and_record::<true, true>(
                    recs,
                    records_injective(recs),
                    n as u32,
                    b.orig_ptr,
                    LIMIT,
                    cap,
                    &mut loan.flat_arena,
                );
                if let Some(t) = t_c {
                    st.open_construct_ns = t.elapsed().as_nanos() as u64;
                }
                if let Some((counts, mark, bits)) = built {
                    let m = counts.retained;
                    let use_lanes = self.open.open.predecessor.is_none()
                        && rel_lanes::fits(
                            !self.open.open.extra.is_empty(),
                            self.open.open.lens.len(),
                            m as u32,
                            bits,
                        );
                    if use_lanes {
                        let rs = rel_lanes::walk_rel_direct::<S>(
                            &mut self.open.open.edges[..m],
                            &self.open.open.spelling,
                            &self.open.open.inline16,
                            &self.open.open.lens,
                            n,
                            mark,
                            bits,
                            gather,
                            k,
                            &mut self.rel_arena,
                            loan,
                            record_timing,
                        )?;
                        st.open_walk_ns = rs.walk_and_inwalk_ns;
                        st.seam_combine_ns = rs.seam_and_combine_ns;
                        st.gather_ns = rs.gather_ns;
                        st.rel_stats = rs;
                        st.open_blocks = 1;
                        return Ok(st);
                    } else {
                        let t_w = if record_timing {
                            Some(Instant::now())
                        } else {
                            None
                        };
                        self.open.open.walk(n, m, mark, bits, &mut self.scratch_raw);
                        if let Some(t) = t_w {
                            st.open_walk_ns = t.elapsed().as_nanos() as u64;
                        }
                        st.open_blocks = 1;
                        opened = true;
                    }
                }
            }
        }
        if !opened {
            let t_fb = if record_timing {
                Some(Instant::now())
            } else {
                None
            };
            self.scratch_raw.clear();
            self.open
                .fallback
                .invert_runs(&self.runs, n, b.orig_ptr, &mut self.scratch_raw, k);
            if let Some(t) = t_fb {
                st.fallback_invert_ns = t.elapsed().as_nanos() as u64;
            }
            st.fallback_blocks = 1;
        }

        let t_rle = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        crate::rle::unrle(&self.scratch_raw, &mut loan.contiguous, k)?;
        if let Some(t) = t_rle {
            st.unrle_ns = t.elapsed().as_nanos() as u64;
        }
        let t_crc = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        loan.crc = crate::crc::crc32(&loan.contiguous, k);
        if let Some(t) = t_crc {
            st.crc_ns = t.elapsed().as_nanos() as u64;
        }
        loan.total_len = loan.contiguous.len();
        loan.slices
            .push(rel_lanes::SliceRef::Contig(0, loan.total_len as u32));
        Ok(st)
    }

    pub fn test_rel_direct_from_column<const S: usize>(
        &mut self,
        l: &[u8],
        p: u32,
        limit: u32,
        gather: bool,
        k: Kernels,
        loan: &mut rel_lanes::RelLoan,
    ) -> Result<bool, ErrorKind> {
        let mut recs = Vec::<u16>::new();
        for &b in l {
            if let Some(last) = recs.last_mut() {
                if (*last >> 8) as u8 == b && (*last & 255) < 127 {
                    *last += 1;
                    continue;
                }
            }
            recs.push((u16::from(b) << 8) | 1);
        }
        let cap = Cap {
            m: u32::MAX,
            strips: usize::MAX,
        };
        let n = l.len();
        let Some((counts, mark, bits)) = self.open.open.construct_and_record::<true, true>(
            &recs,
            records_injective(&recs),
            n as u32,
            p,
            limit,
            cap,
            &mut loan.flat_arena,
        ) else {
            return Ok(false);
        };
        let m = counts.retained;
        if self.open.open.predecessor.is_none()
            && rel_lanes::fits(
                !self.open.open.extra.is_empty(),
                self.open.open.lens.len(),
                m as u32,
                bits,
            )
        {
            rel_lanes::walk_rel_direct::<S>(
                &mut self.open.open.edges[..m],
                &self.open.open.spelling,
                &self.open.open.inline16,
                &self.open.open.lens,
                n,
                mark,
                bits,
                gather,
                k,
                &mut self.rel_arena,
                loan,
                false,
            )?;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn build_open_graph(&mut self, b: &Symbols, k: Kernels) -> Option<BuiltOpenGraph> {
        let (n, m, mark, bits) = self.prepare_open_graph(b, k)?;
        Some(BuiltOpenGraph {
            edges: self.open.open.edges[..m].to_vec(),
            spelling: self.open.open.spelling.clone(),
            inline16: self.open.open.inline16.clone(),
            lens: self.open.open.lens.clone(),
            n,
            mark,
            bits,
            crc: b.crc,
        })
    }

    pub fn eval_graph_shipped(
        &mut self,
        g: &mut BuiltOpenGraph,
        k: Kernels,
        loan: &mut rel_lanes::RelLoan,
    ) -> Result<(), ErrorKind> {
        loan.clear_for_block();
        lanes::walk(
            &mut g.edges,
            &g.spelling,
            &g.inline16,
            &g.lens,
            g.n,
            g.mark,
            g.bits,
            &mut self.open.open.lanes,
            &mut self.scratch_raw,
        );
        crate::rle::unrle(&self.scratch_raw, &mut loan.contiguous, k)?;
        loan.crc = crate::crc::crc32(&loan.contiguous, k);
        loan.total_len = loan.contiguous.len();
        loan.slices
            .push(rel_lanes::SliceRef::Contig(0, loan.total_len as u32));
        Ok(())
    }

    pub fn eval_graph_rel(
        &mut self,
        g: &mut BuiltOpenGraph,
        layout: rel_lanes::LayoutMode,
        use_fastpath: bool,
        k: Kernels,
        loan: &mut rel_lanes::RelLoan,
    ) -> Result<(), ErrorKind> {
        rel_lanes::walk_rel(
            &mut g.edges,
            &g.spelling,
            &g.inline16,
            &g.lens,
            g.n,
            g.mark,
            g.bits,
            layout,
            use_fastpath,
            k,
            &mut self.rel_arena,
            loan,
            false,
        )?;
        Ok(())
    }

    pub fn eval_graph_rel_direct<const S: usize>(
        &mut self,
        g: &mut BuiltOpenGraph,
        gather: bool,
        k: Kernels,
        loan: &mut rel_lanes::RelLoan,
    ) -> Result<(), ErrorKind> {
        rel_lanes::walk_rel_direct::<S>(
            &mut g.edges,
            &g.spelling,
            &g.inline16,
            &g.lens,
            g.n,
            g.mark,
            g.bits,
            gather,
            k,
            &mut self.rel_arena,
            loan,
            false,
        )?;
        Ok(())
    }
}

/// Snapshot of a constructed OpenCells graph for zero-syscall paired post-construction timing.
pub struct BuiltOpenGraph {
    pub edges: Vec<u32>,
    pub spelling: Vec<u8>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub n: usize,
    pub mark: u32,
    pub bits: u32,
    pub crc: u32,
}
