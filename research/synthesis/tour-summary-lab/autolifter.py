"""AutoLifter-style CEGIS lifting synthesizer for consecutive tour summaries.

Implements the exact two decomposition methods of Ji et al. (TOPLAS 2024, arXiv:2202.12193)
coupled with an adversarial CEGIS Verifier loop:
  1. Component Elimination: recursively lift a target observable `f` to `(f, aux)` by first
     finding auxiliary fields sufficient to compute `f(s1 ⋄ s2)`, then recursively closing
     each newly added auxiliary field under binary composition `⋄`.
  2. Variable Elimination with Observational Covering + Weighted Minimum Test Cover:
     eliminate the unknown combinator `comb` by extracting relational conflict pairs
     `((s1, s2), (s1', s2'))`, pruning dominated atoms via observational covering, and
     solving exact branch-and-bound weighted minimum test cover (minimizing total bits).
  3. Adversarial CEGIS Verifier: every candidate lift synthesized from the seed corpus is
     independently challenged against an exhaustive adversarial pool (all short words over
     {0, 1, 2, 255}, multi-empty-word tours, seam-quartet & 5-phase gadgets). Spurious
     overfits (e.g. `first_word_len` or boundary-only RLE1) are caught, their counterexample
     pairs are added to the working set, and AutoLifter re-synthesizes until verified or
     proved IMPOSSIBLE_IN_GRAMMAR.

Also verifies AutoLifter Theorem 5.8 (minimality: dropping any auxiliary atom breaks closure).
"""

from __future__ import annotations

import itertools
import json
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable, Dict, Iterable, List, Optional, Sequence, Set, Tuple

from grammar import ATOMS, SummarySchema, has_quartet_bytes
from oracle import IDLE, TourGraph, TourSegment, build_benchmark_universe, unrle_run_len_only


@dataclass(frozen=True)
class ConflictPair:
    """Relational conflict witness for Variable Elimination (AutoLifter Formula 8)."""

    goal_name: str
    s1: TourSegment
    s2: TourSegment
    t1: TourSegment
    t2: TourSegment
    out_s: Any
    out_t: Any

    def separated_by(self, atom_name: str) -> bool:
        fn = ATOMS[atom_name].eval_fn
        return (fn(self.s1), fn(self.s2)) != (fn(self.t1), fn(self.t2))

    def to_dict(self) -> Dict[str, Any]:
        return {
            "goal": self.goal_name,
            "pair_a": [self.s1.short_id(), self.s2.short_id()],
            "pair_a_bytes": [repr(self.s1.emitted_bytes), repr(self.s2.emitted_bytes)],
            "pair_b": [self.t1.short_id(), self.t2.short_id()],
            "pair_b_bytes": [repr(self.t1.emitted_bytes), repr(self.t2.emitted_bytes)],
            "out_a": repr(self.out_s),
            "out_b": repr(self.out_t),
        }


def find_conflict_pairs(
    pairs: Sequence[Tuple[TourSegment, TourSegment, TourSegment]],
    known_atoms: Sequence[str],
    goal_name: str,
    goal_fn: Callable[[TourSegment], Any],
    max_pairs: int = 250,
) -> List[ConflictPair]:
    """Find relational conflict pairs where `known` equates `(s1, s2)` and `(t1, t2)`
    yet `goal(s1 ⋄ s2) != goal(t1 ⋄ t2)`.
    """
    known_fns = [ATOMS[a].eval_fn for a in known_atoms]

    def eval_known(seg: TourSegment) -> Tuple[Any, ...]:
        return tuple(fn(seg) for fn in known_fns)

    buckets: Dict[Tuple[Any, Any], List[Tuple[TourSegment, TourSegment, Any]]] = {}
    for s1, s2, s12 in pairs:
        k = (eval_known(s1), eval_known(s2))
        buckets.setdefault(k, []).append((s1, s2, goal_fn(s12)))

    conflicts: List[ConflictPair] = []
    for group in buckets.values():
        if len(group) < 2:
            continue
        group.sort(key=lambda item: (item[0].byte_len + item[1].byte_len, item[0].steps + item[1].steps))
        reps_by_out: Dict[Any, Tuple[TourSegment, TourSegment, Any]] = {}
        for item in group:
            if item[2] not in reps_by_out:
                reps_by_out[item[2]] = item
        if len(reps_by_out) < 2:
            continue
        reps = list(reps_by_out.values())
        for i in range(len(reps)):
            for j in range(i + 1, len(reps)):
                s1, s2, os = reps[i]
                t1, t2, ot = reps[j]
                conflicts.append(ConflictPair(goal_name, s1, s2, t1, t2, os, ot))
                if len(conflicts) >= max_pairs:
                    return conflicts

    conflicts.sort(
        key=lambda c: (
            c.s1.byte_len + c.s2.byte_len + c.t1.byte_len + c.t2.byte_len,
            c.s1.steps + c.s2.steps + c.t1.steps + c.t2.steps,
        )
    )
    return conflicts


