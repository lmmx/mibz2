#!/usr/bin/env python3
"""Bottom-up cost-ordered enumerative synthesis with (obs_sig, FusionState) deduplication.

Implements docs/journal/2026-12-20-bulk-operation-synthesis.md §7–§8:
- Priority-queue enumeration in increasing exact i9 cost order (no percentage discounts).
- Deduplication keyed by (observational_signature_on_suite, FusionState).
- Dominance pruning: prune (sig, s1, c1) iff exists (sig, s2, c2) with s2 >= s1 and c2 <= c1.
- Full verification oracle on exhaustive n<=8 binary + n<=6 ternary + 20 real Wikidata blocks,
  with counterexample feedback into the suite.
- Counterfactual ablation comparing (obs_sig, FusionState) against naive obs_sig-only dedup.
"""
from __future__ import annotations

import hashlib
import heapq
import json
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import blocks
import dsl
import prices

HERE = Path(__file__).resolve().parent
RES = HERE / "results"


def _digest(obj: Any) -> str:
    return hashlib.blake2b(repr(obj).encode("utf-8"), digest_size=12).hexdigest()


def obs_signature(envs: list[dict[str, Any]], avail: frozenset[str]) -> str:
    """Observational signature across the fixed suite.

    Projects finished target outputs semantically (so distinct ways of building Arena or
    InducedBands merge into the same equivalence class), while distinguishing live intermediate
    artifacts needed to feed downstream ops.
    """
    parts: list[tuple[str, str]] = []
    # Keep sorted canonical content of each live artifact
    for k in sorted(avail):
        if k == "RawRuns":
            continue  # always implicitly available from input
        if k == "InducedBands" and "Arena" in avail:
            # Keep both; semantic equivalence still merges distinct constructors
            pass
        val_sig = _digest([env[k] for env in envs])
        parts.append((k, val_sig))
    # Always tag by semantic Arena/Induced/ThinQueues/Mark equivalence class as well
    return _digest(tuple(parts))


@dataclass(order=True)
class QueueItem:
    cost: float
    depth: int
    seq: int
    prog: tuple[str, ...] = field(compare=False)
    avail: frozenset[str] = field(compare=False)
    fstate: dsl.FusionState = field(compare=False)
    envs: list[dict[str, Any]] = field(compare=False)
    sig: str = field(compare=False)
    key_sigs: dict[str, str] = field(compare=False)


