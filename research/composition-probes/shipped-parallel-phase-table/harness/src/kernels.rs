#![forbid(unsafe_code)]

use std::time::Instant;

use cells_phase_chain_splice::{ProbeKernel, Refusal};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::Runs;
use mibz2::Kernels;

use crate::metrics::{record_block, BlockRec, RouteKind};
use crate::proto_2953::ProtoKernel;

/// Exact shipped `LazyCells` record-count admission (`src/cells_lazy.rs:28`):
/// `1/64 <= r/n < 0.15`.
#[inline]
pub fn lazy_counts_admit(records: usize, n: usize) -> bool {
    records * 20 < n * 3 && records * 64 >= n
}

/// Exact shipped eager `Cells` record-count admission (`src/cells.rs:597-605`):
/// `1/64 <= r/n < 0.10`.
#[inline]
pub fn eager_counts_admit(records: usize, n: usize) -> bool {
    records * 10 < n && records * 64 >= n
}

#[inline]
fn eager_budget(n: usize) -> usize {
    n / 25 * 4 + n % 25 * 4 / 25
}

#[inline]
fn lazy_budget(n: usize) -> usize {
    n / 25 * 8 + n % 25 * 8 / 25
}

const LEN_BITS: u32 = 22;
const MARK: u32 = 1 << 31;

/// Mode for `ProbeKernel`-backed diagnostic Cells/LazyCells arms (`base` control or `#2946` splice).
pub struct Cells2946<const LAZY: bool, const SPLICE: bool, const TIMED: bool> {
    kernel: ProbeKernel,
    fallback: Segmented,
}

impl<const LAZY: bool, const SPLICE: bool, const TIMED: bool> Default
    for Cells2946<LAZY, SPLICE, TIMED>
{
    fn default() -> Self {
        Self {
            kernel: ProbeKernel::default(),
            fallback: Segmented::default(),
        }
    }
}