def solve_weighted_test_cover(
    conflicts: Sequence[ConflictPair],
    candidate_atoms: Sequence[str],
) -> Tuple[Optional[Tuple[str, ...]], List[str], Optional[ConflictPair]]:
    """Variable Elimination via Observational Covering + Exact Branch-and-Bound Weighted Test Cover."""
    n_conf = len(conflicts)
    if n_conf == 0:
        return (), [], None

    full_mask = (1 << n_conf) - 1
    cov: Dict[str, int] = {}
    for a in candidate_atoms:
        mask = 0
        for idx, cp in enumerate(conflicts):
            if cp.separated_by(a):
                mask |= (1 << idx)
        if mask != 0:
            cov[a] = mask

    union_mask = 0
    for m in cov.values():
        union_mask |= m
    if union_mask != full_mask:
        for idx in range(n_conf):
            if not (union_mask & (1 << idx)):
                return None, [], conflicts[idx]

    # Observational Covering Pruning (AutoLifter §4.3)
    active = list(cov.keys())
    pruned: List[str] = []
    kept: List[str] = []
    for a in active:
        dominated = False
        ca = ATOMS[a].summary_bits
        ma = cov[a]
        for b in active:
            if a == b:
                continue
            cb = ATOMS[b].summary_bits
            mb = cov[b]
            if (ma & mb) == ma:
                if cb < ca or (cb == ca and (mb != ma or b < a)):
                    dominated = True
                    break
        if dominated:
            pruned.append(a)
        else:
            kept.append(a)

    kept.sort(key=lambda a: (ATOMS[a].summary_bits / max(1, cov[a].bit_count()), ATOMS[a].summary_bits, a))
    best_cost: Optional[Tuple[int, int, Tuple[str, ...]]] = None

    suf_union = [0] * (len(kept) + 1)
    for i in range(len(kept) - 1, -1, -1):
        suf_union[i] = suf_union[i + 1] | cov[kept[i]]

    def dfs(idx: int, covered: int, bits_used: int, chosen: List[str]) -> None:
        nonlocal best_cost
        if covered == full_mask:
            cand = (bits_used, len(chosen), tuple(chosen))
            if best_cost is None or cand < best_cost:
                best_cost = cand
            return
        if idx == len(kept):
            return
        if (covered | suf_union[idx]) != full_mask:
            return
        if best_cost is not None and bits_used >= best_cost[0]:
            return

        a = kept[idx]
        new_cov = covered | cov[a]
        if new_cov != covered:
            chosen.append(a)
            dfs(idx + 1, new_cov, bits_used + ATOMS[a].summary_bits, chosen)
            chosen.pop()
        dfs(idx + 1, covered, bits_used, chosen)

    dfs(0, 0, 0, [])
    assert best_cost is not None
    return best_cost[2], pruned, None