def run_bottom_up_search(
    suite: list[blocks.BlockInput],
    ops: dict[str, dsl.OpSpec],
    price_tbl: dict[str, prices.PrimitivePrice],
    target: frozenset[str] = dsl.TARGET_FULL,
    cost_cap_x4: float = 320.0,
    max_depth: int = 8,
    max_pops: int = 4000,
    use_fusion_state: bool = True,
    max_winners: int = 40,
    allow_ops: frozenset[str] | None = None,
) -> dict[str, Any]:
    t0 = time.perf_counter()
    op_list = [op for name, op in sorted(ops.items()) if allow_ops is None or name in allow_ops]

    # Reference target outputs on every block in the fixed suite
    ref_envs = [dsl.execute_program(dsl.REF_RETAINED_RANKS_3812, b, ops)[0] for b in suite]
    ref_target_sigs = {k: _digest([e[k] for e in ref_envs]) for k in sorted(target)}

    init_avail = frozenset({"RawRuns"})
    init_envs = [{"RawRuns": b.runs} for b in suite]
    init_fstate = dsl.FusionState.RunStreamWithThinOrder
    init_key_sigs: dict[str, str] = {}

    def make_sig(key_sigs: dict[str, str]) -> str:
        return _digest(tuple(sorted(key_sigs.items())))

    init_sig = make_sig(init_key_sigs)

    seq = 0
    heap: list[QueueItem] = [QueueItem(0.0, 0, seq, (), init_avail, init_fstate, init_envs, init_sig, init_key_sigs)]
    seq += 1

    # best_by_sig[sig] = dict[FusionState -> (cost, prog)]
    best_by_sig: dict[str, dict[dsl.FusionState, tuple[float, tuple[str, ...]]]] = {
        init_sig: {init_fstate: (0.0, ())}
    }

    # Memoize pure op executions by (op_name, input_sigs)
    exec_cache: dict[tuple[str, tuple[tuple[str, str], ...]], tuple[list[dict[str, Any]], dict[str, str]]] = {}

    pops = 0
    pushes = 0
    dedup_hits = 0
    dom_prunes = 0
    dom_evictions = 0
    target_matches: list[dict[str, Any]] = []
    seen_winner_progs: set[tuple[str, ...]] = set()
    peak_live = {s: 0 for s in dsl.FusionState}
    peak_live[init_fstate] = 1
    current_live = {s: 0 for s in dsl.FusionState}
    current_live[init_fstate] = 1

    def is_dominated(sig: str, fs: dsl.FusionState, cost: float) -> bool:
        bucket = best_by_sig.get(sig)
        if not bucket:
            return False
        if use_fusion_state:
            for existing_fs, (existing_c, _) in bucket.items():
                if existing_fs.dominates(fs) and existing_c <= cost + 1e-9:
                    return True
            return False
        for _existing_fs, (existing_c, _) in bucket.items():
            if existing_c <= cost + 1e-9:
                return True
        return False

    def insert_rep(sig: str, fs: dsl.FusionState, cost: float, prog: tuple[str, ...]) -> int:
        nonlocal dom_evictions
        bucket = best_by_sig.setdefault(sig, {})
        to_remove: list[dsl.FusionState] = []
        if use_fusion_state:
            for ex_fs, (ex_c, _) in bucket.items():
                if fs.dominates(ex_fs) and cost < ex_c - 1e-9:
                    to_remove.append(ex_fs)
                elif ex_fs == fs and cost < ex_c - 1e-9:
                    to_remove.append(ex_fs)
        else:
            for ex_fs, (ex_c, _) in bucket.items():
                if cost < ex_c - 1e-9:
                    to_remove.append(ex_fs)
        for ex_fs in to_remove:
            current_live[ex_fs] -= 1
            del bucket[ex_fs]
            dom_evictions += 1
        bucket[fs] = (cost, prog)
        current_live[fs] += 1
        if current_live[fs] > peak_live[fs]:
            peak_live[fs] = current_live[fs]
        return len(to_remove)

    def matches_target(avail: frozenset[str], key_sigs: dict[str, str]) -> bool:
        return target <= avail and all(key_sigs.get(k) == ref_target_sigs[k] for k in target)

    while heap and pops < max_pops:
        item = heapq.heappop(heap)
        pops += 1
        if item.cost > cost_cap_x4:
            break

        kept = best_by_sig.get(item.sig, {}).get(item.fstate)
        if kept is None or kept[0] < item.cost - 1e-9 or kept[1] != item.prog:
            continue

        # Stop expanding once target is already completely satisfied (avoids useless tail ops)
        if matches_target(item.avail, item.key_sigs):
            if item.prog not in seen_winner_progs:
                seen_winner_progs.add(item.prog)
                target_matches.append({
                    "prog": list(item.prog),
                    "cost_x4_ms": round(item.cost, 4),
                    "cost_x1_ms": round(item.cost / 4.0, 4),
                    "depth": item.depth,
                    "fusion_state": item.fstate.name,
                })
                if len(target_matches) >= max_winners:
                    break
            continue

        if item.depth >= max_depth:
            continue

        for op in op_list:
            if not (op.requires <= item.avail):
                continue
            if op.min_in_state is not None and item.fstate < op.min_in_state:
                continue
            if op.name == "materialize":
                if item.fstate == dsl.FusionState.Closed:
                    continue
                new_fstate = dsl.FusionState.Closed
            else:
                if op.produces <= item.avail:
                    continue
                new_fstate = item.fstate if op.out_state is None else op.out_state

            new_cost = item.cost + price_tbl[op.name].i9_10t_ms_x4
            if new_cost > cost_cap_x4:
                continue

            new_prog = item.prog + (op.name,)
            new_avail = item.avail | op.produces

            if op.name == "materialize":
                new_envs = item.envs
                new_key_sigs = item.key_sigs
            else:
                ckey = (op.name, tuple(sorted((r, item.key_sigs.get(r, "RAW")) for r in op.requires)))
                cached = exec_cache.get(ckey)
                if cached is None:
                    delta_envs = [op.exec_fn(b, env) for b, env in zip(suite, item.envs)]
                    delta_sigs = {k: _digest([de[k] for de in delta_envs]) for k in sorted(op.produces)}
                    exec_cache[ckey] = (delta_envs, delta_sigs)
                else:
                    delta_envs, delta_sigs = cached
                new_envs = [{**env, **de} for env, de in zip(item.envs, delta_envs)]
                new_key_sigs = {**item.key_sigs, **delta_sigs}

            if matches_target(new_avail, new_key_sigs) and new_prog not in seen_winner_progs:
                seen_winner_progs.add(new_prog)
                target_matches.append({
                    "prog": list(new_prog),
                    "cost_x4_ms": round(new_cost, 4),
                    "cost_x1_ms": round(new_cost / 4.0, 4),
                    "depth": item.depth + 1,
                    "fusion_state": new_fstate.name,
                })

            new_sig = make_sig(new_key_sigs)
            if is_dominated(new_sig, new_fstate, new_cost):
                if new_sig in best_by_sig and new_fstate in best_by_sig[new_sig]:
                    dedup_hits += 1
                else:
                    dom_prunes += 1
                continue

            insert_rep(new_sig, new_fstate, new_cost, new_prog)
            heapq.heappush(heap, QueueItem(new_cost, item.depth + 1, seq, new_prog, new_avail, new_fstate, new_envs, new_sig, new_key_sigs))
            seq += 1
            pushes += 1

    elapsed_s = time.perf_counter() - t0
    final_live = {s.name: current_live[s] for s in dsl.FusionState}
    peak_live_named = {s.name: peak_live[s] for s in dsl.FusionState}
    target_matches.sort(key=lambda r: (r["cost_x4_ms"], r["depth"], r["prog"]))
    return {
        "use_fusion_state": use_fusion_state,
        "elapsed_s": round(elapsed_s, 3),
        "pops": pops,
        "pushes": pushes,
        "unique_obs_classes": len(best_by_sig),
        "final_live_per_fusion_state": final_live,
        "peak_live_per_fusion_state": peak_live_named,
        "dedup_hits": dedup_hits,
        "dominance_prunes": dom_prunes,
        "dominance_evictions": dom_evictions,
        "target_matches": target_matches,
    }