impl<const LAZY: bool, const SPLICE: bool, const TIMED: bool> InverseBwt
    for Cells2946<LAZY, SPLICE, TIMED>
{
    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        let recs = r.records();
        let max_n = if LAZY { 1 << LEN_BITS } else { 1 << 24 };
        let admitted = n > 0
            && n < max_n
            && (p as usize) < n
            && if LAZY {
                lazy_counts_admit(recs.len(), n)
            } else {
                eager_counts_admit(recs.len(), n)
            };

        if admitted {
            let budget = if LAZY {
                lazy_budget(n)
            } else {
                eager_budget(n)
            };
            if TIMED {
                let t0 = Instant::now();
                let slot_res = if LAZY {
                    self.kernel.slots_lazy(n, recs, p, budget, out)
                } else {
                    self.kernel.slots(n, recs, p, budget, out)
                };
                match slot_res {
                    Ok(()) => {
                        let t1 = Instant::now();
                        let slot_ns = t1.duration_since(t0).as_nanos().min(u64::MAX as u128) as u64;
                        let ind_res = match (LAZY, SPLICE) {
                            (true, false) => self.kernel.induce_lazy_control(budget, out),
                            (true, true) => self.kernel.induce_lazy_splice(budget, out),
                            (false, false) => self.kernel.induce_cells_control(budget, out),
                            (false, true) => self.kernel.induce_cells_splice_geo(budget, out),
                        };
                        match ind_res {
                            Ok((word, len, _cells))
                                if (len & MARK != 0)
                                    && ((len & !MARK) as usize > 0)
                                    && ((len & !MARK) as usize <= n) =>
                            {
                                let t2 = Instant::now();
                                let ind_ns =
                                    t2.duration_since(t1).as_nanos().min(u64::MAX as u128) as u64;
                                self.kernel.write_owned(word, len, n, out);
                                let emit_ns = t2.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                                record_block(BlockRec {
                                    route: if LAZY {
                                        RouteKind::LazyCells
                                    } else {
                                        RouteKind::EagerCells
                                    },
                                    n_rows: n,
                                    n_records: recs.len(),
                                    slot_prep_ns: slot_ns,
                                    induction_ns: ind_ns,
                                    wire_ns: 0,
                                    emission_ns: emit_ns,
                                    failed_attempt_ns: 0,
                                    fallback_invert_ns: 0,
                                });
                                return true;
                            }
                            Ok(_) | Err(_) => {
                                let failed_ns =
                                    t0.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                                let t_fb = Instant::now();
                                let ok = self.fallback.invert_runs(r, n, p, out, k);
                                let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                                record_block(BlockRec {
                                    route: if LAZY {
                                        RouteKind::FallbackSegLazyBudget
                                    } else {
                                        RouteKind::FallbackSegEagerBudget
                                    },
                                    n_rows: n,
                                    n_records: recs.len(),
                                    slot_prep_ns: 0,
                                    induction_ns: 0,
                                    wire_ns: 0,
                                    emission_ns: 0,
                                    failed_attempt_ns: failed_ns,
                                    fallback_invert_ns: fb_ns,
                                });
                                return ok;
                            }
                        }
                    }
                    Err(reason) => {
                        let failed_ns = t0.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                        let t_fb = Instant::now();
                        let ok = self.fallback.invert_runs(r, n, p, out, k);
                        let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                        let route = match (LAZY, reason) {
                            (true, Refusal::Floor) => RouteKind::FallbackSegLazyFloor,
                            (true, _) => RouteKind::FallbackSegLazyBudget,
                            (false, Refusal::Floor) => RouteKind::FallbackSegEagerFloor,
                            (false, _) => RouteKind::FallbackSegEagerBudget,
                        };
                        record_block(BlockRec {
                            route,
                            n_rows: n,
                            n_records: recs.len(),
                            slot_prep_ns: 0,
                            induction_ns: 0,
                            wire_ns: 0,
                            emission_ns: 0,
                            failed_attempt_ns: failed_ns,
                            fallback_invert_ns: fb_ns,
                        });
                        return ok;
                    }
                }
            } else {
                let ok_slots = if LAZY {
                    self.kernel.slots_lazy(n, recs, p, budget, out).is_ok()
                } else {
                    self.kernel.slots(n, recs, p, budget, out).is_ok()
                };
                if ok_slots {
                    let ind_res = match (LAZY, SPLICE) {
                        (true, false) => self.kernel.induce_lazy_control(budget, out),
                        (true, true) => self.kernel.induce_lazy_splice(budget, out),
                        (false, false) => self.kernel.induce_cells_control(budget, out),
                        (false, true) => self.kernel.induce_cells_splice_geo(budget, out),
                    };
                    if let Ok((word, len, _)) = ind_res {
                        let period = (len & !MARK) as usize;
                        if len & MARK != 0 && period > 0 && period <= n {
                            self.kernel.write_owned(word, len, n, out);
                            return true;
                        }
                    }
                }
                return self.fallback.invert_runs(r, n, p, out, k);
            }
        }

        if TIMED {
            let t_fb = Instant::now();
            let ok = self.fallback.invert_runs(r, n, p, out, k);
            let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            record_block(BlockRec {
                route: RouteKind::FallbackSegRunsDirect,
                n_rows: n,
                n_records: recs.len(),
                slot_prep_ns: 0,
                induction_ns: 0,
                wire_ns: 0,
                emission_ns: 0,
                failed_attempt_ns: 0,
                fallback_invert_ns: fb_ns,
            });
            ok
        } else {
            self.fallback.invert_runs(r, n, p, out, k)
        }
    }

    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        if TIMED {
            let t_fb = Instant::now();
            self.fallback.invert(l, c, p, out);
            let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            record_block(BlockRec {
                route: RouteKind::FallbackSegColumn,
                n_rows: l.len(),
                n_records: 0,
                slot_prep_ns: 0,
                induction_ns: 0,
                wire_ns: 0,
                emission_ns: 0,
                failed_attempt_ns: 0,
                fallback_invert_ns: fb_ns,
            });
        } else {
            self.fallback.invert(l, c, p, out);
        }
    }

    fn invert_in_place(&mut self, l: &mut Vec<u8>, c: &[u32; 256], p: u32) -> bool {
        if TIMED {
            let n = l.len();
            let t_fb = Instant::now();
            let ok = self.fallback.invert_in_place(l, c, p);
            if ok {
                let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                record_block(BlockRec {
                    route: RouteKind::FallbackSegColumn,
                    n_rows: n,
                    n_records: 0,
                    slot_prep_ns: 0,
                    induction_ns: 0,
                    wire_ns: 0,
                    emission_ns: 0,
                    failed_attempt_ns: 0,
                    fallback_invert_ns: fb_ns,
                });
            }
            ok
        } else {
            self.fallback.invert_in_place(l, c, p)
        }
    }

    fn wants_checkpoints(&self) -> bool {
        self.fallback.wants_checkpoints()
    }

    fn invert_checkpointed(
        &mut self,
        l: &[u8],
        c: &[u32; 256],
        checkpoints: &[[u32; 256]],
        p: u32,
        out: &mut Vec<u8>,
    ) {
        if TIMED {
            let t_fb = Instant::now();
            self.fallback.invert_checkpointed(l, c, checkpoints, p, out);
            let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            record_block(BlockRec {
                route: RouteKind::FallbackSegColumn,
                n_rows: l.len(),
                n_records: 0,
                slot_prep_ns: 0,
                induction_ns: 0,
                wire_ns: 0,
                emission_ns: 0,
                failed_attempt_ns: 0,
                fallback_invert_ns: fb_ns,
            });
        } else {
            self.fallback.invert_checkpointed(l, c, checkpoints, p, out);
        }
    }
}

