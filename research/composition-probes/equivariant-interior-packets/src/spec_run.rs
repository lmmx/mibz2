#![forbid(unsafe_code)]
//! M3: Multi-Core Bounded Speculative Same-Table Selector-Run Interiors (`SpecInteriorRun`).
//!
//! Inside a coalesced same-table selector run `(group, n_groups)` of `N = 50 * n_groups`
//! symbols starting at exact bit `b_start`, the Huffman table `t = &hdr.tables[group]` is
//! known and constant from the block header:
//! - Core 2 (speculative, zero oracle) estimates midpoint bit `b_spec = b_start + round(frac * N * rate)`
//!   using exact Kraft expected bits per symbol (`t.kraft_avg_bits`), decodes `sync_bits[0..SYNC_WIN]`
//!   (strictly monotone bit offsets), and then decodes the remaining speculative suffix at full
//!   speed, optionally precomputing `EquivPacket` over `spec_syms[SYNC_ANCHOR..]`.
//! - Core 1 (authoritative) decodes from `b_start`. While `c1_bit < b_spec`, it runs full speed
//!   with zero checks. Once `c1_bit >= b_spec`, it advances a single monotone index `p` in
//!   `sync_bits`. Because canonical Huffman decoding is deterministic, `c1_bit == sync_bits[p]`
//!   proves exact synchronization for all subsequent symbols with zero false positives!
//! - On convergence, Core 1 slices Core 2's exact remaining `N - i_meet` symbols (or stops at
//!   Core 2's exact EOB if EOB falls inside the remaining slice) and reconciles via `EquivPacket`.
//! - On miss/overshoot/error in Core 2, Core 1 simply finishes authoritatively (100% exact).

use crate::equiv_mtf::{equiv_mtf_u16, EquivPacket};
use crate::huff_pkt::{BitReg, HuffTable};
use mibz2::ErrorKind;

const SYNC_WIN: usize = 256;

#[derive(Clone, Debug, Default)]
pub struct SpecRunStats {
    pub eligible_runs: usize,
    pub eligible_syms: usize,
    pub synced_runs: usize,
    pub missed_overshoot: usize,
    pub missed_no_sync: usize,
    pub missed_spec_err: usize,
    /// Symbols decoded by Core 2 that were actually adopted (saved Core 1 from decoding them).
    pub adopted_syms: usize,
    /// Symbols decoded by Core 2 that were discarded (pre-sync warmup + post-end overshoot + misses).
    pub wasted_syms: usize,
    /// Total convergence distance in symbols from `b_spec` to exact sync point `p`.
    pub total_sync_syms: usize,
    /// Total convergence distance in bits from `b_spec` to `sync_bits[p]`.
    pub total_sync_bits: u64,
}

/// Output of Core 2's bounded speculative decode of a same-table selector run.
pub struct SpecSuffix {
    /// Strictly ascending bit offsets of the first `sync_bits.len() <= SYNC_WIN` decoded symbols.
    pub sync_bits: Vec<u64>,
    /// All decoded symbols starting from `b_spec` (excluding EOB if EOB was hit).
    pub syms: Vec<u16>,
    /// Bit offset immediately after each symbol in `syms` (Wait: needed only at end of slice,
    /// so we store `end_bits[k]` = bit_pos after `syms[k]` for exact run end bit!).
    pub end_bits: Vec<u64>,
    /// If Core 2 encountered `EOB` at `syms.len()`, this holds `Some(eob_end_bit)`.
    pub hit_eob_end_bit: Option<u64>,
    /// True if Core 2 aborted due to `BadHuffmanCode` or buffer overrun.
    pub aborted: bool,
}

/// Core 2: Bounded speculative decode starting at `b_spec` for at most `max_syms` symbols.
/// Never panics, never reads past `data`, and aborts cleanly on `BadHuffmanCode` or `EOB`.
pub fn decode_spec_suffix(
    table: &HuffTable,
    data: &[u8],
    b_spec: u64,
    max_syms: usize,
) -> SpecSuffix {
    let data_bits = (data.len() as u64) * 8;
    if b_spec >= data_bits || max_syms == 0 {
        return SpecSuffix {
            sync_bits: Vec::new(),
            syms: Vec::new(),
            end_bits: Vec::new(),
            hit_eob_end_bit: None,
            aborted: true,
        };
    }

    let mut r = BitReg::at(data, b_spec);
    let mut sync_bits = Vec::with_capacity(SYNC_WIN.min(max_syms));
    let mut syms = Vec::with_capacity(max_syms);
    let mut end_bits = Vec::with_capacity(max_syms);
    let eob = table.eob;

    for idx in 0..max_syms {
        let bp = r.bit_pos();
        if bp >= data_bits {
            return SpecSuffix {
                sync_bits,
                syms,
                end_bits,
                hit_eob_end_bit: None,
                aborted: true,
            };
        }
        if idx < SYNC_WIN {
            sync_bits.push(bp);
        }
        match table.decode_one(&mut r, data) {
            Ok(s) => {
                let after = r.bit_pos();
                if after > data_bits {
                    return SpecSuffix {
                        sync_bits,
                        syms,
                        end_bits,
                        hit_eob_end_bit: None,
                        aborted: true,
                    };
                }
                if s == eob {
                    return SpecSuffix {
                        sync_bits,
                        syms,
                        end_bits,
                        hit_eob_end_bit: Some(after),
                        aborted: false,
                    };
                }
                syms.push(s);
                end_bits.push(after);
            }
            Err(_) => {
                return SpecSuffix {
                    sync_bits,
                    syms,
                    end_bits,
                    hit_eob_end_bit: None,
                    aborted: true,
                };
            }
        }
    }

    SpecSuffix {
        sync_bits,
        syms,
        end_bits,
        hit_eob_end_bit: None,
        aborted: false,
    }
}

