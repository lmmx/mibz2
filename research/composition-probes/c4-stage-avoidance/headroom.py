"""Post-decision arithmetic. These sensitivity checks cannot change the frozen verdict."""

import csv
import gzip
import sys
from pathlib import Path
from statistics import median

from price import ALL, BASE, CAL, FRACTION, FREQ, LONG_MS, OUT, REQUIRED, TARGET, C, W, save, user
from ratios import interval
from record import WIKI, D, read


def balance(out):
    """Bound exposure if every admission and tail delay could be removed for free."""
    ratios = {
        (r["layout"], r["basis"]): float(r["delta_ms"])
        for r in read(D / "shares.tsv")
        if r["share"] == "0.25"
    }
    caps = []
    for r in read(D / "replay.tsv"):
        if r["form"] != "cap19" or r["late"] != "0":
            continue
        idle = float(r["old_window"]) + float(r["old_tail"])
        u = BASE - CAL["cpu_ms"] / W
        assert abs(idle + float(r["residual"]) - u) < 1e-7
        cases = {"as_priced": 0.0}
        if r["price"] == "favourable":
            cases.update({basis: ratios[r["layout"], basis] for basis in ("low", "center", "high")})
        for basis, debit in cases.items():
            gross = float(r["gross_ms"]) - debit
            gain = (gross / W + idle) * FRACTION
            caps.append(
                dict(
                    phase=r["phase"],
                    layout=r["layout"],
                    shape=r["shape"],
                    compatible=r["compatible"],
                    price=r["price"],
                    basis=basis,
                    free_idle_ms=idle,
                    debit_ms=debit,
                    saving_ms=gross,
                    adjusted_gain_limit=gain,
                    adjusted_GBs_limit=OUT / 1e6 / (BASE - gain),
                    reach=int(BASE - gain <= TARGET),
                )
            )
    assert len(caps) == 60
    save(out / "balance.tsv", caps)


def run(out):
    """Price isolated counterfactuals and describe all per-block timing pairs."""
    f, p = (r for r in read(D / "prices.tsv") if r["form"] == "cap19")
    assert (f["price"], p["price"]) == ("favourable", "planning")
    m = int(f["m"])
    k = int(f["K"])
    g = int(f["G"])
    h = int(f["H"])
    room = float(f["slack_mcy"]) * 1e6
    planning = float(p["save_ms"])
    good = float(f["save_ms"])
    long = int((D / "post-long.txt").read_text()) * LONG_MS
    residual = (user("spelling") - long) * k / ALL
    front = user("rank_front") + user("pass1")
    edit = user("rle1")
    walk = m * C / FREQ
    table = []

    def scenario(case, original, add):
        table.append(
            dict(
                case=case,
                start_ms=original,
                gift_ms=add,
                total_ms=original + add,
                net_ms=original + add - REQUIRED,
            )
        )

    for label, gift in (
        ("free_thick_steps", h * 8 / FREQ),
        ("free_rank_edit", front + edit),
        ("free_remaining_short", residual),
        ("free_rank_edit_remaining_short", front + edit + residual),
        ("free_LONG", long),
    ):
        scenario("planning_" + label, planning, gift)
    print(
        f"Remaining allocated short {residual:.6f}, rank {front:.6f}, edits {edit:.6f}, LONG {long:.6f} core ms."
    )
    print(
        f"Favourable room {room / m:.6f} cy/row, {room / k:.6f} cy/crossing, {room / g:.6f} cy/family, {room / h:.6f} cy/representative step, all alternatives."
    )
    print(
        f"One extra read and write of ordinary 32-bit slots alone would move {8 * (m - k)} bytes, requiring {8 * (m - k) / room:.3f} B/cycle if charged to this room."
    )
    checks = []
    for name in WIKI[1:]:
        for layout in "DJ":
            rounds = [
                x
                for x in read(D / "rounds.tsv")
                if x["corpus"] == name and x["layout"] == layout and int(x["round"])
            ]
            block = {}
            with gzip.open(D / f"{name}-{layout}.tsv.gz", "rt") as inp:
                for r in csv.DictReader(inp, delimiter="\t"):
                    if int(r["round"]):
                        key = int(r["round"]), int(r["place"])
                        block.setdefault(key, {})[r["arm"]] = int(r["ns"])
            assert len(block) == 16 * (232 if name == "wikidata" else 136)
            for a, b in ("MF", "AF", "AR", "MA", "RF"):
                ratios = [x[a] / x[b] for x in block.values()]
                center, lo, hi = interval([int(x[a]) / int(x[b]) for x in rounds])
                larger = sum(r > 1 for r in ratios)
                checks.append(
                    dict(
                        corpus=name,
                        layout=layout,
                        pair=a + b,
                        round_geomean=center,
                        round_low=lo,
                        round_high=hi,
                        block_pairs=len(block),
                        larger=larger,
                        block_median=median(ratios),
                    )
                )
                if name != "wikidata" or a + b not in ("MF", "AF"):
                    continue
                print(
                    f"{layout} {a}/{b} {center:.4f} [{lo:.4f}, {hi:.4f}] larger in {larger} of {len(block)}. Median paired block {median(ratios):.4f}."
                )
                key = layout + "_" + a + b
                for point, x in (("low", lo), ("central", center)):
                    delta = walk * 0.25 * (x - 1)
                    start = good - delta
                    scenario(key + "_" + point + "_quarter", start, 0)
                    if a + b == "MF":
                        scenario(key + "_" + point + "_quarter_free_H", start, 4 * h / FREQ)
                        scenario(
                            key + "_" + point + "_quarter_free_remaining_short", start, residual
                        )
                        print(
                            f"{layout} {point} q=.25 implies H ceiling at 4 cyc {h + (start - REQUIRED) * FREQ / 4:.0f}. At share limit effective matched cost {C * (good - REQUIRED) / (walk * (x - 1)):.4f} cy/visit."
                        )
    balance(out)
    save(out / "checks.tsv", checks)
    save(out / "headroom.tsv", table)
    for row in table:
        print(f"{row['case']:<45} {row['total_ms']:8.3f} saved, {row['net_ms']:+8.3f} to target")


if __name__ == "__main__":
    run(Path(sys.argv[1]))