/// `#2953` (`E1_phase_outer` eager / `L3_phase_outer` lazy) diagnostic kernel with exact shipped
/// admission/budget gates and `Segmented` fallback.
pub struct Cells2953<const LAZY: bool, const TIMED: bool> {
    kernel: ProtoKernel,
    fallback: Segmented,
}

impl<const LAZY: bool, const TIMED: bool> Default for Cells2953<LAZY, TIMED> {
    fn default() -> Self {
        Self {
            kernel: ProtoKernel::default(),
            fallback: Segmented::default(),
        }
    }
}

impl<const LAZY: bool, const TIMED: bool> InverseBwt for Cells2953<LAZY, TIMED> {
    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        let recs = r.records();
        let max_n = if LAZY { 1 << LEN_BITS } else { 1 << 24 };
        let admitted = n > 0
            && n < max_n
            && (p as usize) < n
            && if LAZY {
                lazy_counts_admit(recs.len(), n)
            } else {
                eager_counts_admit(recs.len(), n)
            };

        if admitted {
            let budget = if LAZY {
                lazy_budget(n)
            } else {
                eager_budget(n)
            };
            if TIMED {
                let res = if LAZY {
                    self.kernel.try_lazy_l3_timed(recs, n, p, budget, out)
                } else {
                    self.kernel.try_eager_e1_timed(recs, n, p, budget, out)
                };
                match res {
                    Ok((slot_ns, ind_ns, emit_ns, _cells)) => {
                        record_block(BlockRec {
                            route: if LAZY {
                                RouteKind::LazyCells
                            } else {
                                RouteKind::EagerCells
                            },
                            n_rows: n,
                            n_records: recs.len(),
                            slot_prep_ns: slot_ns,
                            induction_ns: ind_ns,
                            wire_ns: 0,
                            emission_ns: emit_ns,
                            failed_attempt_ns: 0,
                            fallback_invert_ns: 0,
                        });
                        return true;
                    }
                    Err((reason, failed_ns)) => {
                        let t_fb = Instant::now();
                        let ok = self.fallback.invert_runs(r, n, p, out, k);
                        let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                        let route = match (LAZY, reason) {
                            (true, 1) => RouteKind::FallbackSegLazyFloor,
                            (true, _) => RouteKind::FallbackSegLazyBudget,
                            (false, 1) => RouteKind::FallbackSegEagerFloor,
                            (false, _) => RouteKind::FallbackSegEagerBudget,
                        };
                        record_block(BlockRec {
                            route,
                            n_rows: n,
                            n_records: recs.len(),
                            slot_prep_ns: 0,
                            induction_ns: 0,
                            wire_ns: 0,
                            emission_ns: 0,
                            failed_attempt_ns: failed_ns,
                            fallback_invert_ns: fb_ns,
                        });
                        return ok;
                    }
                }
            } else {
                let res = if LAZY {
                    self.kernel.try_lazy_l3(recs, n, p, budget, out)
                } else {
                    self.kernel.try_eager_e1(recs, n, p, budget, out)
                };
                if res.is_ok() {
                    return true;
                }
                return self.fallback.invert_runs(r, n, p, out, k);
            }
        }

