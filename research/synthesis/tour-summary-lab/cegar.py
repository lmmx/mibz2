"""CEGAR observational-equivalence & congruence refuter with reusable witness cache.

Directly implements:
  - LeanBwt.Observability.Basic (`ObsEquiv`, `not_coarser_of_witness`, `CongruenceLaw`)
  - docs/journal/2026-12-29-performance-interfaces/README.md §4:
      Start from coarse tour-segment summaries (length, exit_row, spelling recipe),
      search for pairs with equal summaries that diverge under a common legal
      continuation (including periodic blocks, start-inside-word r0, wraparound,
      and take-n truncation), cache minimal witnesses, and eliminate entire grammar
      subspaces mechanically.
"""

from __future__ import annotations

import json
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable, Dict, Iterable, List, Optional, Sequence, Tuple

from grammar import ATOMS, SummarySchema, has_quartet_bytes
from oracle import (
    IDLE,
    RLEState,
    TourGraph,
    TourSegment,
    build_benchmark_universe,
    unrle_complete,
    unrle_run_len_only,
)


# ---------------------------------------------------------------------------
# Reusable Witness Data Structures
# ---------------------------------------------------------------------------

@dataclass(frozen=True)
class Witness:
    """A minimal concrete counterexample refuting any summary that equates its pair."""

    witness_id: str
    consumer: str
    kind: str  # "obs_separation" or "congruence_conflict"
    seg_a: TourSegment
    seg_b: TourSegment
    # Optional right-hand pair for binary congruence conflicts: (seg_a ⋄ seg_a_r) vs (seg_b ⋄ seg_b_r)
    seg_a_r: Optional[TourSegment] = None
    seg_b_r: Optional[TourSegment] = None
    continuation_desc: str = ""
    out_a: str = ""
    out_b: str = ""
    discovered_by_schema: str = ""

    def refutes_schema(self, schema: SummarySchema) -> bool:
        """True iff `schema` cannot distinguish this witness pair (soundness/congruence impossibility)."""
        if self.kind == "obs_separation":
            return schema.evaluate(self.seg_a) == schema.evaluate(self.seg_b)
        # congruence_conflict: alpha(a)==alpha(b) and alpha(a_r)==alpha(b_r) yet outputs differ
        assert self.seg_a_r is not None and self.seg_b_r is not None
        return (
            schema.evaluate(self.seg_a) == schema.evaluate(self.seg_b)
            and schema.evaluate(self.seg_a_r) == schema.evaluate(self.seg_b_r)
        )

    def to_dict(self) -> Dict[str, Any]:
        d: Dict[str, Any] = {
            "witness_id": self.witness_id,
            "consumer": self.consumer,
            "kind": self.kind,
            "seg_a": {
                "graph": self.seg_a.graph.graph_id,
                "entry": self.seg_a.entry,
                "steps": self.seg_a.steps,
                "exit": self.seg_a.exit_row,
                "bytes_hex": self.seg_a.emitted_bytes.hex(),
                "bytes_repr": repr(self.seg_a.emitted_bytes),
                "entry_word_repr": repr(self.seg_a.entry_word),
            },
            "seg_b": {
                "graph": self.seg_b.graph.graph_id,
                "entry": self.seg_b.entry,
                "steps": self.seg_b.steps,
                "exit": self.seg_b.exit_row,
                "bytes_hex": self.seg_b.emitted_bytes.hex(),
                "bytes_repr": repr(self.seg_b.emitted_bytes),
                "entry_word_repr": repr(self.seg_b.entry_word),
            },
            "continuation": self.continuation_desc,
            "out_a": self.out_a,
            "out_b": self.out_b,
            "discovered_by_schema": self.discovered_by_schema,
        }
        if self.seg_a_r is not None and self.seg_b_r is not None:
            d["seg_a_r"] = {
                "graph": self.seg_a_r.graph.graph_id,
                "entry": self.seg_a_r.entry,
                "steps": self.seg_a_r.steps,
                "bytes_repr": repr(self.seg_a_r.emitted_bytes),
            }
            d["seg_b_r"] = {
                "graph": self.seg_b_r.graph.graph_id,
                "entry": self.seg_b_r.entry,
                "steps": self.seg_b_r.steps,
                "bytes_repr": repr(self.seg_b_r.emitted_bytes),
            }
        return d


# ---------------------------------------------------------------------------
# Consumer Semantic Oracles
# ---------------------------------------------------------------------------
# Each consumer defines:
#   - `obs_signature(seg) -> Hashable`: the complete observable behaviour of `seg`
#     across all legal continuations in our stress suite. Two segments are separated
#     iff their signatures differ, and `explain_separation(seg_a, seg_b)` returns
#     the smallest concrete continuation `(desc, out_a, out_b)` separating them.
#   - `target_fn(seg) -> Hashable`: the single-segment target observable for AutoLifter
#     (used in lifting: target(s1 ⋄ s2) must be determined by (F(s1), F(s2))).