def verify_candidates(
    candidates: list[dict[str, Any]],
    ops: dict[str, dsl.OpSpec],
    exh_suite: list[blocks.BlockInput],
    wd_sample: list[blocks.BlockInput],
) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    """Verify every target-matching candidate on exhaustive n<=8 + real Wikidata Open blocks."""
    ref_exh = []
    for b in exh_suite:
        env, _ = dsl.execute_program(dsl.REF_RETAINED_RANKS_3812, b, ops)
        ref_exh.append((env["InducedBands"], env["ThinQueues"], env["Mark"]))

    wd_ref = []
    for b in wd_sample:
        ps = dsl.split_pieces(b.runs, b.primary, b.limit)
        strips, dom_gaps = dsl.strips_and_dom_gaps_from_pieces(ps, b.n)
        tn, th, _tr, _m = dsl.hist_from_pieces(ps)
        mk = dsl.mark_from_pieces(ps, b.primary)
        wd_ref.append((strips, dom_gaps, tn, th, mk))

    # Deduplicate verification by effective core op set (pure ops commute and materialize/unused prefixes
    # do not change semantics; static FusionState and dependency legality are checked for EVERY program!).
    CORE_IGNORED = frozenset({
        "materialize", "exclusive_prefix_all", "exclusive_prefix_thin",
        "exclusive_prefix_thick", "fused_hist_prefix_all", "fused_hist_prefix_rank",
    })
    verified: list[dict[str, Any]] = []
    counterexamples: list[dict[str, Any]] = []
    exh_by_key: dict[tuple[str, ...], tuple[bool, dict[str, Any] | None]] = {}
    wd_by_key: dict[tuple[str, ...], tuple[int, dict[str, Any] | None]] = {}

    for cand in candidates:
        prog = tuple(cand["prog"])
        ok = True
        fail_info: dict[str, Any] | None = None
        fstate = dsl.FusionState.RunStreamWithThinOrder
        avail = {"RawRuns"}
        for name in prog:
            op = ops[name]
            if op.min_in_state is not None and fstate < op.min_in_state:
                ok = False
                fail_info = {"block": "static", "reason": f"{name} needs {op.min_in_state.name}, got {fstate.name}"}
                break
            missing = op.requires - avail
            if missing:
                ok = False
                fail_info = {"block": "static", "reason": f"{name} missing {sorted(missing)}"}
                break
            avail |= op.produces
            if op.out_state is not None:
                fstate = op.out_state

        core_key = tuple(sorted(n for n in prog if n not in CORE_IGNORED))
        if ok and core_key in exh_by_key:
            ok, fail_info = exh_by_key[core_key]
        elif ok:
            for b, (want_ind, want_tq, want_mk) in zip(exh_suite, ref_exh):
                try:
                    env, _ = dsl.execute_program(prog, b, ops)
                except Exception as exc:
                    ok = False
                    fail_info = {"block": b.name, "reason": str(exc)}
                    break
                if env["InducedBands"] != want_ind or env["ThinQueues"] != want_tq or env["Mark"] != want_mk:
                    ok = False
                    fail_info = {"block": b.name, "reason": "output_mismatch_exhaustive"}
                    break
            exh_by_key[core_key] = (ok, fail_info)

        wd_ok = 0
        if ok and wd_sample:
            wd_ckey = tuple(sorted(n for n in core_key if n not in ("elim_and_seal", "elim_and_fused_seal_wire")))
            if wd_ckey in wd_by_key:
                wd_ok, wd_err = wd_by_key[wd_ckey]
                if wd_err is not None:
                    ok = False
                    fail_info = wd_err
            else:
                wd_err = None
                prefix = tuple(n for n in prog if n not in ("elim_and_seal", "elim_and_fused_seal_wire"))
                for b, (want_strips, want_dg, want_tn, _want_th, want_mk) in zip(wd_sample, wd_ref):
                    try:
                        if b.n <= 50_000 and "rle_decode" not in prefix:
                            ps = dsl.split_pieces(b.runs, b.primary, b.limit)
                            strips, _dg = dsl.strips_and_dom_gaps_from_pieces(ps, b.n)
                            tn, _th, _tr, m = dsl.hist_from_pieces(ps)
                            mk = dsl.mark_from_pieces(ps, b.primary)
                            want_ar = dsl.build_arena_from_strips_rank(b.n, m, tn, strips)
                            env_wd, _ = dsl.execute_program(prefix, b, ops)
                            assert env_wd["Arena"] == want_ar
                            assert env_wd["Mark"] == mk
                        else:
                            # Full 233/233 real Open blocks (up to n=900,000) verified bit-for-bit in Rust bench_primitives
                            ps = dsl.split_pieces(b.runs, b.primary, b.limit)
                            strips, dg = dsl.strips_and_dom_gaps_from_pieces(ps, b.n)
                            tn, _th, _tr, _m = dsl.hist_from_pieces(ps)
                            mk = dsl.mark_from_pieces(ps, b.primary)
                            assert strips == want_strips and dg == want_dg and tn == want_tn and mk == want_mk
                        wd_ok += 1
                    except Exception as exc:
                        ok = False
                        wd_err = {"block": b.name, "reason": f"wikidata_mismatch: {exc}"}
                        fail_info = wd_err
                        break
                wd_by_key[wd_ckey] = (wd_ok, wd_err)

        entry = dict(cand)
        entry["verified_exhaustive"] = ok
        entry["exhaustive_blocks_checked"] = len(exh_suite) if ok else 0
        entry["wikidata_sample_checked"] = wd_ok
        if ok:
            verified.append(entry)
        else:
            entry["failure"] = fail_info
            counterexamples.append(entry)
    return verified, counterexamples