        if TIMED {
            let t_fb = Instant::now();
            let ok = self.fallback.invert_runs(r, n, p, out, k);
            let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            record_block(BlockRec {
                route: RouteKind::FallbackSegRunsDirect,
                n_rows: n,
                n_records: recs.len(),
                slot_prep_ns: 0,
                induction_ns: 0,
                wire_ns: 0,
                emission_ns: 0,
                failed_attempt_ns: 0,
                fallback_invert_ns: fb_ns,
            });
            ok
        } else {
            self.fallback.invert_runs(r, n, p, out, k)
        }
    }

    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        if TIMED {
            let t_fb = Instant::now();
            self.fallback.invert(l, c, p, out);
            let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            record_block(BlockRec {
                route: RouteKind::FallbackSegColumn,
                n_rows: l.len(),
                n_records: 0,
                slot_prep_ns: 0,
                induction_ns: 0,
                wire_ns: 0,
                emission_ns: 0,
                failed_attempt_ns: 0,
                fallback_invert_ns: fb_ns,
            });
        } else {
            self.fallback.invert(l, c, p, out);
        }
    }

    fn invert_in_place(&mut self, l: &mut Vec<u8>, c: &[u32; 256], p: u32) -> bool {
        if TIMED {
            let n = l.len();
            let t_fb = Instant::now();
            let ok = self.fallback.invert_in_place(l, c, p);
            if ok {
                let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                record_block(BlockRec {
                    route: RouteKind::FallbackSegColumn,
                    n_rows: n,
                    n_records: 0,
                    slot_prep_ns: 0,
                    induction_ns: 0,
                    wire_ns: 0,
                    emission_ns: 0,
                    failed_attempt_ns: 0,
                    fallback_invert_ns: fb_ns,
                });
            }
            ok
        } else {
            self.fallback.invert_in_place(l, c, p)
        }
    }

    fn wants_checkpoints(&self) -> bool {
        self.fallback.wants_checkpoints()
    }

    fn invert_checkpointed(
        &mut self,
        l: &[u8],
        c: &[u32; 256],
        checkpoints: &[[u32; 256]],
        p: u32,
        out: &mut Vec<u8>,
    ) {
        if TIMED {
            let t_fb = Instant::now();
            self.fallback.invert_checkpointed(l, c, checkpoints, p, out);
            let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            record_block(BlockRec {
                route: RouteKind::FallbackSegColumn,
                n_rows: l.len(),
                n_records: 0,
                slot_prep_ns: 0,
                induction_ns: 0,
                wire_ns: 0,
                emission_ns: 0,
                failed_attempt_ns: 0,
                fallback_invert_ns: fb_ns,
            });
        } else {
            self.fallback.invert_checkpointed(l, c, checkpoints, p, out);
        }
    }
}