def _rle_probe_states_for_bytes(data: bytes) -> List[RLEState]:
    """Complete set of representative entering states for any byte sequence."""
    if not data:
        return [IDLE, (0, 1), (0, 2), (0, 3), (0, 4)]
    b0 = data[0]
    other = (b0 + 1) & 0xFF
    return [IDLE, (b0, 1), (b0, 2), (b0, 3), (other, 1), (other, 4)]


class ConsumerOracle:
    """Base interface for an Atlas tour-segment consumer semantic oracle."""

    name: str
    description: str

    def obs_signature(self, seg: TourSegment) -> Any:
        raise NotImplementedError

    def explain_separation(self, a: TourSegment, b: TourSegment) -> Tuple[str, str, str]:
        raise NotImplementedError

    def target_output(self, seg: TourSegment) -> Any:
        """Primary target output f(seg) for AutoLifter lifting."""
        raise NotImplementedError

    def requires_sliceable_spelling(self) -> bool:
        return False

    def schema_structural_obstruction(self, schema: SummarySchema) -> Optional[str]:
        """Return a reason if a schema has a non-invertible/unsliceable recipe for spelling."""
        return None


class TourSpellConsumer(ConsumerOracle):
    """C1: Pre-RLE1 exact tour readout with start-inside-word r0, periodic wraparound, & take n.

    Models `Inversion.lean` `tourReadout S p0 r0 n`:
      - Legal continuation fixes (r0, take_n) where 0 <= r0 <= len(word(entry)) and
        n ranges over 1..max(byte_len+r0, 2*cycle_len) for closed segments (wraparound!)
        or 1..(byte_len+r0) for open segments, PLUS legal left-join check (`entry_row`)
        and right-join check (`exit_row`).
    """

    name = "C1_TourSpell"
    description = (
        "Pre-RLE1 tour spelling under start-inside-word r0, legal join endpoints "
        "(entry/exit), periodic wraparound, and take-n truncation"
    )

    def __init__(self, include_empty_word_graphs: bool = True, require_r0_start: bool = True):
        self.include_empty_word_graphs = include_empty_word_graphs
        self.require_r0_start = require_r0_start

    def obs_signature(self, seg: TourSegment) -> Any:
        # Must agree on:
        # 1. Exact legal join interface (entry_row, exit_row) so prefix ++ seg ++ suffix is well-typed
        # 2. Emitted segment bytes (all prefixes take n for 1..byte_len)
        # 3. If require_r0_start: start-inside-word tails word(entry)[len-r0:] for r0 in 0..len(word(entry))
        #    (which determines tourReadout(entry, r0, n) for all n <= r0 + byte_len and wraparound!)
        if self.require_r0_start:
            return (seg.entry, seg.exit_row, seg.emitted_bytes, seg.entry_word)
        return (seg.entry, seg.exit_row, seg.emitted_bytes)

    def target_output(self, seg: TourSegment) -> Any:
        return self.obs_signature(seg)

    def explain_separation(self, a: TourSegment, b: TourSegment) -> Tuple[str, str, str]:
        if a.emitted_bytes != b.emitted_bytes:
            # Find shortest truncating n where prefixes diverge
            la, lb = a.emitted_bytes, b.emitted_bytes
            n_diff = 1
            for i in range(min(len(la), len(lb))):
                if la[i] != lb[i]:
                    n_diff = i + 1
                    break
            else:
                n_diff = min(len(la), len(lb)) + 1
            return (
                f"tourReadout(r0=0, take_n={n_diff})",
                repr(la[:n_diff]),
                repr(lb[:n_diff]),
            )
        if a.exit_row != b.exit_row:
            return (
                f"right_continuation_join(expect_row={a.exit_row})",
                f"legal_exit={a.exit_row}",
                f"mismatch_exit={b.exit_row}",
            )
        if a.entry != b.entry:
            return (
                f"left_continuation_join(prefix_exits_at={a.entry})",
                f"legal_entry={a.entry}",
                f"illegal_entry={b.entry}",
            )
        if self.require_r0_start and a.entry_word != b.entry_word:
            # Find smallest r0 > 0 separating start-inside-word tail
            wa, wb = a.entry_word, b.entry_word
            max_r = max(len(wa), len(wb))
            for r0 in range(1, max_r + 1):
                ta = wa[len(wa) - r0 :] if r0 <= len(wa) else None
                tb = wb[len(wb) - r0 :] if r0 <= len(wb) else None
                if ta != tb:
                    return (
                        f"start_inside_word(p0={a.entry}, r0={r0}, take_n={r0 + 1})",
                        f"prefix={ta!r} + {a.emitted_bytes[:1]!r}",
                        f"prefix={tb!r} + {b.emitted_bytes[:1]!r}",
                    )
        return ("unknown", repr(self.obs_signature(a)), repr(self.obs_signature(b)))

    def schema_structural_obstruction(self, schema: SummarySchema) -> Optional[str]:
        # A spelling consumer must actually be able to reconstruct bytes (not just a hash!)
        spell_atoms = {"recipe_row_span", "recipe_token_seq", "recipe_concat_dag", "recipe_flat_bytes"}
        if not (set(schema.atom_names) & spell_atoms):
            if "recipe_hash" in schema.atom_names:
                return "non_invertible_recipe_hash: digest cannot spell or slice bytes"
            return "no_spelling_recipe: cannot materialize pre-RLE1 bytes"
        return None