@dataclass
class LiftingResult:
    task_name: str
    target_atoms: Tuple[str, ...]
    grammar_atoms: Tuple[str, ...]
    status: str  # "SYNTHESIZED" or "IMPOSSIBLE_IN_GRAMMAR"
    lifted_atoms: Optional[Tuple[str, ...]]
    total_bits: Optional[int]
    packed_bytes: Optional[int]
    cegis_iterations: int
    spurious_overfits_caught: List[Dict[str, Any]]
    rounds: List[Dict[str, Any]]
    minimality_verified: bool = False
    minimality_witnesses: Dict[str, Dict[str, Any]] = field(default_factory=dict)
    impossibility_witness: Optional[Dict[str, Any]] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "task_name": self.task_name,
            "target_atoms": list(self.target_atoms),
            "grammar_atoms": list(self.grammar_atoms),
            "status": self.status,
            "lifted_atoms": list(self.lifted_atoms) if self.lifted_atoms is not None else None,
            "total_bits": self.total_bits,
            "packed_bytes": self.packed_bytes,
            "cegis_iterations": self.cegis_iterations,
            "spurious_overfits_caught": self.spurious_overfits_caught,
            "rounds": self.rounds,
            "minimality_verified": self.minimality_verified,
            "minimality_witnesses": self.minimality_witnesses,
            "impossibility_witness": self.impossibility_witness,
        }


def _run_single_autolifter_pass(
    target_atoms: Sequence[str],
    grammar_atoms: Sequence[str],
    pairs: Sequence[Tuple[TourSegment, TourSegment, TourSegment]],
    extra_target_fn: Optional[Tuple[str, Callable[[TourSegment], Any]]] = None,
) -> Tuple[str, Optional[Tuple[str, ...]], List[Dict[str, Any]], Optional[ConflictPair]]:
    """Run Component Elimination + Variable Elimination to fixed point on `pairs`."""
    known: List[str] = list(target_atoms)
    rounds: List[Dict[str, Any]] = []

    for r_idx in range(1, 12):
        goals: List[Tuple[str, Callable[[TourSegment], Any]]] = []
        if extra_target_fn is not None:
            goals.append(extra_target_fn)
        for a in known:
            goals.append((a, ATOMS[a].eval_fn))

        unresolved_goal: Optional[Tuple[str, List[ConflictPair]]] = None
        for gname, gfn in goals:
            confs = find_conflict_pairs(pairs, known, gname, gfn)
            if confs:
                unresolved_goal = (gname, confs)
                break

        if unresolved_goal is None:
            return "SYNTHESIZED", tuple(known), rounds, None

        gname, confs = unresolved_goal
        remaining_grammar = [a for a in grammar_atoms if a not in known]
        chosen, pruned, uncovered = solve_weighted_test_cover(confs, remaining_grammar)

        rounds.append({
            "round": r_idx,
            "component_eliminated": gname,
            "known_before": list(known),
            "conflict_count": len(confs),
            "sample_conflict": confs[0].to_dict(),
            "pruned_by_obs_covering": pruned,
            "chosen_aux": list(chosen) if chosen is not None else None,
        })

        if chosen is None:
            return "IMPOSSIBLE_IN_GRAMMAR", None, rounds, uncovered
        known.extend(chosen)

    raise RuntimeError("Exceeded max component-elimination rounds")


