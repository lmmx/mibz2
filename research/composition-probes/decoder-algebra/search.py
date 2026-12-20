"""Finite ground equality saturation with proof paths and two-pass extraction."""
from collections import defaultdict, deque
from dataclasses import asdict, dataclass
import json
import subprocess

from egraph import discover
from lane_cost import CUTS, STAGES, evidence
from calibrate import HERE, MODE, RANK, RANKED, SPLIT, calibrate, plan, require


@dataclass(frozen=True)
class Counts:
    steps: int
    visits: int
    spelled: int
    cap: int
    strip_passes: int
    codes: int
    staged: int
    conjugated: int
    lane_joins: int
    lane_raw: int


def checked_edges(w, blocks, bills=()):
    args = [str(w[k]) for k in ("steps", "tour_len", "spelled_len", "cap127", "strips", "m")]
    return subprocess.check_output([HERE / "check.sh", *args, str(blocks), *map(str, bills)], text=True)


class Ground:
    """All contexts are instantiated by Lean. No unproved context closure."""
    def __init__(self, export, record=Counts):
        self.counts = {}
        self.shapes = {}
        self.rules = defaultdict(list)

        def intern(text):
            term, shape, *numbers = text.split(",")
            ops = tuple(shape.split("."))
            require(self.shapes.setdefault(term, ops) == ops, term)
            counts = record(*map(int, numbers))
            require(self.counts.setdefault(term, counts) == counts, term)
            return term

        for line in export.splitlines():
            rule, lhs, rhs = line.split()
            a, b = intern(lhs), intern(rhs)
            self.rules[a].append((rule, b))
            self.rules[b].append(("-" + rule, a))

    def saturate(self, seed, exclude=()):
        # The least equivalence class containing seed. Each ground enode
        # enters the worklist once. Keep a shortest replay to every member.
        paths = {seed: []}
        queue = deque([seed])
        while queue:
            a = queue.popleft()
            for law, b in self.rules[a]:
                if law.lstrip("-") not in exclude and b not in paths:
                    paths[b] = paths[a] + [law]
                    queue.append(b)
        return paths