class ByteSliceConsumer(ConsumerOracle):
    """C2: Exact byte-boundary locator `(step_idx, row, word_offset)` for any query q.

    Generalizes `weighted-orbit-slicing.md` to consecutive tour segments with variable-length
    and empty words, composition `s1 ⋄ s2`, and periodic wraparound `s^q`.
    """

    name = "C2_ByteSlice"
    description = (
        "Exact byte-boundary query (s, psi^s(entry), t) across variable/empty words, "
        "segment composition, and periodic wraparound"
    )

    def obs_signature(self, seg: TourSegment) -> Any:
        # Two segments are equivalent for byte-boundary queries inside compositions iff they
        # agree on (entry, exit, steps, byte_len) — Wait: at leaf/query level, composition
        # combines (entry, exit, steps, byte_len) WITHOUT needing bytes!
        # Let's test what is observable at the segment boundary:
        # For a segment s in a composition prefix ++ s ++ suffix, the boundary summary must
        # report exact (entry, exit, steps, byte_len) so binary lifting / slice descent can
        # decide whether q falls in prefix, s, or suffix, and update (step_acc, row, q_rem)!
        return (seg.entry, seg.exit_row, seg.steps, seg.byte_len)

    def target_output(self, seg: TourSegment) -> Any:
        return (seg.exit_row, seg.steps, seg.byte_len)

    def explain_separation(self, a: TourSegment, b: TourSegment) -> Tuple[str, str, str]:
        if a.byte_len != b.byte_len:
            q = min(a.byte_len, b.byte_len) + 1
            return (
                f"byte_slice_query(q={q} after segment)",
                f"byte_len={a.byte_len}",
                f"byte_len={b.byte_len}",
            )
        if a.steps != b.steps:
            return (
                f"endpoint_query(q={a.byte_len}, visit_horizon_count)",
                f"(steps={a.steps}, row={a.exit_row}, off=0)",
                f"(steps={b.steps}, row={b.exit_row}, off=0)",
            )
        if a.exit_row != b.exit_row:
            return (
                f"endpoint_query(q={a.byte_len}, exit_row)",
                f"row={a.exit_row}",
                f"row={b.exit_row}",
            )
        return (
            f"left_join_compatibility(prefix_exit={a.entry})",
            f"entry={a.entry}",
            f"entry={b.entry}",
        )