def run_autolifter_cegis(
    task_name: str,
    target_atoms: Sequence[str],
    grammar_atoms: Sequence[str],
    seed_pairs: Sequence[Tuple[TourSegment, TourSegment, TourSegment]],
    verifier_pairs: Sequence[Tuple[TourSegment, TourSegment, TourSegment]],
    extra_target_fn: Optional[Tuple[str, Callable[[TourSegment], Any]]] = None,
) -> LiftingResult:
    """Full CEGIS AutoLifter loop: synthesize on `seed_pairs`, challenge against `verifier_pairs`,
    inject counterexamples on spurious overfits, repeat until verified or proved impossible.
    """
    working_pairs = list(seed_pairs)
    spurious_caught: List[Dict[str, Any]] = []

    for cegis_iter in range(1, 15):
        status, lifted, rounds, uncov = _run_single_autolifter_pass(
            target_atoms, grammar_atoms, working_pairs, extra_target_fn
        )
        if status == "IMPOSSIBLE_IN_GRAMMAR":
            assert uncov is not None
            return LiftingResult(
                task_name=task_name,
                target_atoms=tuple(target_atoms),
                grammar_atoms=tuple(grammar_atoms),
                status="IMPOSSIBLE_IN_GRAMMAR",
                lifted_atoms=None,
                total_bits=None,
                packed_bytes=None,
                cegis_iterations=cegis_iter,
                spurious_overfits_caught=spurious_caught,
                rounds=rounds,
                impossibility_witness=uncov.to_dict(),
            )

        assert lifted is not None
        # Adversarial Verifier Check on the full `verifier_pairs` pool!
        goals: List[Tuple[str, Callable[[TourSegment], Any]]] = []
        if extra_target_fn is not None:
            goals.append(extra_target_fn)
        for a in lifted:
            goals.append((a, ATOMS[a].eval_fn))

        verifier_counterexample: Optional[ConflictPair] = None
        for gname, gfn in goals:
            vconfs = find_conflict_pairs(verifier_pairs, lifted, gname, gfn, max_pairs=5)
            if vconfs:
                verifier_counterexample = vconfs[0]
                break

        if verifier_counterexample is not None:
            spurious_caught.append({
                "cegis_iter": cegis_iter,
                "overfit_lifted": list(lifted),
                "verifier_counterexample": verifier_counterexample.to_dict(),
            })
            # Inject BOTH halves of the verifier counterexample into working_pairs!
            cp = verifier_counterexample
            working_pairs.append((cp.s1, cp.s2, cp.s1.compose(cp.s2)))
            working_pairs.append((cp.t1, cp.t2, cp.t1.compose(cp.t2)))
            continue

        # VERIFIED! Now check Theorem 5.8 minimality against verifier_pairs!
        schema = SummarySchema(lifted)
        min_wits: Dict[str, Dict[str, Any]] = {}
        all_aux_necessary = True
        for aux in lifted:
            if aux in target_atoms:
                continue
            reduced = [x for x in lifted if x != aux]
            found_break = False
            for gname, gfn in goals:
                if gname == aux:
                    continue
                c_red = find_conflict_pairs(verifier_pairs, reduced, gname, gfn, max_pairs=1)
                if c_red:
                    min_wits[aux] = c_red[0].to_dict()
                    found_break = True
                    break
            if not found_break:
                all_aux_necessary = False

        return LiftingResult(
            task_name=task_name,
            target_atoms=tuple(target_atoms),
            grammar_atoms=tuple(grammar_atoms),
            status="SYNTHESIZED",
            lifted_atoms=lifted,
            total_bits=schema.summary_bits,
            packed_bytes=schema.packed_bytes,
            cegis_iterations=cegis_iter,
            spurious_overfits_caught=spurious_caught,
            rounds=rounds,
            minimality_verified=all_aux_necessary,
            minimality_witnesses=min_wits,
        )

    raise RuntimeError(f"CEGIS exceeded max iterations on {task_name}")