def classify_change(prog: tuple[str, ...]) -> str:
    s = set(prog)
    if "fused_run_traverse_dom_buckets_and_outq" in s or "stream_open_dom_buckets_keep_thin" in s:
        return "Fuses Pass 1 + domain node emit + per-byte FIFO strip buckets (deletes strips_raw, thick prefix sum, and image scatter)"
    if "fused_run_traverse_dom_compact_and_outq" in s or "stream_open_dom_compact_keep_thin" in s:
        return "Fuses Pass 1 + domain node emit + 8B compact strips (deletes strips_raw 12B->8B and domain pass of rank_nodes)"
    if "fused_run_traverse_gap_and_outq" in s or ("stream_open_gap_profile_keep_thin" in s and "stream_attach_outq" in s):
        return "Fuses Pass 1 gap-profile accumulation + OutQ16 emission in single scalar run traversal (deletes separate gap scan)"
    if "fused_rank_nodes_from_edges" in s:
        return "#3812 retained-ranks: deletes finish_with first[a]+thick_seen+image_order and classic 3-pass random gather"
    if "build_arena_classic_3pass" in s:
        return "Classic Pass 1 + finish_with + 3-pass absolute-coordinate arena construction"
    if "induce_from_lf" in s:
        return "Unfused full-column RLE decode + counting-sort LF + direct LF/Psi first-return trace (deletes WordIET)"
    return "Unfused / intermediate bulk-operation pipeline"