class QuartetFreeConsumer(ConsumerOracle):
    """C3: Composable RLE1-quartet-free span certificate (`has_quartet(pre ++ s ++ suf)`).

    Directly answers the open question left by `R1 interior certificates` STOP
    (frontier/atlas/products/2026-12-20-carried-facts.md): what is the minimal composable
    summary of a consecutive tour segment that certifies multi-word spans (including
    periodic wraparounds s^q) are free of any 4-equal-byte RLE1 trigger?
    """

    name = "C3_QuartetFree"
    description = (
        "Exact composable predicate has_quartet(pre ++ s ++ suf) across segment seams "
        "and periodic wraparound"
    )

    # Probe boundary contexts: empty, or 1..3 copies of relevant bytes on left and right
    _PROBE_BYTES = (0, 1, 65, 66, 97, 98, 99, 255)

    def _contexts_for(self, data: bytes) -> List[Tuple[bytes, bytes]]:
        cand = set(self._PROBE_BYTES)
        if data:
            cand.add(data[0])
            cand.add(data[-1])
        ctxs: List[Tuple[bytes, bytes]] = [(b"", b"")]
        for b in sorted(cand):
            for k in (1, 2, 3):
                ctxs.append((bytes([b]) * k, b""))
                ctxs.append((b"", bytes([b]) * k))
        # Crucial two-sided monochrome test: b^1 ++ s ++ b^1 and b^1 ++ s ++ b^2 and b^2 ++ s ++ b^1!
        for b in sorted(cand):
            bb = bytes([b])
            ctxs.append((bb, bb))
            ctxs.append((bb, bb * 2))
            ctxs.append((bb * 2, bb))
        return ctxs

    def obs_signature(self, seg: TourSegment) -> Any:
        d = seg.emitted_bytes
        # Exact canonical Myhill-Nerode invariant for `has_quartet` under two-sided concatenation:
        #   if has_quartet(d): ("Q",)
        #   elif d == b"": ("E",)
        #   else: ("QF", d[0], min(3, h), d[-1], min(3, t), len(d) == h)
        # We compute this by DIRECTLY probing contexts so the oracle never cheats using grammar!
        # Wait: to compare arbitrary pairs (a, b), use a fixed rich probe set + own boundary bytes.
        # For signature hashing we normalize over the universal canonical test contexts:
        if not d:
            return ("E",)
        if has_quartet_bytes(d):
            return ("Q",)
        # Test exact 1-sided and 2-sided triggers for d[0] and d[-1]:
        b0, b1 = d[0], d[-1]
        l_trig = min(k for k in (1, 2, 3, 4) if has_quartet_bytes(bytes([b0]) * k + d))
        r_trig = min(k for k in (1, 2, 3, 4) if has_quartet_bytes(d + bytes([b1]) * k))
        # Two-sided trigger only differs when d is monochrome (b0 == b1 and l_trig + r_trig - 4 < ...):
        both_trig = has_quartet_bytes(bytes([b0]) * (l_trig - 1) + d + bytes([b0])) if b0 == b1 else False
        return ("QF", b0, l_trig, b1, r_trig, both_trig)

    def target_output(self, seg: TourSegment) -> Any:
        return has_quartet_bytes(seg.emitted_bytes)

    def explain_separation(self, a: TourSegment, b: TourSegment) -> Tuple[str, str, str]:
        da, db = a.emitted_bytes, b.emitted_bytes
        if has_quartet_bytes(da) != has_quartet_bytes(db):
            return ("empty_context (pre=b'', suf=b'')", str(has_quartet_bytes(da)), str(has_quartet_bytes(db)))
        # Search shortest separating (pre, suf) context!
        cand_bytes = sorted({0, 1, 97, 98, 255} | ({da[0], da[-1]} if da else set()) | ({db[0], db[-1]} if db else set()))
        best: Optional[Tuple[int, str, str, str]] = None
        for bval in cand_bytes:
            ch = bytes([bval])
            for lp in range(0, 4):
                for rp in range(0, 4):
                    if lp == 0 and rp == 0:
                        continue
                    pre, suf = ch * lp, ch * rp
                    oa = has_quartet_bytes(pre + da + suf)
                    ob = has_quartet_bytes(pre + db + suf)
                    if oa != ob:
                        cost = lp + rp
                        if best is None or cost < best[0]:
                            best = (cost, f"context(pre={pre!r}, suf={suf!r})", f"has_quartet={oa}", f"has_quartet={ob}")
        if best is not None:
            return best[1], best[2], best[3]
        return ("periodic_wrap_or_context", repr(self.obs_signature(a)), repr(self.obs_signature(b)))


class RLE1ActionConsumer(ConsumerOracle):
    """C4: Exact composable RLE1 exit-state + decoded-length action over all 1,025 states.

    Tests arbitrary incoming RLE1 state (including pending (c, 4)), arbitrary right/left
    composition, and periodic wraparound s^q.
    """

    name = "C4_RLE1Action"
    description = (
        "Exact RLE1 (exit_state, emitted_len) action over all 1,025 incoming states "
        "under segment composition and periodic wraparound"
    )

    def obs_signature(self, seg: TourSegment) -> Any:
        d = seg.emitted_bytes
        if not d:
            return ("empty",)
        b0 = d[0]
        # By 5-case theorem (proved in rle1-five-case-summary.md & cutglue.py),
        # evaluating on the 5 canonical representatives determines all 1,025 states uniquely
        # when paired with first byte b0 (Wait: can two segments with DIFFERENT b0 have the
        # EXACT SAME action on all 1,025 states? Check! E.g. if s="ab" vs s="cb", from IDLE
        # they differ anyway; if s has len=1, "a" vs "b" differ on IDLE! So testing IDLE,
        # (b0,1..3), and (other,4) — plus (b0,4) — is exact for all 1,025 states!)
        # Wait: to avoid any assumption about b0, compute the canonical normalized table
        # by testing all distinct bytes in {0,1,2,65,66,97,98,99,255,b0} and checking!
        # Even cleaner: two words have the same action on all 1,025 states iff they agree
        # on IDLE, (0, 4) (pending), and (c, r) for c in {b0_a, b0_b}, r in {1,2,3}.
        # For a hashable canonical signature over ALL 1,025 states:
        #   - action on IDLE (equals action on (c, r<4) for all c != b0)
        #   - action on (0, 4) (equals action on (c, 4) for all c)
        #   - overrides for c = b0, r in {1, 2, 3} ONLY where different from IDLE action!
        idle_act = unrle_run_len_only(d, IDLE)
        pend_act = unrle_run_len_only(d, (0, 4))
        overrides = tuple(
            (r, unrle_run_len_only(d, (b0, r)))
            for r in (1, 2, 3)
            if unrle_run_len_only(d, (b0, r)) != idle_act
        )
        return (idle_act, pend_act, b0 if overrides else None, overrides)

    def target_output(self, seg: TourSegment) -> Any:
        # Target for AutoLifter: IDLE-entry (exit_state, emitted_len) — NOT compositional alone!
        return unrle_run_len_only(seg.emitted_bytes, IDLE)

    def explain_separation(self, a: TourSegment, b: TourSegment) -> Tuple[str, str, str]:
        da, db = a.emitted_bytes, b.emitted_bytes
        cand_states: List[RLEState] = [IDLE, (0, 4)]
        for d in (da, db):
            if d:
                b0 = d[0]
                for r in (1, 2, 3):
                    cand_states.append((b0, r))
        for st in cand_states:
            oa = unrle_run_len_only(da, st)
            ob = unrle_run_len_only(db, st)
            if oa != ob:
                return (f"incoming_rle1_state={st}", f"(exit={oa[0]}, len={oa[1]})", f"(exit={ob[0]}, len={ob[1]})")
        return ("unknown_rle1_state", repr(self.obs_signature(a)), repr(self.obs_signature(b)))