/// Core 1 + Core 2 parallel execution of a single long coalesced same-table selector run
/// `(table, b_start, n_syms)` using `std::thread::scope` (zero oracle).
///
/// Produces exact `(prefix_syms, suffix_syms, end_bit, hit_eob)` AND optionally precomputes
/// `EquivPacket`s for both halves in parallel.
#[allow(clippy::too_many_arguments)]
pub fn decode_same_table_run_spec_par(
    table: &HuffTable,
    data: &[u8],
    b_start: u64,
    n_syms: usize,
    max_len: usize,
    frac: f64,
    rate_bits_per_sym: f64,
    with_equiv_mtf: bool,
    stats: &mut SpecRunStats,
) -> Result<(Vec<u16>, Option<EquivPacket>, Option<EquivPacket>, u64, bool), ErrorKind> {
    stats.eligible_runs += 1;
    stats.eligible_syms += n_syms;

    let est_offset = ((n_syms as f64) * frac * rate_bits_per_sym).round().max(32.0) as u64;
    let b_spec = b_start.saturating_add(est_offset);
    let data_bits = (data.len() as u64) * 8;
    // Allow Core 2 enough headroom past the midpoint to finish the run without under-running.
    let spec_cap = ((n_syms as f64) * (1.0 - frac + 0.25)).ceil() as usize;
    let spec_cap = spec_cap.clamp(SYNC_WIN, n_syms);

    // Run Core 2 speculatively in parallel with Core 1 decoding the prefix up to `b_spec`!
    let mut c1_syms = Vec::with_capacity(n_syms / 2 + 256);
    let mut c1_hit_eob = false;
    let mut c1_err: Option<ErrorKind> = None;
    let mut c1_reg = BitReg::at(data, b_start);

    let spec: SpecSuffix = std::thread::scope(|s| {
        let h2 = s.spawn(|| decode_spec_suffix(table, data, b_spec, spec_cap));

        // Core 1 decodes authoritatively while `bit_pos < b_spec` and `c1_syms.len() < n_syms`.
        let eob = table.eob;
        while c1_syms.len() < n_syms && c1_reg.bit_pos() < b_spec {
            match table.decode_one(&mut c1_reg, data) {
                Ok(sym) => {
                    if c1_reg.bit_pos() > data_bits {
                        c1_err = Some(ErrorKind::Truncated);
                        break;
                    }
                    if sym == eob {
                        c1_hit_eob = true;
                        break;
                    }
                    c1_syms.push(sym);
                }
                Err(e) => {
                    c1_err = Some(e);
                    break;
                }
            }
        }

        h2.join().unwrap()
    });

    if let Some(e) = c1_err {
        return Err(e);
    }

    // Case 1: Core 1 already hit EOB or finished all `n_syms` before reaching `b_spec` (overshoot).
    if c1_hit_eob || c1_syms.len() == n_syms {
        stats.missed_overshoot += 1;
        stats.wasted_syms += spec.syms.len();
        let eq1 = if with_equiv_mtf {
            let mut eq = EquivPacket::default();
            equiv_mtf_u16(&c1_syms, max_len, &mut eq)?;
            Some(eq)
        } else {
            None
        };
        return Ok((c1_syms, eq1, None, c1_reg.bit_pos(), c1_hit_eob));
    }

    // Case 2: Core 1 reached `>= b_spec`; attempt exact monotone sync against `spec.sync_bits`.
    let mut p = 0usize;
    let mut synced_at: Option<usize> = None;
    let eob = table.eob;

    if !spec.sync_bits.is_empty() {
        while c1_syms.len() < n_syms {
            let bp = c1_reg.bit_pos();
            while p < spec.sync_bits.len() && spec.sync_bits[p] < bp {
                p += 1;
            }
            if p < spec.sync_bits.len() && spec.sync_bits[p] == bp {
                synced_at = Some(p);
                break;
            }
            if p >= spec.sync_bits.len() {
                break;
            }
            // Advance Core 1 by one authoritative codeword.
            let sym = table.decode_one(&mut c1_reg, data)?;
            if c1_reg.bit_pos() > data_bits {
                return Err(ErrorKind::Truncated);
            }
            if sym == eob {
                stats.missed_no_sync += 1;
                stats.wasted_syms += spec.syms.len();
                let eq1 = if with_equiv_mtf {
                    let mut eq = EquivPacket::default();
                    equiv_mtf_u16(&c1_syms, max_len, &mut eq)?;
                    Some(eq)
                } else {
                    None
                };
                return Ok((c1_syms, eq1, None, c1_reg.bit_pos(), true));
            }
            c1_syms.push(sym);
        }
    }

    if let Some(j) = synced_at {
        // EXACT DETERMINISTIC SYNCHRONIZATION at `spec.sync_bits[j] == c1_reg.bit_pos()`!
        let rem = n_syms - c1_syms.len();
        let avail = spec.syms.len().saturating_sub(j);

        if avail >= rem {
            // Core 2 already decoded ALL remaining `rem` symbols of this run!
            stats.synced_runs += 1;
            stats.adopted_syms += rem;
            stats.wasted_syms += j + (avail - rem);
            stats.total_sync_syms += j;
            stats.total_sync_bits += spec.sync_bits[j].saturating_sub(b_spec);

            let end_bit = if rem == 0 {
                c1_reg.bit_pos()
            } else {
                spec.end_bits[j + rem - 1]
            };
            let slice = &spec.syms[j..j + rem];

            if with_equiv_mtf {
                let (eq1, eq2) = std::thread::scope(|s| {
                    let h = s.spawn(|| {
                        let mut e2 = EquivPacket::default();
                        equiv_mtf_u16(slice, max_len, &mut e2).map(|()| e2)
                    });
                    let mut e1 = EquivPacket::default();
                    let r1 = equiv_mtf_u16(&c1_syms, max_len, &mut e1).map(|()| e1);
                    let r2 = h.join().unwrap();
                    (r1, r2)
                });
                let mut all_syms = c1_syms;
                all_syms.extend_from_slice(slice);
                return Ok((all_syms, Some(eq1?), Some(eq2?), end_bit, false));
            }

            c1_syms.extend_from_slice(slice);
            return Ok((c1_syms, None, None, end_bit, false));
        } else if let Some(eob_end_bit) = spec.hit_eob_end_bit {
            // Core 2 reached genuine EOB inside the remaining `< rem` symbols!
            stats.synced_runs += 1;
            stats.adopted_syms += avail;
            stats.wasted_syms += j;
            stats.total_sync_syms += j;
            stats.total_sync_bits += spec.sync_bits[j].saturating_sub(b_spec);

            let slice = &spec.syms[j..];
            if with_equiv_mtf {
                let (eq1, eq2) = std::thread::scope(|s| {
                    let h = s.spawn(|| {
                        let mut e2 = EquivPacket::default();
                        equiv_mtf_u16(slice, max_len, &mut e2).map(|()| e2)
                    });
                    let mut e1 = EquivPacket::default();
                    let r1 = equiv_mtf_u16(&c1_syms, max_len, &mut e1).map(|()| e1);
                    let r2 = h.join().unwrap();
                    (r1, r2)
                });
                let mut all_syms = c1_syms;
                all_syms.extend_from_slice(slice);
                return Ok((all_syms, Some(eq1?), Some(eq2?), eob_end_bit, true));
            }

            c1_syms.extend_from_slice(slice);
            return Ok((c1_syms, None, None, eob_end_bit, true));
        } else if avail > 0 && !spec.aborted {
            // Partial harvest: Core 2 synced and decoded `avail < rem` symbols before hitting `spec_cap`.
            stats.synced_runs += 1;
            stats.adopted_syms += avail;
            stats.wasted_syms += j;
            stats.total_sync_syms += j;
            stats.total_sync_bits += spec.sync_bits[j].saturating_sub(b_spec);

            c1_syms.extend_from_slice(&spec.syms[j..]);
            c1_reg = BitReg::at(data, spec.end_bits[j + avail - 1]);
            // Fall through to finish the tiny tail `rem - avail`.
        } else {
            stats.missed_spec_err += 1;
            stats.wasted_syms += spec.syms.len();
        }
    } else if spec.aborted {
        stats.missed_spec_err += 1;
        stats.wasted_syms += spec.syms.len();
    } else {
        stats.missed_no_sync += 1;
        stats.wasted_syms += spec.syms.len();
    }

    // Authoritative fallback / tail finish by Core 1.
    while c1_syms.len() < n_syms {
        let sym = table.decode_one(&mut c1_reg, data)?;
        if c1_reg.bit_pos() > data_bits {
            return Err(ErrorKind::Truncated);
        }
        if sym == eob {
            let eq1 = if with_equiv_mtf {
                let mut eq = EquivPacket::default();
                equiv_mtf_u16(&c1_syms, max_len, &mut eq)?;
                Some(eq)
            } else {
                None
            };
            return Ok((c1_syms, eq1, None, c1_reg.bit_pos(), true));
        }
        c1_syms.push(sym);
    }

    let eq1 = if with_equiv_mtf {
        let mut eq = EquivPacket::default();
        equiv_mtf_u16(&c1_syms, max_len, &mut eq)?;
        Some(eq)
    } else {
        None
    };
    Ok((c1_syms, eq1, None, c1_reg.bit_pos(), false))
}
