#!/usr/bin/env python3
"""Traversal-order fusion rule (Phase 5).

Strict contract:
1. ZERO hand-defined fused primitives exist in the catalogue.
2. Two primitives A, B may be fused iff they traverse the same `sequence_id`
   in the same `direction` ("forward" or "backward") with compatible element
   `granularity` and neither side is a barrier (`is_barrier == False`).
3. Every proposed fusion starts with `measured_price_i9 = None` and CANNOT enter
   a winning synthesis program until a mechanically generated single-pass Rust
   kernel has been verified exact and priced on the i9 (in both default & jcc32).
"""
from __future__ import annotations

from dataclasses import dataclass, field
import hashlib
import json
from pathlib import Path
import sys
from typing import Iterable, Mapping

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / "dsl") not in sys.path:
    sys.path.insert(0, str(ROOT / "dsl"))

from catalogue_spec import FusionState, PrimitiveSpec, TraversalSpec  # noqa: E402


class UnmeasuredFusionError(RuntimeError):
    """Raised when an unmeasured proposed fusion tries to enter a winning program."""


class HandFusedPrimitiveError(ValueError):
    """Raised if a hand-defined fused primitive is detected in the base catalogue."""


@dataclass(frozen=True)
class FusionProposal:
    """A mechanically proposed same-sequence, same-order fusion of atomic ops."""

    ops: tuple[str, ...]
    sequence_id: str
    direction: str
    granularity: str
    stages: tuple[str, ...]
    eliminated_intermediates: tuple[str, ...]
    reads_unfused: int
    writes_unfused: int
    reads_fused: int
    writes_fused: int
    measured_ns_per_unit_default: float | None = None
    measured_ns_per_unit_jcc32: float | None = None
    evidence_sha256: str | None = None

    @property
    def id(self) -> str:
        raw = "__".join(self.ops)
        if len(raw) <= 64:
            return f"gen_fuse_{raw}"
        h = hashlib.sha256(raw.encode()).hexdigest()[:12]
        return f"gen_fuse_{self.ops[0]}_{self.ops[-1]}_{h}"

    @property
    def is_measured(self) -> bool:
        return (
            self.measured_ns_per_unit_default is not None
            and self.measured_ns_per_unit_jcc32 is not None
            and self.evidence_sha256 is not None
        )

    @property
    def work_classification(self) -> str:
        """Classify whether fusion deletes real memory work or only relocates writes."""
        if (
            self.reads_fused < self.reads_unfused
            or self.writes_fused < self.writes_unfused
            or len(self.eliminated_intermediates) > 0
        ):
            return "deletes_work"
        return "relocates_writes"

    def require_measured(self) -> None:
        if not self.is_measured:
            raise UnmeasuredFusionError(
                f"Fusion proposal {self.id!r} ({' + '.join(self.ops)}) has no measured i9 "
                "default+jcc32 price and evidence digest; cannot enter a winning program."
            )

    def to_dict(self) -> dict:
        return {
            "id": self.id,
            "ops": list(self.ops),
            "sequence_id": self.sequence_id,
            "direction": self.direction,
            "granularity": self.granularity,
            "stages": list(self.stages),
            "eliminated_intermediates": list(self.eliminated_intermediates),
            "reads_unfused": self.reads_unfused,
            "writes_unfused": self.writes_unfused,
            "reads_fused": self.reads_fused,
            "writes_fused": self.writes_fused,
            "work_classification": self.work_classification,
            "measured_ns_per_unit_default": self.measured_ns_per_unit_default,
            "measured_ns_per_unit_jcc32": self.measured_ns_per_unit_jcc32,
            "evidence_sha256": self.evidence_sha256,
        }


def verify_no_hand_fused(catalogue: Iterable[PrimitiveSpec]) -> None:
    """Guard against hand-defined fused primitives entering the base atomic catalogue."""
    for p in catalogue:
        pid = p.id.lower()
        if pid.startswith("fused_") or pid.startswith("gen_fuse_") or "hand_fused" in pid:
            raise HandFusedPrimitiveError(
                f"Hand-defined fused primitive forbidden in atomic catalogue: {p.id!r}"
            )


def _check_dependency_order(a: PrimitiveSpec, b: PrimitiveSpec) -> tuple[str, ...]:
    """Return intermediate buffers written by A and consumed by B (eliminated by fusion)."""
    wa = set(a.traversal.write_set)
    rb = set(b.traversal.read_set)
    return tuple(sorted(wa & rb))


def _fusion_state_compatible(a: PrimitiveSpec, b: PrimitiveSpec) -> bool:
    """Allow fusion only if A's output FusionState satisfies at least one input state of B."""
    if a.fusion_out == FusionState.CLOSED and FusionState.CLOSED in b.fusion_in:
        return True
    if a.fusion_out == FusionState.RUN_STREAM_WITH_THIN_ORDER:
        return True
    if a.fusion_out == FusionState.RUN_STREAM and b.fusion_in != (
        FusionState.RUN_STREAM_WITH_THIN_ORDER,
    ):
        return True
    return False


def can_fuse(a: PrimitiveSpec, b: PrimitiveSpec) -> bool:
    """True iff atomic primitives A and B satisfy the traversal-order fusion rule."""
    if a.id == b.id:
        return False
    if not a.traversal.can_fuse_with(b.traversal):
        return False
    if not _fusion_state_compatible(a, b):
        return False
    return True