class ClippedTourRLE1Consumer(ConsumerOracle):
    """C5: Full bzip2 block readout (pre-RLE1 start-inside-word r0 + wraparound + take n -> RLE1).

    Crucial obstruction test: when `take n` can truncate strictly inside a segment (before
    the segment's end) AND `r0 > 0` starts inside `word(entry)`, a non-sliceable RLE1
    summary (like 5-case or 2-track alone) CANNOT compute the truncated post-RLE1 output
    or `RunUnfinished` verdict! You MUST retain a sliceable spelling recipe (or byte-level
    prefix access) alongside `entry_word` for `r0 > 0`!
    """

    name = "C5_ClippedTourRLE1"
    description = (
        "Post-RLE1 decoded output & RunUnfinished verdict under start-inside-word r0, "
        "periodic wraparound, and arbitrary take-n pre-RLE1 truncation"
    )

    def obs_signature(self, seg: TourSegment) -> Any:
        # Observe post-RLE1 output for ALL prefix truncations take_n in 1..len(d)
        # AND for start-inside-word r0 in 0..len(entry_word) (plus join endpoints)!
        d = seg.emitted_bytes
        trunc_outs = tuple(unrle_complete(d[:n]) for n in range(1, len(d) + 1))
        ew = seg.entry_word
        r0_outs = tuple(
            unrle_complete(ew[len(ew) - r0 :] + d)
            for r0 in range(1, len(ew) + 1)
        )
        return (seg.entry, seg.exit_row, trunc_outs, r0_outs)

    def target_output(self, seg: TourSegment) -> Any:
        return unrle_complete(seg.emitted_bytes)

    def explain_separation(self, a: TourSegment, b: TourSegment) -> Tuple[str, str, str]:
        da, db = a.emitted_bytes, b.emitted_bytes
        max_n = max(len(da), len(db))
        for n in range(1, max_n + 1):
            oa = unrle_complete(da[:n]) if n <= len(da) else "SHORT"
            ob = unrle_complete(db[:n]) if n <= len(db) else "SHORT"
            if oa != ob:
                return (
                    f"clipped_take_n(r0=0, n={n}) -> unrle_complete",
                    repr(oa),
                    repr(ob),
                )
        ewa, ewb = a.entry_word, b.entry_word
        for r0 in range(1, max(len(ewa), len(ewb)) + 1):
            oa = unrle_complete(ewa[len(ewa) - r0 :] + da) if r0 <= len(ewa) else "OOB"
            ob = unrle_complete(ewb[len(ewb) - r0 :] + db) if r0 <= len(ewb) else "OOB"
            if oa != ob:
                return (
                    f"start_inside_word_rle1(p0={a.entry}, r0={r0}) -> unrle_complete",
                    repr(oa),
                    repr(ob),
                )
        if a.exit_row != b.exit_row:
            return (f"right_join(exit={a.exit_row})", f"exit={a.exit_row}", f"exit={b.exit_row}")
        return (f"left_join(entry={a.entry})", f"entry={a.entry}", f"entry={b.entry}")

    def schema_structural_obstruction(self, schema: SummarySchema) -> Optional[str]:
        spell_atoms = {"recipe_row_span", "recipe_token_seq", "recipe_concat_dag", "recipe_flat_bytes"}
        if not (set(schema.atom_names) & spell_atoms):
            return "no_sliceable_spelling_recipe: summary cannot evaluate arbitrary take-n RLE1 prefix or emit bytes"
        return None


# ---------------------------------------------------------------------------
# CEGAR Refutation Engine with Reusable Witness Cache
# ---------------------------------------------------------------------------

