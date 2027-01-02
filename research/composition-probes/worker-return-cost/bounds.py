"""Post-screen sensitivities, width budget and observed ordered overlap."""

from statistics import median

from model import (
    DISCOUNT,
    LONG_NS,
    PHASES,
    base,
    decoder,
    demand,
    ms,
    oracle,
    read,
    replay,
    shapes,
)
from timing import write


def main():
    graphs = read("graphs.tsv")
    physical = []
    pressure = []
    overlap = []
    for layout in "DJ":
        for corpus in ("wikidata", "wikidata-h06"):
            key = dict(layout=layout, corpus=corpus)
            g = [r for r in graphs if r["layout"] == layout and r["case"] == corpus]
            assert all(r["accepted"] == "true" and r["roots"] == r["peak"] for r in g)
            t = oracle(g)
            m = t["m"]
            roots = t["roots"]
            physical.append(
                dict(
                    **key,
                    stock_links=4 * m,
                    stock_live_tape=2 * m,
                    proposed_dense=8 * m,
                    packed_live=8 * roots,
                    successful_suffix_bytes=8 * t["joins"],
                    overflow_suffix_bytes=8 * t["overflow"],
                    read_packets=8 * roots,
                    too_large=sum(8 * int(r["m"]) > int(r["n"]) for r in g),
                    max_dense=max(8 * int(r["m"]) for r in g),
                    max_live=max(8 * int(r["roots"]) for r in g),
                )
            )
            trials = [r for r in read("timeline.tsv") if all(r[k] == v for k, v in key.items())]
            overlap.append(
                dict(
                    **key,
                    **{
                        k or "cpu": median(sum(float(r[p + k]) for p in PHASES) for r in trials)
                        for k in ("", "_overlap", "_lo", "_hi")
                    },
                )
            )
            if corpus != "wikidata":
                continue
            variable = ms("chase_or_walk", "spelling") - t["longs"] * LONG_NS / 1e6
            print(
                layout,
                "threshold for variable visits",
                demand / variable,
                "best five-command bound",
                0.8 * variable * DISCOUNT / decoder,
            )
            for field in ("roots", "free"):
                print(field, "without discount", variable * (1 - t[field] / m) / decoder)
            rows = shapes(layout, corpus)
            coeff = {int(r["place"]): variable * int(r["joins"]) / m for r in g}
            for discount in (DISCOUNT, 1.0):
                benefit = {k: v * discount for k, v in coeff.items()}
                pre = replay(rows)
                for count in (1, 4):
                    obs = base[layout, ("wikidata" if count == 1 else "wikidata-x4")]
                    target = float(obs["wall_ms"]) * (0.90 if count == 1 else 0.95)
                    residual = float(base[layout, "wikidata"]["wall_ms"]) - pre["span"]
                    for label, fixed in [("fit", residual), ("drop_only", float(obs["drop_ms"]))]:
                        # Conditional scenario grid. Cap and window are discrete, so do
                        # not assume a smooth response or claim a universal threshold.
                        no_relief = replay(rows, benefit, copies=count)["span"] + fixed
                        relief = next(
                            (
                                i
                                for i in range(21)
                                if replay(rows, benefit, scanner=1 - 0.01 * i, copies=count)["span"]
                                + fixed
                                <= target
                            ),
                            None,
                        )
                        pressure.append(
                            dict(
                                layout=layout,
                                copies=count,
                                discount=discount,
                                residual=label,
                                ms=fixed,
                                no_relief=no_relief,
                                target=target,
                                first_passing_percent=relief if relief is not None else ">20",
                            )
                        )
    write("pressure.tsv", pressure)
    write("overlap.tsv", overlap)
    write("footprint.tsv", physical)


if __name__ == "__main__":
    main()