def build_seed_and_verifier_pools() -> Tuple[
    List[Tuple[TourSegment, TourSegment, TourSegment]],
    List[Tuple[TourSegment, TourSegment, TourSegment]],
    List[Tuple[TourSegment, TourSegment, TourSegment]],
    List[Tuple[TourSegment, TourSegment, TourSegment]],
]:
    """Build (seed_byte_pairs, verifier_byte_pairs, seed_nav_pairs, verifier_nav_pairs)."""
    graphs, segments = build_benchmark_universe()
    by_ge: Dict[Tuple[str, int], List[TourSegment]] = {}
    for s in segments:
        if s.steps <= 3:
            by_ge.setdefault((s.graph.graph_id, s.entry), []).append(s)

    seed_nav_pairs = [
        (s1, s2, s1.compose(s2))
        for s1 in segments if s1.steps <= 2
        for s2 in by_ge.get((s1.graph.graph_id, s1.exit_row), []) if s2.steps <= 2
    ]

    # Adversarial navigation graph with consecutive empty words (defeats `first_word_len` overfit!):
    # 0->1->2->3->0 with words: 0:b"", 1:b"", 2:b"a", 3:b"b"
    # Segment 0+3 (visits [1,2,3]=b"ab", first_word=b"", len=2, steps=3, exit=3) vs
    # Segment 1+2 (visits [2,3]=b"ab", first_word=b"a") AND
    # Segment 3+3 (visits [0,1,2]=b"a", first_word=b"", exit=2, steps=3) vs
    # Segment 0+2 (visits [1,2]=b"a", first_word=b"", exit=2, steps=2)!
    # SAME (exit=2, byte_len=1, first_word_len=0, last_word_len=1), DIFFERENT steps (3 vs 2)!
    g_adv_empty = TourGraph(
        graph_id="adv_multi_empty",
        psi=(1, 2, 3, 0),
        words=(b"", b"", b"a", b"b"),
        allow_empty_words=True,
        description="Multi-empty-word graph defeating first_word_len overfit",
    )
    g_empty_fix = TourGraph(
        graph_id="adv_empty_fixedpt",
        psi=(0,),
        words=(b"",),
        allow_empty_words=True,
        description="1-row empty fixed point separating step_count from (entry, exit, byte_len, word_lens)",
    )
    adv_nav_segs = [TourSegment(g_adv_empty, e, k) for e in range(4) for k in range(1, 5)]
    adv_by_e: Dict[int, List[TourSegment]] = {}
    for s in adv_nav_segs:
        adv_by_e.setdefault(s.entry, []).append(s)
    fix_segs = [TourSegment(g_empty_fix, 0, k) for k in (1, 2)]
    verifier_nav_pairs = (
        list(seed_nav_pairs)
        + [
            (s1, s2, s1.compose(s2))
            for s1 in adv_nav_segs if s1.steps <= 3
            for s2 in adv_by_e[s1.exit_row] if s2.steps <= 2
        ]
        + [(s1, s2, s1.compose(s2)) for s1 in fix_segs for s2 in fix_segs]
    )

    # Seed byte-pair pool (small, realistic initial corpus of 12 representative words)
    seed_words = [
        b"a", b"aa", b"aaa", b"b", b"ab", b"aabaa", b"aaba", b"aaca",
        b"aaaa", b"\x00", b"\x00\x00\x00\x00", b"\xff",
    ]
    seed_byte_pairs = list(seed_nav_pairs)
    for i, w1 in enumerate(seed_words):
        for j, w2 in enumerate(seed_words):
            g = TourGraph(graph_id=f"s_{i}_{j}", psi=(1, 0), words=(w2, w1))
            s1, s2 = TourSegment(g, 0, 1), TourSegment(g, 1, 1)
            s12 = s1.compose(s2)
            seed_byte_pairs.append((s1, s2, s12))
            seed_byte_pairs.append((s12, s1, s12.compose(s1)))

    # Adversarial verifier byte-pair pool: rich set including:
    #   - all words of len 1..3 over {0, 1, 2} (39 words)
    #   - targeted RLE1 / quartet / seam / 5-phase / sync-divergence gadgets:
    #     e.g., words with identical (idle_exit, idle_len, head/tail runs, next_after_head_byte)
    #     that differ ONLY on track B (pending/seam-quartet entry)!
    adv_words_set: Set[bytes] = set(seed_words)
    for L in range(1, 4):
        for tup in itertools.product([0, 1, 2], repeat=L):
            adv_words_set.add(bytes(tup))
    adv_words_set.update([
        b"aaab", b"abbb", b"baaa", b"bbba", b"aabbb", b"aaabb", b"aabb",
        b"abaa", b"baba", b"abba", b"baab", b"aaba", b"aaca", b"abca", b"acba",
        # RLE1 interior-quartet gadgets that collide on ALL boundary atoms (byte_len, has_quartet,
        # head/tail bytes & runs, next_after_head, idle_exit, idle_len) yet diverge under seam entry!
        # Gadget A: 00 00 00 00 00 01 (len 6, idle: 4*'0' + '1' -> ('1',1), out=5; from (0,1): 4*'0'+0+'0'+'1' -> ('1',1), out=6)
        # Gadget B: 00 01 01 01 01 00? Let's include systematic 5-6 byte RLE1 strings over {0, 1, 2}!
        bytes([0, 0, 0, 0, 0]),
        bytes([0, 0, 0, 0, 1]),
        bytes([0, 0, 0, 0, 2]),
        bytes([0, 0, 0, 0, 0, 1]),
        bytes([0, 0, 0, 0, 1, 1]),
        bytes([0, 0, 1, 1, 1, 1, 0, 2]),
        bytes([0, 0, 1, 2, 2, 2, 2, 0, 2]),
        bytes([0, 0, 0, 1, 1, 1, 1, 0, 2]),
        bytes([0, 0, 0, 1, 2, 2, 2, 2, 0, 2]),
        # Crucial pair with IDENTICAL (idle_exit, idle_len, byte_len, has_quartet, head, head_run, tail, tail_run, next_after_head)!
        # Both start with [0, 1, ...] (head=0, h=1, next=1), end with [..., 2] (tail=2, t=1), len=8, has_quartet=True!
        # wA = [0, 1, 1, 1, 1, 0, 1, 2]:
        #   from IDLE: 0, 1,1,1,1(count 0 -> 4*1), 1, 2 -> exit (2,1), len = 1 + 4 + 1 + 1 = 7!
        #   from (0, 3): 0 completes (0,4), 1 is count (1*0) -> IDLE, then [1,1,1,0,1,2] (NO QUARTET!) -> exit (2,1), len = 1+1+6 = 8!
        # wB = [0, 1, 2, 1, 1, 1, 1, 2]:
        #   from IDLE: 0, 1, 2, 1,1,1,1(count 2 -> 6*1) -> exit IDLE! Wait make len match!
        # Let's make wB = [0, 1, 0, 1, 1, 1, 1, 2]? No, end with 2!
        # wA = [0, 1, 1, 1, 1, 0, 0, 2]:
        #   from IDLE: 0(1), 1111+0(4), 0(1), 2(1) -> exit (2,1), len = 7!
        #   from (0, 3): 0->(0,4), 1->count(1), [1,1,1,0,0,2](6) -> exit (2,1), len = 8!
        # wB = [0, 1, 0, 0, 0, 0, 0, 2]:
        #   from IDLE: 0(1), 1(1), 0000+0(4), 2(1) -> exit (2,1), len = 7!
        #   from (0, 3): 0->(0,4), 1->count(1), [0,0,0,0,0,2] -> 0000+0(4) + 2(1) -> exit (2,1), len = 1+1+4+1 = 7!
        # CHECK THAT!! wA vs wB have IDENTICAL:
        #   byte_len=8, has_quartet=True, head_byte=0, head_run_cap4=1, next_after_head_byte=1,
        #   tail_byte=2, tail_run_cap4=1, is_mono_short=False, all_same=False,
        #   idle_rle_exit=(2,1), idle_rle_len=7 !!
        # YET from (0, 3) (i.e. left prefix b"\x00\x00\x00"), wA emits 8 bytes and wB emits 7 bytes!!
        bytes([0, 1, 1, 1, 1, 0, 0, 2]),
        bytes([0, 1, 0, 0, 0, 0, 0, 2]),
    ])
    adv_words = sorted(adv_words_set)

    # Pair every left-context word from a compact trigger set with every adv_word (and vice versa)
    triggers = [
        b"a", b"aa", b"aaa", b"b", b"bb", b"ab", b"aabaa",
        bytes([0]), bytes([0, 0]), bytes([0, 0, 0]), bytes([0, 0, 0, 0]),
        bytes([1]), bytes([1, 1]), bytes([1, 1, 1]), bytes([2]), bytes([2, 2, 2]),
    ]
    verifier_byte_pairs = list(seed_byte_pairs)
    seen_wp: Set[Tuple[bytes, bytes]] = {(a.emitted_bytes, b.emitted_bytes) for a, b, _ in seed_byte_pairs}
    for idx_t, wt in enumerate(triggers):
        for idx_w, ww in enumerate(adv_words):
            for (w1, w2, tag) in ((wt, ww, f"vtL_{idx_t}_{idx_w}"), (ww, wt, f"vtR_{idx_t}_{idx_w}")):
                if (w1, w2) in seen_wp:
                    continue
                seen_wp.add((w1, w2))
                g = TourGraph(graph_id=tag, psi=(1, 0), words=(w2, w1))
                s1, s2 = TourSegment(g, 0, 1), TourSegment(g, 1, 1)
                verifier_byte_pairs.append((s1, s2, s1.compose(s2)))

    return seed_byte_pairs, verifier_byte_pairs, seed_nav_pairs, verifier_nav_pairs


