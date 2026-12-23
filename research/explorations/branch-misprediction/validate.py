"""Exhaustive oracle, matched x1 checks and historical price sensitivity."""

import csv
import itertools
import sys
from pathlib import Path
from collections import defaultdict

HERE = Path(__file__).resolve().parent
COST = HERE.parents[2] / "research/cost-map"
sys.path.insert(0, str(COST))
from lean_verify import build_open_aux_iet, bwt_encode, rust_style_elim
from plan import CostPlanner, IdeaSpec


def finite():
    checked = 0
    witnesses = {}
    first = None
    for sigma, n in [(2, n) for n in range(1, 11)] + [(3, n) for n in range(1, 7)]:
        for t in itertools.product(range(sigma), repeat=n):
            text = bytes(t)
            col, mark = bwt_encode(text)
            lf = [0] * n
            for j, i in enumerate(sorted(range(n), key=col.__getitem__)):
                lf[i] = j
            for limit in [1, 2, 3]:
                top, bot, width, word, m, _ = build_open_aux_iet(col, limit)
                out = rust_style_elim(top, bot, width, word, m)
                # Auxiliary bands exclude the final retained symbol.
                lengths = [
                    len(out["word"][a]) + 1 for a in out["top"] for _ in range(out["width"][a])
                ]
                runs = [len(list(g)) for _, g in itertools.groupby(col)]
                keep = [w <= limit for w in runs for _ in range(w)]
                assert len(lengths) == sum(keep)
                # H(0)..H(n+1) count starts, including invisible thick-only cycles.
                live = [True] * n
                for k in range(n + 1):
                    nxt = [not keep[x] and live[lf[x]] for x in range(n)]
                    assert sum(live) - sum(nxt) == sum(w > k for w in lengths)
                    live = nxt
                assert sum(lengths) + sum(live) == n
                checked += 1
                # Restrict the witness to primitive BWTs whose marked row
                # already survives the unmarked harness cut.
                if keep[mark] and all(text[i:] + text[:i] != text for i in range(1, n)):
                    key = (
                        sigma,
                        limit,
                        mark,
                        tuple(runs),
                        tuple(col.count(j) for j in range(sigma)),
                    )
                    record = ("".join(map(str, t)), "".join(map(str, col)), sorted(lengths))
                    if key in witnesses and record[2] != witnesses[key][2] and first is None:
                        first = key, witnesses[key], record
                    witnesses[key] = record
    print("small checks", checked, "same ordered run widths and mark", first)
    assert first is not None