class Prices:
    """Default build, full decode. All stage deltas are CPU ms x4."""
    def __init__(self, p, cal):
        self.p = p
        self.w = cal["counts_open_x1"]
        self.stage = p.predict(plan.IdeaSpec(), MODE)["stages"]
        direct = p.predict(plan.IdeaSpec(), "10t_direct")["stages"]
        self.unfuse = sum(direct[k]["base_ms"] for k in ("spelling", "rle1", "crc")) - sum(
            self.stage[k]["base_ms"] for k in ("spell_settle", "rle1", "crc"))
        self.wd = cal["splitMTF"]["calibrated_router"]["wikidata"]
        self.replay = evidence(self.w, self.wd["blocks_open"])
        self.plan_ratio = self.replay["samples"]["wide"]["median_pair_ratio"]
        base = p.predict(plan.IdeaSpec(), MODE)["baseline"]
        self.scale = base["wall_ms"] / base["total_cpu_ms"]
        rank = json.loads((RANK / "prediction.json").read_text())[p.build]
        prices = rank["local_train_ns_per_strip"]
        # A capped front never pays SplitMTF's post-loop finish. Credit only
        # index and build. This is an optimistic transfer, not a measured port.
        self.index_build = sum(prices["rank"][k] - prices["control"][k]
                               for k in ("index_ns", "build_ns")) * rank["assumed_i9_scale"]
        self.full = rank["change_per_strip_i9_ns"]
        self.split_cpu = json.loads((HERE.parents[1] / "whole-span/i9/prediction.json")
                                    .read_text())["predicted_10t_par_fused_split_flatq"]["span_delta_x4_cpu_ms"]

    def ns(self, name):
        return self.p.atlas_primitives[name]["ns_10t"]

    def cost(self, x, cache, l3="rand_hop_l3_1m", lane_ratio=None):
        # Contributions relative to the capped + tiled worker. The common
        # worker stack cancels. Non-Open re-entry is already in #3811's delta.
        v = defaultdict(float)
        if not x.cap:
            v["pass1"] += ((self.wd["pred_wall_ms"] - self.wd["base_wall_ms"]) / self.scale
                           if cache else self.split_cpu)
        if not x.strip_passes:
            v["elim_construct"] += 4 * self.w["strips"] * self.index_build / 1e6
            if not x.cap:
                v["pass1"] += 4 * self.w["strips"] * (self.full - self.index_build) / 1e6
        if x.staged:
            v["spell_settle"] += x.staged * self.unfuse / self.w["spelled_len"]
        if x.conjugated:
            v["wiring"] += 4 * x.conjugated * self.ns("conjugate_row_4b_l3") / 1e6
        require(x.lane_raw == (x.spelled if x.lane_joins else 0), "lane staging")
        if x.lane_joins:
            require(not x.codes and not x.staged and not x.conjugated, "mixed lane schedule")
            require(x.lane_joins == CUTS * self.wd["blocks_open"], "wrong number of joins")
            if cache:
                # The ratio includes all placement, prefix replay and shifting.
                # Scale the two shares together, never charge the joins twice.
                ratio = self.plan_ratio if lane_ratio is None else lane_ratio
                for k in STAGES:
                    v[k] += (ratio - 1) * self.stage[k]["base_ms"]
            else:
                # Frozen additive design prior, before using any time sample.
                spec = self.replay["spec"]
                v["chase_or_walk"] += 4 * x.visits * spec["forecast_ns_per_visit"]["wide"] / 1e6
                v["spell_settle"] += 4 * (x.lane_joins * spec["forecast_ns_per_join"] -
                                          x.visits * 4 * self.ns("seq_read_l1l2_byte")) / 1e6
        elif not x.codes:
            # One u16 write + read gone per row. Use the L1/L2 read price
            # as a bandwidth proxy for both. The words still have to be read.
            v["spell_settle"] -= 4 * x.visits * 4 * self.ns("seq_read_l1l2_byte") / 1e6
            if cache:
                # Same links and order, but a serialized dependency chain.
                # plan.py's R0 miss mix, substituting single-lane prices.
                latency = (0.130 * self.ns("rand_hop_l1_32k") +
                           0.550 * self.ns("rand_hop_l2_128k") + 0.320 * self.ns(l3))
                v["chase_or_walk"] += 4 * x.visits * latency / 1e6 - self.stage["chase_or_walk"]["base_ms"]
        return v

    def compare(self, candidate, parent, ms, **opts):
        a = self.cost(candidate, True, **opts)
        b = self.cost(parent, True, **opts)
        delta = {k: a[k] - b[k] for k in sorted(a.keys() | b.keys()) if a[k] != b[k]}
        # Inject differences, never the whole generic wall, into this pair.
        # Negative absolute prices would invalidate the transport.
        overrides = {}
        for k, change in delta.items():
            st = self.stage[k]
            ns = st["base_ns"] * (1 + change / st["base_ms"])
            require(ns >= 0, (k, ns))
            overrides[k] = ns
        pred = self.p.predict(plan.IdeaSpec(price_abs_ns=overrides, composition_overlap=True), MODE)
        return {"wall_ms": ms + pred["delta"]["wall_ms"], "delta_cpu_ms": delta,
                "overlap_ms": pred["predicted"]["overlap_penalty_ms"]}