def make_fusion_proposal(
    ops: tuple[PrimitiveSpec, ...],
    measured_prices: Mapping[str, dict] | None = None,
) -> FusionProposal:
    """Construct a FusionProposal for an ordered sequence of >=2 fusible primitives."""
    if len(ops) < 2:
        raise ValueError("FusionProposal requires at least 2 primitives")
    t0: TraversalSpec = ops[0].traversal
    for prev, cur in zip(ops, ops[1:]):
        if not can_fuse(prev, cur):
            raise ValueError(f"Illegal fusion edge: {prev.id} -> {cur.id}")

    intermediates: list[str] = []
    seen_writes: set[str] = set()
    reads_unfused = 0
    writes_unfused = 0
    reads_fused = 0
    writes_fused = 0
    for idx, op in enumerate(ops):
        reads_unfused += op.reads_per_unit
        writes_unfused += op.writes_per_unit
        if idx == 0:
            reads_fused += op.reads_per_unit
            writes_fused += op.writes_per_unit
            seen_writes.update(op.traversal.write_set)
        else:
            inter = sorted(seen_writes & set(op.traversal.read_set))
            for name in inter:
                if name not in intermediates:
                    intermediates.append(name)
            # Each eliminated intermediate drops one materialized write+read pass
            if inter:
                reads_fused += max(0, op.reads_per_unit - len(inter))
                writes_fused = max(0, writes_fused - len(inter)) + op.writes_per_unit
            else:
                # Independent same-sequence pass: eliminates only the shared input read
                reads_fused += max(0, op.reads_per_unit - 1)
                writes_fused += op.writes_per_unit
            seen_writes.update(op.traversal.write_set)

    # Preserve stage order without duplicates
    stages: list[str] = []
    for op in ops:
        for s in op.stages:
            if s not in stages:
                stages.append(s)

    pid = FusionProposal(
        ops=tuple(o.id for o in ops),
        sequence_id=t0.sequence_id,
        direction=t0.direction,
        granularity=t0.granularity,
        stages=tuple(stages),
        eliminated_intermediates=tuple(intermediates),
        reads_unfused=reads_unfused,
        writes_unfused=writes_unfused,
        reads_fused=reads_fused,
        writes_fused=writes_fused,
    ).id

    m_def = None
    m_jcc = None
    ev_sha = None
    if measured_prices and pid in measured_prices:
        rec = measured_prices[pid]
        m_def = rec.get("ns_per_unit_default")
        m_jcc = rec.get("ns_per_unit_jcc32")
        ev_sha = rec.get("evidence_sha256")

    return FusionProposal(
        ops=tuple(o.id for o in ops),
        sequence_id=t0.sequence_id,
        direction=t0.direction,
        granularity=t0.granularity,
        stages=tuple(stages),
        eliminated_intermediates=tuple(intermediates),
        reads_unfused=reads_unfused,
        writes_unfused=writes_unfused,
        reads_fused=reads_fused,
        writes_fused=writes_fused,
        measured_ns_per_unit_default=m_def,
        measured_ns_per_unit_jcc32=m_jcc,
        evidence_sha256=ev_sha,
    )


def propose_fusions(
    catalogue: list[PrimitiveSpec],
    max_arity: int = 2,
    same_stage_only: bool = False,
    measured_prices: Mapping[str, dict] | None = None,
) -> list[FusionProposal]:
    """Enumerate all legal same-sequence, same-direction fusion proposals."""
    verify_no_hand_fused(catalogue)
    proposals: list[FusionProposal] = []
    seen_ids: set[str] = set()

    def matches_stage(a: PrimitiveSpec, b: PrimitiveSpec) -> bool:
        return (not same_stage_only) or bool(set(a.stages) & set(b.stages))

    # Arity 2
    for a in catalogue:
        for b in catalogue:
            if not can_fuse(a, b) or not matches_stage(a, b):
                continue
            prop = make_fusion_proposal((a, b), measured_prices=measured_prices)
            if prop.id not in seen_ids:
                seen_ids.add(prop.id)
                proposals.append(prop)

    # Optional arity 3 (only extending producer->consumer chains to bound blowup)
    if max_arity >= 3:
        by_id = {p.id: p for p in catalogue}
        base = list(proposals)
        for p in base:
            if not p.eliminated_intermediates:
                continue
            last = by_id[p.ops[-1]]
            for c in catalogue:
                if c.id in p.ops:
                    continue
                if can_fuse(last, c) and _check_dependency_order(last, c):
                    ops = tuple(by_id[oid] for oid in p.ops) + (c,)
                    prop = make_fusion_proposal(ops, measured_prices=measured_prices)
                    if prop.id not in seen_ids:
                        seen_ids.add(prop.id)
                        proposals.append(prop)

    proposals.sort(key=lambda p: (p.sequence_id, p.direction, p.granularity, p.ops))
    return proposals


def admit_winner(
    program_primitives: Iterable[str],
    proposals_by_id: Mapping[str, FusionProposal],
) -> None:
    """Enforce the mandatory-measurement gate before any program can be declared a winner."""
    for pid in program_primitives:
        if pid.startswith("gen_fuse_"):
            if pid not in proposals_by_id:
                raise UnmeasuredFusionError(f"Unknown generated fusion {pid!r}")
            proposals_by_id[pid].require_measured()


if __name__ == "__main__":
    from catalogue_spec import build_catalogue

    cat = build_catalogue()
    verify_no_hand_fused(cat)
    props = propose_fusions(cat, max_arity=2)
    by_seq: dict[str, int] = {}
    dep_cnt = 0
    for p in props:
        by_seq[p.sequence_id] = by_seq.get(p.sequence_id, 0) + 1
        if p.eliminated_intermediates:
            dep_cnt += 1
    print(f"Atomic primitives: {len(cat)} (0 hand-fused)")
    print(f"Legal arity-2 fusion proposals: {len(props)} ({dep_cnt} producer->consumer chains)")
    for seq, cnt in sorted(by_seq.items()):
        print(f"  {seq:16s}: {cnt}")