class CEGARLab:
    """Runs observational-equivalence & congruence checks with persistent witness caching."""

    def __init__(self, graphs: List[TourGraph], segments: List[TourSegment]) -> None:
        self.graphs = graphs
        self.segments = segments
        self.witnesses: Dict[str, List[Witness]] = {}  # consumer_name -> list of Witness
        self.failed_grammars: List[Dict[str, Any]] = []
        self.surviving_grammars: List[Dict[str, Any]] = []
        self._witness_counter = 0
        # Precompute legal composable pairs (s1, s2) with s1 ⋈ s2 (same graph, exit1 == entry2)
        self.composable_pairs: List[Tuple[TourSegment, TourSegment, TourSegment]] = []
        by_graph_entry: Dict[Tuple[str, int], List[TourSegment]] = {}
        for s in segments:
            if s.steps <= 3:
                by_graph_entry.setdefault((s.graph.graph_id, s.entry), []).append(s)
        for s1 in segments:
            if s1.steps > 2:
                continue
            for s2 in by_graph_entry.get((s1.graph.graph_id, s1.exit_row), []):
                if s2.steps <= 2:
                    self.composable_pairs.append((s1, s2, s1.compose(s2)))

        # Stats for measuring how much oracle work cached witnesses save!
        self.stats: Dict[str, int] = {
            "schemas_tested": 0,
            "refuted_by_cache": 0,
            "refuted_by_structural": 0,
            "refuted_by_oracle_obs": 0,
            "refuted_by_oracle_congruence": 0,
            "survivors": 0,
            "oracle_calls": 0,
        }

    def _next_witness_id(self, consumer_name: str) -> str:
        self._witness_counter += 1
        return f"W{self._witness_counter:03d}_{consumer_name}"

    def _pair_size(self, a: TourSegment, b: TourSegment) -> Tuple[int, int]:
        return (a.byte_len + b.byte_len, a.steps + b.steps)

    def check_schema(
        self,
        consumer: ConsumerOracle,
        schema: SummarySchema,
        *,
        require_congruence: bool = True,
        restrict_segments: Optional[Sequence[TourSegment]] = None,
    ) -> Tuple[bool, str, Optional[Witness]]:
        """Check whether `schema` is sound (and optionally congruent) for `consumer`.

        Returns (passed, verdict_kind, witness_if_failed).
        """
        self.stats["schemas_tested"] += 1
        cname = consumer.name
        segs = list(restrict_segments) if restrict_segments is not None else self.segments

        # 0. Structural check (e.g., hash-only recipe cannot emit bytes)
        struct_err = consumer.schema_structural_obstruction(schema)
        if struct_err is not None:
            self.stats["refuted_by_structural"] += 1
            self.failed_grammars.append({
                "consumer": cname,
                "schema": list(schema.atom_names),
                "summary_bits": schema.summary_bits,
                "verdict": "refuted_structural",
                "reason": struct_err,
                "witness_id": None,
            })
            return False, f"refuted_structural: {struct_err}", None

        # 1. Fast Cached Witness Screen (O(|W|), zero oracle calls!)
        for w in self.witnesses.get(cname, []):
            if restrict_segments is not None and (w.seg_a not in segs or w.seg_b not in segs):
                continue
            if w.kind == "congruence_conflict" and not require_congruence:
                continue
            if w.refutes_schema(schema):
                self.stats["refuted_by_cache"] += 1
                self.failed_grammars.append({
                    "consumer": cname,
                    "schema": list(schema.atom_names),
                    "summary_bits": schema.summary_bits,
                    "verdict": "refuted_by_cached_witness",
                    "witness_id": w.witness_id,
                    "reason": f"equates cached witness {w.witness_id}: {w.continuation_desc}",
                })
                return False, f"refuted_by_cached_witness:{w.witness_id}", w

        # 2. Semantic Oracle Phase A: Observational Equivalence Check
        self.stats["oracle_calls"] += 1
        buckets: Dict[Any, List[TourSegment]] = {}
        for s in segs:
            buckets.setdefault(schema.evaluate(s), []).append(s)

        best_obs_pair: Optional[Tuple[Tuple[int, int], TourSegment, TourSegment]] = None
        for group in buckets.values():
            if len(group) < 2:
                continue
            # Sort smallest first to find minimal counterexamples quickly
            group.sort(key=lambda s: (s.byte_len, s.steps, s.graph.graph_id, s.entry))
            sig0 = consumer.obs_signature(group[0])
            for other in group[1:]:
                if consumer.obs_signature(other) != sig0:
                    sz = self._pair_size(group[0], other)
                    if best_obs_pair is None or sz < best_obs_pair[0]:
                        best_obs_pair = (sz, group[0], other)
                    break

        if best_obs_pair is not None:
            _, a, b = best_obs_pair
            cont_desc, out_a, out_b = consumer.explain_separation(a, b)
            w = Witness(
                witness_id=self._next_witness_id(cname),
                consumer=cname,
                kind="obs_separation",
                seg_a=a,
                seg_b=b,
                continuation_desc=cont_desc,
                out_a=out_a,
                out_b=out_b,
                discovered_by_schema=schema.name,
            )
            self.witnesses.setdefault(cname, []).append(w)
            self.stats["refuted_by_oracle_obs"] += 1
            self.failed_grammars.append({
                "consumer": cname,
                "schema": list(schema.atom_names),
                "summary_bits": schema.summary_bits,
                "verdict": "refuted_by_oracle_obs",
                "witness_id": w.witness_id,
                "reason": cont_desc,
            })
            return False, f"refuted_by_oracle_obs:{w.witness_id}", w

        # 3. Semantic Oracle Phase B: Composition Congruence Check
        #    alpha(s1) == alpha(s1') and alpha(s2) == alpha(s2') => alpha(s1 ⋄ s2) == alpha(s1' ⋄ s2')
        if require_congruence:
            seg_set = set(segs)
            comp_map: Dict[Tuple[Any, Any], Tuple[TourSegment, TourSegment, Any]] = {}
            best_cong: Optional[Tuple[int, TourSegment, TourSegment, TourSegment, TourSegment, Any, Any]] = None
            for s1, s2, s12 in self.composable_pairs:
                if s1 not in seg_set or s2 not in seg_set:
                    continue
                k1, k2 = schema.evaluate(s1), schema.evaluate(s2)
                k12 = schema.evaluate(s12)
                prev = comp_map.get((k1, k2))
                if prev is None:
                    comp_map[(k1, k2)] = (s1, s2, k12)
                elif prev[2] != k12:
                    p1, p2, pk12 = prev
                    sz = p1.byte_len + p2.byte_len + s1.byte_len + s2.byte_len
                    if best_cong is None or sz < best_cong[0]:
                        best_cong = (sz, p1, s1, p2, s2, pk12, k12)
            if best_cong is not None:
                _, p1, s1, p2, s2, pk12, k12 = best_cong
                w = Witness(
                    witness_id=self._next_witness_id(cname),
                    consumer=cname,
                    kind="congruence_conflict",
                    seg_a=p1,
                    seg_b=s1,
                    seg_a_r=p2,
                    seg_b_r=s2,
                    continuation_desc=(
                        f"binary_composition conflict: ({p1.short_id()} ⋄ {p2.short_id()}) "
                        f"vs ({s1.short_id()} ⋄ {s2.short_id()})"
                    ),
                    out_a=repr(pk12),
                    out_b=repr(k12),
                    discovered_by_schema=schema.name,
                )
                self.witnesses.setdefault(cname, []).append(w)
                self.stats["refuted_by_oracle_congruence"] += 1
                self.failed_grammars.append({
                    "consumer": cname,
                    "schema": list(schema.atom_names),
                    "summary_bits": schema.summary_bits,
                    "verdict": "refuted_by_oracle_congruence",
                    "witness_id": w.witness_id,
                    "reason": w.continuation_desc,
                })
                return False, f"refuted_by_oracle_congruence:{w.witness_id}", w

        self.stats["survivors"] += 1
        self.surviving_grammars.append({
            "consumer": cname,
            "schema": list(schema.atom_names),
            "summary_bits": schema.summary_bits,
            "packed_bytes": schema.packed_bytes,
            "verdict": "SURVIVED",
        })
        return True, "SURVIVED", None

    def save_artifacts(self, out_dir: Path) -> None:
        out_dir.mkdir(parents=True, exist_ok=True)
        all_w = [w.to_dict() for ws in self.witnesses.values() for w in ws]
        (out_dir / "witnesses.json").write_text(json.dumps(all_w, indent=2) + "\n")
        (out_dir / "failed_grammars.json").write_text(json.dumps(self.failed_grammars, indent=2) + "\n")
        (out_dir / "surviving_grammars.json").write_text(json.dumps(self.surviving_grammars, indent=2) + "\n")
        (out_dir / "cegar_stats.json").write_text(json.dumps(self.stats, indent=2) + "\n")


