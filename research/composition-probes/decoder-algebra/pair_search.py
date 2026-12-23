"""B4 rerun. Saturate the proved product and charge each implementation once."""
from dataclasses import dataclass
import json
import sys

from calibrate import HERE, RANK, RESEARCH, calibrate, plan, require
from egraph import discover
from search import Counts, Ground, Prices, checked_edges

PROBE = HERE.parent / "flat-pair-price"
sys.path.insert(0, str(PROBE))
import forecast  # noqa: E402
import price  # noqa: E402

REAL = "capRank/tile"
HISTORY = "rank/tile"
START = "cap/buffer"


@dataclass(frozen=True)
class WithTape(Counts):
    payload: int
    table_reads: int
    table_writes: int
    node_reads: int
    node_writes: int


def bills():
    for k in forecast.CUTS:
        m = forecast.census(k)
        require(m["node_reads"] % 4 == 0 and m["node_writes"] == 4*m["seal_hits"], "node bytes")
        yield from (forecast.census("flat")["payload"], m["deferred_bytes"], m["flat_bytes"],
                    m["seal_bytes"], m["deferred"], m["pair_reads"], m["node_reads"]//4,
                    m["seal_hits"], m["seal_copies"])


def export(p, cal):
    return checked_edges(cal["counts_open_x1"], len(p.block_rows), bills())


def parents(build):
    # Re-anchor after an upstream rewrite. No mixing stopped FlatQ wins
    # into the capped worker or reapplying retained-rank credit.
    ret = json.loads((RESEARCH / "retained-rank-stack/i9/prediction.json").read_text())
    worker = ret["timing_predictions"][build]["wikidata_x4_10t"]
    old = json.loads((RANK / "i9.json").read_text())["builds"][build]
    return {
        REAL: (forecast.SHIP, ret["candidate_features"], worker["pred_ms"], "ship"),
        "cap/tile": (forecast.SHIP, ret["baseline_features"], worker["base_ms"], "control"),
        HISTORY: (forecast.A1, "par-fused,worker-kernel-stack,split-flatq,retained-ranks",
                  round(old["candidate"]["wall_ms"], 3), "STOP"),
        "split/tile": (forecast.A1, "par-fused,worker-kernel-stack,split-flatq",
                       round(old["control"]["wall_ms"], 3), "STOP"),
    }


def tape_prior(x, arm, prices):
    base = forecast.census("flat")["payload"]
    actual = (x.payload, x.table_reads, x.table_writes, x.node_reads, x.node_writes)
    if arm == "ship":
        require(actual == (base, 0, 0, 0, 0), "eager traffic")
        return 0.0
    cut = int(arm[1:])
    m = forecast.census(cut)
    require(actual == tuple(m[k] for k in ("payload", "descriptor_reads", "descriptor_writes",
                                            "node_reads", "node_writes")), "wrong charged census")
    # Recreate the *frozen* first pass on Lean-exported logical traffic.
    # The timed second pass replaces this entire amount.
    extra = 2*(x.payload-base) + sum(actual[1:])
    additions = 4e-6 * (.006*extra + .12*x.steps + .15*x.node_reads/4 +
                        5*m["deferred"] + 4*m["pair_reads"] + 7*m["seal_copies"])
    tax = .05 if arm.startswith("P") else .015
    estimate = tax*prices["span_cpu_ms_x4"] + additions
    frozen = prices["arms"][arm]["wall_ms"]
    require(abs(prices["parent_ms"] + prices["scale"]*estimate - frozen) < 1e-8, "prior")
    return estimate


def residual(pricer, x, base, cache):
    a = pricer.cost(x, cache)
    b = pricer.cost(base, cache)
    delta = {k: a[k] - b[k] for k in sorted(a.keys() | b.keys()) if a[k] != b[k]}
    require(set(delta).isdisjoint({"pass1", *forecast.TERMS}), "producer charged twice")
    return delta