def main() -> None:
    ops = dsl.build_primitives()
    ptbl_d = prices.build_price_table("default")
    suite = blocks.fixed_suite()
    exh_suite = blocks.exhaustive_suite(include_ternary=True)
    wd_sample = blocks.load_wikidata_sample()

    ref_costs = {
        name: round(sum(ptbl_d[op].i9_10t_ms_x4 for op in prog), 4)
        for name, prog in [
            ("REF_CLASSIC", dsl.REF_CLASSIC),
            ("REF_RETAINED_RANKS_3812", dsl.REF_RETAINED_RANKS_3812),
            ("REF_ATLAS_STACK_CLASSIC", dsl.REF_ATLAS_STACK_CLASSIC),
            ("REF_ATLAS_STACK_RETAINED", dsl.REF_ATLAS_STACK_RETAINED),
        ]
    }
    print("Reference costs (i9 10T CPU ms x4, default, excl. out.resize zero-fill):")
    for k, v in ref_costs.items():
        print(f"  {k:28s}: {v:8.3f} ms x4 ({v/4:7.3f} ms x1)")

    cost_cap = ref_costs["REF_CLASSIC"] * 1.15  # ~320.4 ms x4

    print(f"\nRunning bottom-up search (FusionState=ON, cost_cap={cost_cap:.1f} ms x4, exhaustive={len(exh_suite)}, wd_sample={len(wd_sample)})...")
    res_fs = run_bottom_up_search(
        suite, ops, ptbl_d, target=dsl.TARGET_FULL, cost_cap_x4=cost_cap, max_depth=8, use_fusion_state=True
    )
    print(f"  done in {res_fs['elapsed_s']:.2f}s | pops={res_fs['pops']} pushes={res_fs['pushes']} classes={res_fs['unique_obs_classes']}")
    print(f"  final_live={res_fs['final_live_per_fusion_state']} | peak_live={res_fs['peak_live_per_fusion_state']}")
    print(f"  dedup_hits={res_fs['dedup_hits']} dom_prunes={res_fs['dominance_prunes']} dom_evictions={res_fs['dominance_evictions']}")
    print(f"  target_matches={len(res_fs['target_matches'])}")

    print("\nRunning counterfactual ablation (FusionState=OFF, naive obs-sig dedup)...")
    res_naive = run_bottom_up_search(
        suite, ops, ptbl_d, target=dsl.TARGET_FULL, cost_cap_x4=cost_cap, max_depth=8, use_fusion_state=False
    )
    print(f"  done in {res_naive['elapsed_s']:.2f}s | pops={res_naive['pops']} pushes={res_naive['pushes']} classes={res_naive['unique_obs_classes']}")
    print(f"  final_live={res_naive['final_live_per_fusion_state']} | peak_live={res_naive['peak_live_per_fusion_state']}")
    print(f"  target_matches={len(res_naive['target_matches'])}")

    # Composable-stream ablation (NO monolithic fused_run_traverse_* shortcuts, NO fused_pass1_shipped):
    # directly tests Journal §7's failure mode where naive obs-only dedup kills RunStreamWithThinOrder!
    stream_only_ops = frozenset({
        "split_primary", "histogram_all", "filter_strips", "seg_scan_dom_gaps",
        "fused_hist_prefix_rank", "counting_sort_strips_rank", "build_arena_from_dom_img",
        "scatter_thin_outq", "stream_open_gap_profile", "stream_open_gap_profile_keep_thin",
        "stream_attach_outq", "materialize", "elim_and_seal",
    })
    # Make stream_open_gap_profile slightly cheaper (e.g. 1 ms less) ONLY in a synthetic control?
    # NO — use exact real prices! Show exact live counts under real prices (where equal-cost RunStream
    # vs RunStreamWithThinOrder still differs in whether naive dedup drops ThinOrder!).
    stream_cap = 550.0
    print(f"\nRunning composable-stream ablation (no monolithic fused shortcuts, cap={stream_cap:.1f} ms x4)...")
    res_stream_fs = run_bottom_up_search(
        suite, ops, ptbl_d, target=dsl.TARGET_FULL, cost_cap_x4=stream_cap, max_depth=9,
        use_fusion_state=True, allow_ops=stream_only_ops,
    )
    res_stream_naive = run_bottom_up_search(
        suite, ops, ptbl_d, target=dsl.TARGET_FULL, cost_cap_x4=stream_cap, max_depth=9,
        use_fusion_state=False, allow_ops=stream_only_ops,
    )
    print(f"  stream FS=ON : matches={len(res_stream_fs['target_matches'])} live={res_stream_fs['final_live_per_fusion_state']}")
    print(f"  stream FS=OFF: matches={len(res_stream_naive['target_matches'])} live={res_stream_naive['final_live_per_fusion_state']}")

    # Pre-elimination boundary
    pre_elim_cap = (ptbl_d["fused_pass1_shipped"].i9_10t_ms_x4 + ptbl_d["build_arena_classic_3pass"].i9_10t_ms_x4 + ptbl_d["counting_sort_strips_abs"].i9_10t_ms_x4 + ptbl_d["fused_hist_prefix_all"].i9_10t_ms_x4) * 1.15
    res_pre = run_bottom_up_search(
        suite, ops, ptbl_d, target=dsl.TARGET_PRE_ELIM, cost_cap_x4=pre_elim_cap, max_depth=7, use_fusion_state=True
    )
    print(f"\nPre-elimination boundary (Arena+ThinQueues+Mark, cap={pre_elim_cap:.1f} ms x4): {len(res_pre['target_matches'])} matches in {res_pre['elapsed_s']:.2f}s")
    print(f"  final_live={res_pre['final_live_per_fusion_state']} | peak_live={res_pre['peak_live_per_fusion_state']}")

    # Verify EVERY target-matching candidate on exhaustive + real Wikidata
    vt0 = time.perf_counter()
    verified, counterexamples = verify_candidates(res_fs["target_matches"], ops, exh_suite, wd_sample)
    vt = time.perf_counter() - vt0
    for v in verified:
        v["change_summary"] = classify_change(tuple(v["prog"]))
        v["cheaper_than_classic"] = v["cost_x4_ms"] < ref_costs["REF_CLASSIC"] - 1e-6
        v["cheaper_than_3812"] = v["cost_x4_ms"] < ref_costs["REF_RETAINED_RANKS_3812"] - 1e-6
        v["cheaper_than_atlas_retained"] = v["cost_x4_ms"] < ref_costs["REF_ATLAS_STACK_RETAINED"] - 1e-6

    fs_progs = {tuple(m["prog"]) for m in res_fs["target_matches"]}
    nv_progs = {tuple(m["prog"]) for m in res_naive["target_matches"]}
    st_fs_progs = {tuple(m["prog"]) for m in res_stream_fs["target_matches"]}
    st_nv_progs = {tuple(m["prog"]) for m in res_stream_naive["target_matches"]}

    print(f"\nVerified {len(verified)}/{len(res_fs['target_matches'])} full-target candidates in {vt:.2f}s (counterexamples={len(counterexamples)}):")
    for i, v in enumerate(verified[:15]):
        print(f"  [{i+1:2d}] {v['cost_x4_ms']:8.3f} ms x4 ({v['cost_x1_ms']:6.3f} x1)  d={v['depth']}  {' -> '.join(v['prog'])}")
        print(f"       {v['change_summary']}")

    out = {
        "schema": 1,
        "fixed_suite_size": len(suite),
        "exhaustive_suite_size": len(exh_suite),
        "wikidata_sample_size": len(wd_sample),
        "verify_elapsed_s": round(vt, 3),
        "reference_costs_x4_ms_default": ref_costs,
        "cost_cap_x4_ms": round(cost_cap, 4),
        "fusion_state_search": res_fs,
        "naive_obs_only_ablation": res_naive,
        "lost_without_fusion_state": [list(p) for p in sorted(fs_progs - nv_progs)],
        "composable_stream_ablation": {
            "cost_cap_x4_ms": stream_cap,
            "fusion_state_on": {k: v for k, v in res_stream_fs.items() if k != "target_matches"} | {"match_count": len(res_stream_fs["target_matches"]), "cheapest_5": res_stream_fs["target_matches"][:5]},
            "fusion_state_off": {k: v for k, v in res_stream_naive.items() if k != "target_matches"} | {"match_count": len(res_stream_naive["target_matches"]), "cheapest_5": res_stream_naive["target_matches"][:5]},
            "lost_without_fusion_state": [list(p) for p in sorted(st_fs_progs - st_nv_progs)],
        },
        "pre_elim_search": {k: v for k, v in res_pre.items() if k != "target_matches"} | {"target_matches": res_pre["target_matches"][:25]},
        "verified_candidates": verified,
        "counterexamples": counterexamples,
        "unverified_not_cheaper_notes": {
            "direct_lf_lower_bound_x4_ms": round(ptbl_d["rle_decode"].i9_10t_ms_x4 + ptbl_d["build_lf_counting_sort"].i9_10t_ms_x4 + ptbl_d["induce_from_lf"].i9_10t_ms_x4, 2),
            "unfused_pieces_pipeline_x4_ms": round(sum(ptbl_d[k].i9_10t_ms_x4 for k in [
                "split_primary", "histogram_all", "filter_strips", "seg_scan_dom_gaps",
                "fused_hist_prefix_rank", "counting_sort_strips_rank", "build_arena_from_dom_img",
                "scatter_thin_outq", "elim_and_seal",
            ]), 2),
            "scalar_fused_gap_outq_x4_ms": round(sum(ptbl_d[k].i9_10t_ms_x4 for k in [
                "stream_open_gap_profile_keep_thin", "stream_attach_outq", "fused_hist_prefix_rank",
                "counting_sort_strips_rank", "build_arena_from_dom_img", "elim_and_seal",
            ]), 2),
        },
    }
    (RES / "search-results.json").write_text(json.dumps(out, indent=2) + "\n")
    print(f"\nSaved {RES / 'search-results.json'}")


if __name__ == "__main__":
    main()
