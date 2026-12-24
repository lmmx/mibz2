"""Check census alignment and compute free ceilings versus #3772. No kernel prices guessed."""
import csv
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
COST = HERE.parents[1] / "cost-map"
sys.path.insert(0, str(COST))
import plan  # noqa: E402


def collect():
    with (COST / "results/block-costs.tsv").open() as f:
        ref = {row["block"]: row for row in csv.DictReader(f, delimiter="\t") if row["is_open"] == "1"}
    with (COST / "results/all-corpora-blocks.tsv").open() as f:
        routes = Counter((row["corpus"], row["is_open_10t"]) for row in csv.DictReader(f, delimiter="\t"))
    print("10T routes", sorted(routes.items()))
    assert routes["wikidata", "1"] == len(ref) == 233
    stats = defaultdict(Counter)
    peak = Counter()
    seen = defaultdict(set)
    with (HERE / "blocks.csv").open() as f:
        for row in csv.DictReader(f):
            i, arm = row.pop("block"), row.pop("arm")
            assert i not in seen[arm]
            seen[arm].add(i)
            r = {k: int(v) for k, v in row.items()}
            for key in ("m", "strips", "n"):
                assert r[key] == int(ref[i][key])
            if arm == "Stock":
                for k, source in [("steps", "steps"), ("puts", "puts"), ("copied", "put_bytes")]:
                    assert r[k] == int(ref[i][source])
                assert r["nodes"] == 1 + int(ref[i]["init_nodes"])
            # Proposed narrow representation, NOT the reference's allocations.
            s, a, slots = r["strips"], r["short"], r["slots"]
            regular = s - a
            bitmap = arm == "Bitmap"
            if arm != "Stock":
                # u16 next, u8 incoming, u16 head and tail lists, payload.
                aux = 7 * s + r["payload"] + 4
                # Concurrent upper bound with the discovery table and two short ids.
                directory = 10 * slots + 2 * regular if bitmap else 2 * slots
                peak[arm] = max(peak[arm], directory + aux)
                # Directory alone. Bitmap queries always read a word, then a
                # prefix and id on occupancy. Short pairs bypass the index.
                r["index_bytes"] = (
                    18 * slots + 26 * regular + 4 * (r["candidates"] - a*a)
                    if bitmap else 2 * slots + 4 * regular
                )
            stats[arm].update(r)
            peak[arm+" depth"] = max(peak[arm+" depth"], r["longest"])
    assert len(seen) == 5 and all(rows == set(ref) for rows in seen.values())
    for arm, r in stats.items():
        print(arm, "peak_extra", peak[arm], "depth", peak[arm+" depth"],
              *(f"{k}={v}" for k, v in r.items() if k != "longest"))
    for k in ("hits", "nodes", "steps", "puts", "copied", "payload"):
        assert stats["Dense"][k] == stats["Bitmap"][k]
    return stats


def price(stats, build, wall):
    p = plan.CostPlanner(build=build)
    parent = p.predict(plan.IdeaSpec(impls={"elim_construct": "V6b", "elimination": "V6_in_ctx"}),
                       "10t_par_fused")
    kernel = parent["stages"]
    c, e = (kernel[k]["cand_ms"] for k in ("elim_construct", "elimination"))
    kappa = parent["predicted"]["kappa_worker"]
    alpha = plan.COMPOSITION_OVERLAP_ALPHA
    print(f"{build} wall={wall:.3f} gate={.97*wall:.3f} construct={c:.4f} eliminate={e:.4f}")
    base = stats["Stock"]
    per_ns = 4 * base["strips"] / 1e6
    for arm, r in stats.items():
        if arm == "Stock":
            continue
        for budget, reduction in [("strips", r["hits"]/base["strips"]),
                                  ("nodes", 1-r["nodes"]/base["nodes"])]:
            gross = c*reduction + e*(1-r["steps"]/base["steps"])
            free, _ = plan.apply_composition_overlap(wall, wall-kappa*gross)
            gate = (gross - .03*wall/(kappa*(1-alpha))) / per_ns
            raw_gate = (gross - .03*wall/kappa) / per_ns
            print(f"{arm} {budget}: free_ms={free:.4f} raw_ms={wall-kappa*gross:.4f} "
                  f"break_even_ns={gross/per_ns:.4f} gate_ns={gate:.4f} raw_gate_ns={raw_gate:.4f}")


if __name__ == "__main__":
    totals = collect()
    for build, wall in [("default", 101.13), ("jcc32", 102.13)]:
        price(totals, build, wall)
