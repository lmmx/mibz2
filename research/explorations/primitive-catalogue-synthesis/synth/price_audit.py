#!/usr/bin/env python3
"""Full-work price auditor & work-deletion vs write-relocation classifier.

Enforces the pricing-loophole lesson from PR #3838
(research/explorations/bulk-operation-synthesis/REPORT.md):
- Every primitive MUST be charged for ALL work it performs (input scans, output
  writes, table/link maintenance, scatter/gather bandwidth).
- Rejects any primitive whose charged cost is missing, non-finite, negative, or
  below the physical minimum floor implied by its declared reads/writes (except
  explicitly zero-cost logical barriers such as `materialize`).
- Classifies every winning program against its parent as:
  - `deletes_work`: strictly fewer reads, writes, or materialized intermediates
  - `relocates_writes`: same (or more) total writes moved inside a fused kernel
  - `microarch_only`: identical read/write/intermediate counts, lower ns/unit via ISA/ILP
"""
from __future__ import annotations

from dataclasses import dataclass
import math
from typing import Mapping

# Conservative physical lower bound on i9-10900K (per element read or write at 10T streaming):
# L1/L2 streaming byte throughput cannot be cheaper than ~0.01 ns per byte op across 10T.
MIN_NS_PER_MEM_OP_FLOOR = 0.005


class PriceLoopholeError(ValueError):
    """Raised when a primitive's price omits real work it performs."""


@dataclass(frozen=True)
class AuditedPrice:
    id: str
    ns_per_unit_default: float
    ns_per_unit_jcc32: float
    reads_per_unit: int
    writes_per_unit: int
    source: str
    is_barrier: bool = False


def audit_price(entry: AuditedPrice) -> list[str]:
    """Return audit errors for a single primitive price; [] when valid."""
    errs: list[str] = []
    for label, val in (
        ("default", entry.ns_per_unit_default),
        ("jcc32", entry.ns_per_unit_jcc32),
    ):
        if not math.isfinite(val) or val < 0.0:
            errs.append(f"{entry.id}: invalid {label} price {val!r}")
    if entry.is_barrier:
        return errs
    mem_ops = entry.reads_per_unit + entry.writes_per_unit
    if mem_ops > 0:
        floor = mem_ops * MIN_NS_PER_MEM_OP_FLOOR
        if entry.ns_per_unit_default < floor or entry.ns_per_unit_jcc32 < floor:
            errs.append(
                f"{entry.id}: under-charged ({entry.ns_per_unit_default:.4f}/{entry.ns_per_unit_jcc32:.4f} "
                f"ns/unit < floor {floor:.4f} ns/unit for {mem_ops} mem ops)"
            )
    if entry.source == "proxy_unverified":
        errs.append(f"{entry.id}: proxy_unverified prices are forbidden (charge full work)")
    return errs


def audit_price_table(entries: Mapping[str, AuditedPrice]) -> None:
    """Fail loudly if any entry in the price table violates full-work accounting."""
    all_errs: list[str] = []
    for entry in entries.values():
        all_errs.extend(audit_price(entry))
    if all_errs:
        raise PriceLoopholeError("; ".join(all_errs))


def classify_winner(
    parent_reads: float,
    parent_writes: float,
    parent_intermediates: int,
    cand_reads: float,
    cand_writes: float,
    cand_intermediates: int,
) -> dict:
    """Report whether a winning candidate deletes work or only moves writes inside a fusion."""
    delta_r = cand_reads - parent_reads
    delta_w = cand_writes - parent_writes
    delta_i = cand_intermediates - parent_intermediates
    if delta_r < 0 or delta_w < 0 or delta_i < 0:
        kind = "deletes_work"
    elif delta_w == 0 and delta_r == 0 and delta_i == 0:
        kind = "microarch_only"
    else:
        kind = "relocates_writes"
    return {
        "classification": kind,
        "delta_reads": delta_r,
        "delta_writes": delta_w,
        "delta_intermediates": delta_i,
        "summary": (
            f"{kind} (reads {delta_r:+g}, writes {delta_w:+g}, "
            f"intermediates {delta_i:+d})"
        ),
    }


def check_known_3838_loophole_rejected() -> bool:
    """Regression guard: verify the #3838 gap-scan-only proxy is flagged as a loophole."""
    # build_arena_from_dom_img initially charged ~0.02 ns/strip (gap-scan only) instead of
    # full 16B Narrow node emit + cyclic link closure (~0.25+ ns/strip).
    bad = AuditedPrice(
        id="build_arena_from_dom_img_gap_only",
        ns_per_unit_default=0.004,
        ns_per_unit_jcc32=0.004,
        reads_per_unit=1,
        writes_per_unit=3,
        source="proxy_unverified",
    )
    return len(audit_price(bad)) >= 2