def run_iteration1_cegar(out_dir: Path) -> CEGARLab:
    """Execute Iteration 1: CEGAR refutation ladder across all 5 tour consumers."""
    graphs, segments = build_benchmark_universe()
    lab = CEGARLab(graphs, segments)

    # --- C1: TourSpell (literally starting from README.md §4's baseline!) ---
    c1 = TourSpellConsumer(include_empty_word_graphs=True, require_r0_start=True)
    c1_candidates = [
        ("byte_len", "exit_row"),
        ("byte_len", "exit_row", "recipe_hash"),
        ("byte_len", "exit_row", "recipe_concat_dag"),
        ("byte_len", "exit_row", "step_count", "recipe_concat_dag"),
        ("byte_len", "exit_row", "entry_row", "recipe_concat_dag"),
        ("byte_len", "exit_row", "entry_row", "entry_word_len", "recipe_concat_dag"),
        ("byte_len", "exit_row", "entry_row", "entry_word_bytes", "recipe_concat_dag"),
        ("byte_len", "exit_row", "entry_row", "entry_word_bytes", "recipe_row_span"),
        ("byte_len", "exit_row", "entry_row", "entry_word_bytes", "recipe_token_seq"),
        ("byte_len", "exit_row", "entry_row", "entry_word_bytes", "recipe_flat_bytes"),
    ]
    for tup in c1_candidates:
        lab.check_schema(c1, SummarySchema(tup))

    # --- C2: ByteSlice (variable & empty words, periodic wraparound) ---
    c2 = ByteSliceConsumer()
    c2_candidates = [
        ("byte_len", "exit_row"),
        ("byte_len", "exit_row", "entry_row"),
        ("byte_len", "exit_row", "step_count"),
        ("byte_len", "exit_row", "entry_row", "step_count"),
        ("byte_len", "exit_row", "entry_row", "step_count", "closes_cycle"),
    ]
    for tup in c2_candidates:
        lab.check_schema(c2, SummarySchema(tup))

    # --- C3: QuartetFree (composable RLE1-free span certificate) ---
    c3 = QuartetFreeConsumer()
    c3_candidates = [
        ("has_quartet",),
        ("has_quartet", "byte_len"),
        ("has_quartet", "head_byte", "tail_byte"),
        ("has_quartet", "head_byte", "head_run_cap3", "tail_byte"),
        ("has_quartet", "head_byte", "head_run_cap3", "tail_byte", "tail_run_cap3"),
        ("has_quartet", "head_byte", "head_run_cap3", "tail_byte", "tail_run_cap3", "is_mono_short"),
        ("rle_qf3",),
    ]
    for tup in c3_candidates:
        lab.check_schema(c3, SummarySchema(tup))

    # --- C4: RLE1Action (all 1,025 incoming states, arbitrary composition & wraparound) ---
    c4 = RLE1ActionConsumer()
    c4_candidates = [
        ("byte_len",),
        ("idle_rle_exit", "idle_rle_len"),
        ("idle_rle_exit", "idle_rle_len", "tail_byte", "tail_run_cap4"),
        ("idle_rle_exit", "idle_rle_len", "head_byte", "head_run_cap4", "tail_byte", "tail_run_cap4"),
        ("byte_len", "has_quartet", "head_byte", "head_run_cap3", "tail_byte", "tail_run_cap3", "is_mono_short"),
        ("byte_len", "rle_qf4"),  # Fails on segments WITH quartets!
        ("rle_twotrack",),
        ("rle_fivecase",),
        ("rle_hybrid_qf4_2t",),
    ]
    for tup in c4_candidates:
        lab.check_schema(c4, SummarySchema(tup))

    # --- C4_QF_ONLY: Restrict to quartet-free segments to test QF4 sharpness! ---
    qf_segs = [s for s in segments if not has_quartet_bytes(s.emitted_bytes)]
    c4_qf_oracle = RLE1ActionConsumer()
    c4_qf_oracle.name = "C4_RLE1Action_QuartetFreeDomain"
    c4_qf_candidates = [
        ("byte_len", "rle_qf3"),  # Missing next_after_head_byte!
        ("byte_len", "head_byte", "head_run_cap3", "tail_byte", "tail_run_cap3", "is_mono_short"),
        ("byte_len", "head_byte", "head_run_cap3", "tail_byte", "tail_run_cap3", "is_mono_short", "next_after_head_byte"),
        ("byte_len", "rle_qf4"),
    ]
    for tup in c4_qf_candidates:
        # Note: composition of two QF segments can leave QF domain (seam quartet!), so check obs soundness here
        lab.check_schema(c4_qf_oracle, SummarySchema(tup), require_congruence=False, restrict_segments=qf_segs)

    # --- C5: ClippedTourRLE1 (start-inside-word r0 + wraparound + take n -> post-RLE1) ---
    c5 = ClippedTourRLE1Consumer()
    c5_candidates = [
        ("byte_len", "exit_row", "rle_twotrack"),
        ("byte_len", "exit_row", "entry_row", "rle_fivecase"),
        ("byte_len", "exit_row", "entry_row", "recipe_concat_dag"),
        ("byte_len", "exit_row", "entry_row", "entry_word_bytes", "recipe_concat_dag"),
        ("byte_len", "exit_row", "entry_row", "entry_word_bytes", "recipe_concat_dag", "rle_hybrid_qf4_2t"),
    ]
    for tup in c5_candidates:
        lab.check_schema(c5, SummarySchema(tup))

    lab.save_artifacts(out_dir)
    return lab


if __name__ == "__main__":
    out = Path(__file__).resolve().parent / "results" / "iter1_cegar"
    lab = run_iteration1_cegar(out)
    print("=== ITERATION 1 CEGAR SUMMARY ===")
    print(json.dumps(lab.stats, indent=2))
    print("\n--- Discovered Witnesses ---")
    for cname, ws in lab.witnesses.items():
        for w in ws:
            print(
                f"  [{w.witness_id}] ({w.kind}) {w.seg_a.short_id()} vs {w.seg_b.short_id()} | "
                f"{w.continuation_desc} => {w.out_a} != {w.out_b}"
            )
    print("\n--- Survivors ---")
    for s in lab.surviving_grammars:
        print(f"  [{s['consumer']}] {s['schema']} ({s['summary_bits']} bits / {s['packed_bytes']} B)")