def extract(g, p, cal):
    prices = Prices(p, cal)
    terms, stats = discover(g, "cap/buffer")
    paths = g.saturate("cap/buffer")
    require(terms == paths.keys(), "e-graph disagrees with proof replay")
    require(paths.keys() == g.counts.keys(), "unreachable law")
    best = "rank/tile"
    parent = cal["retained"]["measured_ms"][1]
    against = g.saturate(best)
    records = []
    for term in sorted(terms):
        proof = paths[term]
        counts = g.counts[term]
        require((counts.steps, counts.visits, counts.spelled) ==
                (prices.w["steps"], prices.w["tour_len"], prices.w["spelled_len"]), term)
        first = sum(prices.cost(counts, False).values())
        records.append({"term": term, "derivation": proof, "from_pin": against[term],
                        "traffic_x1": asdict(counts), "additive_cpu_delta_vs_cap_tile": first})
    records.sort(key=lambda r: (r["additive_cpu_delta_vs_cap_tile"], r["term"]))
    for i, row in enumerate(records, 1):
        x = g.counts[row["term"]]
        row["additive_rank"] = i
        row.update(prices.compare(x, g.counts[best], parent))
        row["gate"] = row["wall_ms"] <= parent * .97
        row["wasted_non_open"] = 0 if x.cap else prices.wd["sf_wasted"]
        if not x.codes and not x.lane_joins:
            row["inline_if_all_L3_hits_cost_L2_ms"] = prices.compare(
                x, g.counts[best], parent, l3="rand_hop_l2_128k")["wall_ms"]
    records.sort(key=lambda r: (r["wall_ms"], r["term"]))
    # Also price the new constructor on the unsplit stack it actually edits.
    cap = prices.wd["base_wall_ms"]
    alternative = prices.compare(g.counts["capRank/tile"], g.counts["cap/tile"], cap)
    alternative.update({"parent_pin": SPLIT, "features": "par-fused,worker-kernel-stack",
                        "parent_ms": cap, "gate_ms": .97 * cap,
                        "ns_per_strip": prices.index_build,
                        "required_net_ns_per_strip": .03 * cap * 1e6 / (4*prices.w["strips"]*prices.scale)})
    # Recompute the known pair in the same multi-stage accounting, rather
    # than silently folding the transfer into one fixed extra-ms charge.
    replay = prices.compare(g.counts[best], g.counts["split/tile"], 98.614)
    replay.update({"source": SPLIT, "destination": RANKED, "parent_ms": 98.614})
    jcc = plan.CostPlanner("jcc32")
    jcc_ms = jcc.prices_doc["non_open_model"]["reference_3800_cells"][
        "jcc32:wikidata_x4_10t_par_fused"]["stack_med_ms"]
    jcc_prices = Prices(jcc, cal)
    jcc_alt = jcc_prices.compare(g.counts["capRank/tile"], g.counts["cap/tile"], jcc_ms)
    jcc_alt.update({"parent_ms": jcc_ms, "gate_ms": .97*jcc_ms,
                    "ns_per_strip": jcc_prices.index_build})
    # No router is proposed. This is an upper bound on any gate that
    # removes only the calibrated waste, even with perfect information.
    free_gate = parent - prices.wd["non_open_waste_wall_ms"]
    # Reverse the same planner using the measured parent's wall and the
    # calibrated multi-stage haircut. Check the recovered budgets forward.
    lane, base = g.counts["rank/lanes"], g.counts[best]
    span = sum(prices.stage[k]["base_ms"] for k in STAGES)
    lane_data = {**prices.replay, "span_proxy_cpu_ms_x4": span,
                 "overlap_alpha": plan.COMPOSITION_OVERLAP_ALPHA}
    for target, goal in (("gate", parent * .97), ("goal", 83.88)):
        ratio = 1 - (parent - goal) / (prices.scale * span * (1-plan.COMPOSITION_OVERLAP_ALPHA))
        pred = prices.compare(lane, base, parent, lane_ratio=ratio)
        require(abs(pred["wall_ms"] - goal) < 1e-6 and pred["overlap_ms"] > 0, "lane budget")
        lane_data[target] = {"required_ratio": ratio, **pred}
    lane_data["frozen_prior_wall_ms"] = parent + prices.scale * sum(
        prices.cost(lane, False)[k] for k in STAGES)
    profile = lane_data["profile"]
    for key in ("without_join", "without_both"):
        profile[key] = prices.compare(lane, base, parent, lane_ratio=profile["medians"][key])
    for sample in lane_data["samples"].values():
        # Eight is a sensitivity check. Its control omits wide chase dispatch.
        sample["mapped"] = prices.compare(lane, base, parent, lane_ratio=sample["median_pair_ratio"])
        sample["best_observed_pair"] = prices.compare(lane, base, parent,
                                                       lane_ratio=sample["min_pair_ratio"])
    return {"lane_replay": lane_data, "overlap_replay": replay, "capRank_jcc32": jcc_alt,
            "free_nonopen_gate_ms": free_gate, "egraph": stats, "base": best, "pin": RANKED, "parent_ms": parent, "gate_ms": .97 * parent,
            "alternative_capRank": alternative, "ranked": records}


def main():
    p = plan.CostPlanner()
    cal = calibrate(p)
    export = checked_edges(cal["counts_open_x1"], len(p.block_rows))
    result = extract(Ground(export), p, cal)
    for name, obj in (("calibration", cal), ("ranking", result)):
        (HERE / (name + ".json")).write_text(json.dumps(obj, indent=2, sort_keys=True) + "\n")
    (HERE / "equations.txt").write_text(export)
    for r in result["ranked"]:
        print(f"{r['term']:17} {r['wall_ms']:8.3f} ms   {' '.join(r['derivation'])}")


if __name__ == "__main__":
    main()