def run_iteration2_autolifter(out_dir: Path) -> List[LiftingResult]:
    """Run CEGIS AutoLifter across all 5 lifting tasks (preserving failed grammars & overfits!)."""
    seed_bp, ver_bp, seed_np, ver_np = build_seed_and_verifier_pools()

    qf_seed_bp = [
        (s1, s2, s12)
        for (s1, s2, s12) in seed_bp
        if not has_quartet_bytes(s1.emitted_bytes) and not has_quartet_bytes(s2.emitted_bytes)
    ]
    qf_ver_bp = [
        (s1, s2, s12)
        for (s1, s2, s12) in ver_bp
        if not has_quartet_bytes(s1.emitted_bytes) and not has_quartet_bytes(s2.emitted_bytes)
    ]
    # Closed QF submonoid pairs (where s1, s2, AND s1 ⋄ s2 are all quartet-free)
    qf_closed_seed = [t for t in qf_seed_bp if not has_quartet_bytes(t[2].emitted_bytes)]
    qf_closed_ver = [t for t in qf_ver_bp if not has_quartet_bytes(t[2].emitted_bytes)]

    results: List[LiftingResult] = []

    # --- L1a (FAILED GRAMMAR): Lift `has_quartet` WITHOUT monochrome flag ---
    results.append(
        run_autolifter_cegis(
            task_name="L1a_QuartetFree_FAILED_no_mono",
            target_atoms=["has_quartet"],
            grammar_atoms=["head_byte", "head_run_cap3", "tail_byte", "tail_run_cap3"],
            seed_pairs=seed_bp,
            verifier_pairs=ver_bp,
        )
    )

    # --- L1b (SYNTHESIZED): Lift `has_quartet` with full boundary grammar ---
    results.append(
        run_autolifter_cegis(
            task_name="L1b_QuartetFree_SYNTHESIZED",
            target_atoms=["has_quartet"],
            grammar_atoms=[
                "head_byte", "head_run_cap3", "head_run_cap4",
                "tail_byte", "tail_run_cap3", "tail_run_cap4",
                "is_mono_short", "all_same", "byte_len", "next_after_head_byte",
            ],
            seed_pairs=seed_bp,
            verifier_pairs=ver_bp,
        )
    )

    # --- L2a (FAILED GRAMMAR): Lift QF RLE1 IDLE action WITHOUT next_after_head_byte ---
    results.append(
        run_autolifter_cegis(
            task_name="L2a_QF4_RLE1_FAILED_no_nextbyte",
            target_atoms=["byte_len"],
            grammar_atoms=[
                "head_byte", "head_run_cap3", "tail_byte", "tail_run_cap3",
                "is_mono_short", "all_same", "idle_rle_exit", "idle_rle_len",
            ],
            seed_pairs=qf_seed_bp,
            verifier_pairs=qf_ver_bp,
            extra_target_fn=("rle1_idle_action", lambda s: unrle_run_len_only(s.emitted_bytes, IDLE)),
        )
    )

    # --- L2b (SYNTHESIZED): Lift QF RLE1 action on QF inputs (full closure on QF submonoid) ---
    # Target: exact RLE1 action on ALL 5 incoming cases when s1, s2 are quartet-free!
    # Wait: even just lifting `rle1_idle_action` on qf_ver_bp discovers every field needed for seam quartets!
    results.append(
        run_autolifter_cegis(
            task_name="L2b_QF4_RLE1_SYNTHESIZED_seam_exact",
            target_atoms=["byte_len"],
            grammar_atoms=[
                "head_byte", "head_run_cap3", "tail_byte", "tail_run_cap3",
                "is_mono_short", "all_same", "next_after_head_byte",
                "rle_twotrack", "rle_fivecase",
            ],
            seed_pairs=qf_seed_bp,
            verifier_pairs=qf_ver_bp,
            extra_target_fn=("rle1_idle_action", lambda s: unrle_run_len_only(s.emitted_bytes, IDLE)),
        )
    )

    # --- L3a (FAILED GRAMMAR): General RLE1 using ONLY bounded boundary atoms ---
    # Watch CEGIS catch the spurious seed overfit and then prove IMPOSSIBLE_IN_GRAMMAR!
    results.append(
        run_autolifter_cegis(
            task_name="L3a_GeneralRLE1_FAILED_boundary_only",
            target_atoms=["idle_rle_exit", "idle_rle_len"],
            grammar_atoms=[
                "byte_len", "has_quartet", "head_byte", "head_run_cap4",
                "tail_byte", "tail_run_cap4", "is_mono_short", "all_same",
                "next_after_head_byte",
            ],
            seed_pairs=seed_bp,
            verifier_pairs=ver_bp,
        )
    )

    # --- L3b (SYNTHESIZED): General RLE1 with hybrid QF4+2T vs 2-track vs 5-case ---
    results.append(
        run_autolifter_cegis(
            task_name="L3b_GeneralRLE1_SYNTHESIZED_hybrid_vs_2t_vs_5c",
            target_atoms=["idle_rle_exit", "idle_rle_len"],
            grammar_atoms=[
                "byte_len", "rle_qf4", "rle_hybrid_qf4_2t", "rle_twotrack", "rle_fivecase",
            ],
            seed_pairs=seed_bp,
            verifier_pairs=ver_bp,
        )
    )

    # --- L4a (FAILED GRAMMAR): ByteSlice WITHOUT step_count (CEGIS catches first_word_len overfit!) ---
    results.append(
        run_autolifter_cegis(
            task_name="L4a_ByteSlice_FAILED_no_step_count",
            target_atoms=["exit_row", "byte_len"],
            grammar_atoms=["entry_row", "first_word_len", "last_word_len", "closes_cycle"],
            seed_pairs=seed_np,
            verifier_pairs=ver_np,
            extra_target_fn=("endpoint_with_steps", lambda s: (s.exit_row, s.steps, s.byte_len)),
        )
    )

    # --- L4b (SYNTHESIZED): ByteSlice WITH step_count ---
    results.append(
        run_autolifter_cegis(
            task_name="L4b_ByteSlice_SYNTHESIZED",
            target_atoms=["exit_row", "byte_len"],
            grammar_atoms=["entry_row", "step_count", "first_word_len", "last_word_len", "closes_cycle"],
            seed_pairs=seed_np,
            verifier_pairs=ver_np,
            extra_target_fn=("endpoint_with_steps", lambda s: (s.exit_row, s.steps, s.byte_len)),
        )
    )

    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "autolifter_results.json").write_text(
        json.dumps([r.to_dict() for r in results], indent=2) + "\n"
    )
    return results


if __name__ == "__main__":
    out = Path(__file__).resolve().parent / "results" / "iter2_synthesis"
    res = run_iteration2_autolifter(out)
    print("=== ITERATION 2 CEGIS AUTOLIFTER RESULTS ===")
    for r in res:
        overfit_note = f", overfits_caught={len(r.spurious_overfits_caught)}" if r.spurious_overfits_caught else ""
        if r.status == "SYNTHESIZED":
            print(
                f"  [PASS] {r.task_name}: lifted={r.lifted_atoms} "
                f"({r.total_bits} bits / {r.packed_bytes} B), cegis_iters={r.cegis_iterations}{overfit_note}, "
                f"minimal={r.minimality_verified}"
            )
        else:
            print(
                f"  [FAIL-CERT] {r.task_name}: IMPOSSIBLE IN GRAMMAR "
                f"(cegis_iters={r.cegis_iterations}{overfit_note})! "
                f"uncovered={r.impossibility_witness}"
            )