def read(path):
    with path.open() as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def main():
    finite()
    rows = read(HERE / "tails.tsv")
    blocks = read(COST / "results/block-costs.tsv")
    sweep = {
        int(r["block"]): r
        for r in read(COST / "results/param-sweep-blocks.tsv")
        if r["limit"] == "16"
    }
    route = {
        (r["corpus"], int(r["block"])): r for r in read(COST / "results/all-corpora-blocks.tsv")
    }
    groups = defaultdict(list)
    seen = set()
    for r in rows:
        name, i = r["corpus"], int(r["block"])
        key = name, i
        assert key not in seen
        seen.add(key)
        isopen = r["open"] == "true"
        if name == "distinct":
            name += str(i // 100 * 100)
        else:
            assert isopen == (route[key]["is_open_10t"] == "1")
        groups[name, isopen].append(r)
        if isopen:
            assert int(r["n"]) - int(r["m"]) >= int(r["H16"]) >= int(r["L16"])
            assert int(r["n"]) - int(r["m"]) >= 16 * int(r["L16"])
            assert int(r["trips64"]) >= int(r["L64"])
            if r["edited"] != "-":
                assert r["decoded"] == r["edited"]
            if name == "wikidata":
                for k in (16, 32, 64):
                    assert r[f"L{k}"] == sweep[i][f"ls_{k}"]
                assert int(r["H16"]) + 16 * int(r["L16"]) == int(sweep[i]["lb_16"])
                assert int(r["L16"]) - int(r["missed"]) == int(blocks[i]["long_spells"]), (
                    i,
                    r,
                    blocks[i],
                )
    assert seen == set(route) | {
        ("distinct", j + i) for i in (0, 1100, 2200, 3400) for j in range(32)
    }
    print(
        "group Open blocks bytes runs m E L16 L64 L128 tests_delta trips64 bands searches fragments P_blocks fewer_tests"
    )
    for (name, yes), group in groups.items():

        def total(k):
            return sum(int(r[k]) for r in group)

        print(name, yes, len(group), total("decoded"), total("runs"), end=" ")
        if yes:
            print(
                *(total(k) for k in ("m", "E", "L16", "L64", "L128")),
                2 * total("L128") - total("L64"),
                *(total(k) for k in ("trips64", "bands", "searches", "fragments")),
                sum(r["edited"] != "-" for r in group),
                sum(2 * int(r["L128"]) < int(r["L64"]) for r in group),
            )
        else:
            print("-")

    wk = groups["wikidata", True]

    def wiki(k):
        return sum(int(r[k]) for r in wk)

    assert len(wk) == 233 and wiki("L16") == 1708133 and wiki("missed") == 341
    hist = [wiki(f"P{k}") for k in (16, 32, 64, 128, 256)] + [0]
    assert [a - b for a, b in zip(hist, hist[1:])] == [466310, 580356, 262655, 243515, 155215]
    print(
        "replayed checked suffix",
        wiki("missed"),
        "on",
        sum(int(r["missed"]) > 0 for r in wk),
        "blocks",
    )
    print("Program edited rows", wiki("edits"), "P tails", hist, "delta", 2 * hist[3] - hist[2])
    plan = CostPlanner()
    for group in ("wikidata", "distinct"):
        active = [r for r in rows if r["open"] == "true" and r["corpus"] == group]

        def pooled(k):
            return sum(int(r[k]) for r in active)

        delta = [2 * int(r["P128"]) - int(r["P64"]) for r in active]
        # Select per block by the exact signed source-test count.
        saved = sum(-d for d in delta if d < 0)
        cheap = 8 * pooled("bands") + 20 * pooled("edits")
        net, _ = plan.price_ops_ms_x1({"seq_read_l1l2_byte": cheap, "branch_miss": -saved})
        print(
            group,
            "per decoded Open byte: m, literals, LONG, trips",
            *(
                round(x / pooled("decoded"), 5)
                for x in (pooled("m"), pooled("m") - pooled("E"), pooled("L16"), pooled("trips64"))
            ),
            "P blocks with fewer tests",
            sum(d < 0 for d in delta),
            "/",
            len(active),
            "net tests if fixed",
            sum(delta),
            "eliminated by choice",
            saved,
            "read less one miss/test, core-ms",
            round(net, 5),
        )
        if group == "wikidata":
            selected = {"seq_read_l1l2_byte": cheap, "branch_miss": -saved}
    # Optimistic scale, not a forecast: eliminate one miss per bypassed
    # loop and ignore the cost of the extra >128 test. No new price fit.
    screens = {
        "select by tests": selected,
        "generous gross": {"branch_miss": -(hist[2] - hist[3])},
        "intersection only": {"interval_isect": wiki("fragments")},
        "band read only": {"seq_read_l1l2_byte": 8 * wiki("bands") + 20 * wiki("edits")},
        "correction to raw": {"word_copy_long_exit": wiki("missed")},
        "counter substitution": {},
    }
    for label, ops in screens.items():
        counts = {"long_spells": wiki("L16")} if label == "counter substitution" else {}
        result = plan.predict(
            IdeaSpec(extra_ops_x1=ops, counts_override_x1=counts), "10t_par_fused"
        )
        print(
            label,
            ops,
            "x1 core-ms",
            round(sum(result["extra_ops_ms_x1"].values()), 5),
            "x4 delta wall-ms",
            round(result["delta"]["wall_ms"], 5),
        )


if __name__ == "__main__":
    main()