def rows(g, cal, build, paid):
    prior = forecast.estimate(build)
    p = plan.CostPlanner(build)
    pricer = Prices(p, cal)
    bases = parents(build)
    require(bases[REAL][2] == prior["parent_ms"] and bases[HISTORY][2] == prior["flatq_history_ms"],
            "parent anchor")
    paths = g.saturate(START)
    derivations = {term: g.saturate(term) for term in bases}
    results = []
    for term in sorted(paths):
        parts = term.split("/")
        parent = parts[0] + "/tile"
        ms = bases[parent][2]
        x, base = g.counts[term], g.counts[parent]
        require((x.steps, x.visits, x.spelled) == tuple(pricer.w[k] for k in
                ("steps", "tour_len", "spelled_len")), "open invariants")
        # P/H are physical prices of the SAME abstract law. The N controls
        # have no certified DAG rewrite and are never extracted.
        arms = ["ship"] if len(parts) == 2 else [parts[2], "H" + parts[2][1:]]
        for arm in arms:
            incidence = tape_prior(x, arm, prior)
            first = sum(residual(pricer, x, base, False).values()) + incidence
            results.append({
                "parent": parent, "term": term, "arm": arm, "from_parent": derivations[parent][term],
                "from_spec": paths[term], "additive_ms": ms + first*pricer.scale,
                "retries": 0 if x.cap else pricer.wd["sf_wasted"],
            })
    results.sort(key=lambda r: (r["additive_ms"], r["term"], r["arm"]))
    for i, r in enumerate(results, 1):
        term, parent, arm = r["term"], r["parent"], r["arm"]
        ms = bases[parent][2]
        d = residual(pricer, g.counts[term], g.counts[parent], True)
        ratio = paid[build]["arms"][arm]["paired_ratio"]
        d.update(price.span_change(prior, ratio))
        r["additive_rank"] = i
        r.update(price.transport(p, d, ms))
        r["gate"] = r["wall_ms"] <= .97*ms
        if parent == REAL and term.split("/")[1] == "tile":
            require(abs(paid[build]["arms"][arm]["wall_ms"] - r["wall_ms"]) < 1e-8, "real replay")
        if parent == HISTORY and term.split("/")[1] == "tile":
            require(abs(paid[build]["arms"][arm]["historical_flatq_ms"] - r["wall_ms"]) < 1e-8,
                    "historical replay")
    # Keep histories and extrapolations separate, by parent.
    results.sort(key=lambda r: (list(bases).index(r["parent"]), r["wall_ms"], r["term"], r["arm"]))
    return results


def rerank(g, cal, paid):
    terms, info = discover(g, START)
    require(terms == g.saturate(START).keys() == g.counts.keys(), "coverage")
    require(info["terms"] == 80 and info["ground_equations"] == 204, info)
    require(terms == set(g.saturate(REAL)) == set(g.saturate(HISTORY)), "both anchors")
    require(len(g.saturate(REAL, {"twoFlat17", "twoFlat33", "twoFlat65"})) == 20, "old class")
    return info, {b: rows(g, cal, b, paid) for b in ("default", "jcc32")}


def table(results):
    yield ("build\tparent\trank\tterm\tprice\twall_ms\tdelta_ms\toverlap_ms\tgate\t"
           "additive_ms\tadditive_rank_all\tnon_open_retries\tfrom_parent\tfrom_spec")
    for build, records in results.items():
        ranks = {}
        for r in records:
            parent = r["parent"]
            ranks[parent] = ranks.get(parent, 0) + 1
            yield "\t".join((build, parent, str(ranks[parent]), r["term"], r["arm"],
                            *(f"{r[k]:.6f}" for k in ("wall_ms", "delta_ms", "overlap_ms")),
                            str(int(r["gate"])), f'{r["additive_ms"]:.6f}', str(r["additive_rank"]),
                            str(r["retries"]), " ".join(r["from_parent"]) or "identity",
                            " ".join(r["from_spec"]) or "identity"))


def summary(info, results):
    doc = {"egraph": info, "measurement_lock": price.LOCK, "primary": REAL + "/P33",
           "overlap": plan.COMPOSITION_OVERLAP_ALPHA, "non_open_blocks": 198}
    for build, records in results.items():
        context = {}
        for parent, (pin, features, ms, status) in parents(build).items():
            local = [r for r in records if r["parent"] == parent]
            pairs = [r for r in local if r["arm"] != "ship"]
            context[parent] = {
                "pin": pin, "features": features, "ms": ms, "context": status, "gate_ms": .97*ms,
                "programs": len({r["term"] for r in local}), "priced": len(local),
                "best": local[0], "best_pair": pairs[0],
                "best_worker_copy_pair": next(r for r in pairs if r["arm"].startswith("P")),
                "clears": [r for r in local if r["gate"]],
            }
        doc[build] = context
    return doc


def main():
    p = plan.CostPlanner()
    cal = calibrate(p)
    equations = export(p, cal)
    paid = price.load()
    require(paid == json.loads((price.RESULTS / "prices.json").read_text()), "raw prices")
    info, results = rerank(Ground(equations, WithTape), cal, paid)
    doc = summary(info, results)
    (HERE / "pair-equations.txt").write_text(equations)
    (HERE / "pair-ranking.tsv").write_text("\n".join(table(results)) + "\n")
    (HERE / "pair-summary.json").write_text(json.dumps(doc, indent=2) + "\n")
    print(info)
    for build in results:
        print(build, "passing rows", doc[build][REAL]["clears"])


if __name__ == "__main__":
    main()
