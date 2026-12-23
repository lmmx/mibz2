"""Charge the change in wiring and chase against the pinned worker calibration."""
import csv
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
DATA = HERE / "results"
sys.path.insert(0, str(HERE.parent))
from price import CostPlanner, IdeaSpec, IMPL, MODE  # noqa: E402

# Unchanged Rank 7a/7b factors from the worker-kernel-stack registration at 745539e94.
# No more credit for the split worker's wiring than that registration gave it.
FACTORS = {"wiring": "0.65x", "chase_or_walk": "0.80x"}
A = json.loads((HERE.parent / "results/rust-1.99.1/prediction.json").read_bytes())


def estimate(build, cut, extra=0.0):
    """extra is the measured/predicted cost of all new work on one copy in ms."""
    planner = CostPlanner(build)
    def at(m, charge):
        return planner.predict(IdeaSpec(impls=IMPL, price_deltas=FACTORS,
                               counts_override_x1={"m": m}, extra_ms_x1=charge), MODE)
    m0 = int(planner.c1["m"])
    base = at(m0, 0)
    new = at(m0 - cut, 0)
    savings = {s: (base["stages"][s]["cand_ms"] - new["stages"][s]["cand_ms"])/4
               for s in base["stages"]}
    # A removed row does not relieve MTF, Pass 1, ordinary induction, or
    # byte output. Cancel any implicit credit on those stages in plan.py.
    saving = savings["wiring"] + savings["chase_or_walk"]
    cancelled = sum(v for s, v in savings.items() if s not in ("wiring", "chase_or_walk"))
    paid = at(m0 - cut, extra + cancelled)
    diff = base["predicted"]["wall_ms"] - paid["predicted"]["wall_ms"]
    return dict(
        wiring_ns=base["stages"]["wiring"]["cand_ns"],
        wire_save_x1_ms=savings["wiring"], chase_save_x1_ms=savings["chase_or_walk"],
        cancelled_x1_ms=cancelled, gross_x1_ms=saving, charge_x1_ms=extra,
        half_budget_ns_per_row=saving*0.5e6/cut, charge_share=extra/saving,
        wall_save_ms=diff, conditional_ms=A[build]["conditional_wall_x4_ms"]-diff,
    )


def summary():
    with (DATA / "counts.tsv").open() as f:
        data = list(csv.DictReader(f, delimiter="\t"))
    arms = {}
    for form in ("whole", "pieces"):
        by_k = {}
        for k in (2, 3, 4, 6, 8, 12, 16):
            rows = [r for r in data if int(r["k"]) == k]
            assert len(rows) == 233
            def field(c, end=233):
                return sum(int(r[c]) for r in rows[:end])
            groups, cut = (field(form + "_" + unit) for unit in ("groups", "rows"))
            train_groups, train = (field(form + "_" + unit, 117) for unit in ("groups", "rows"))
            by_k[k] = dict(groups=groups, rows=cut, share=cut/field("m"), mean=cut/groups,
                           labels=field(form + "_labels"),
                           max_labels=max(int(r[form + "_labels"]) for r in rows),
                           train_rows=train, train_groups=train_groups, train_mean=train/train_groups,
                           builds={b: estimate(b, cut) for b in A})
        selected = max((k for k, r in by_k.items() if r["train_mean"] >= 3),
                       key=lambda k: (by_k[k]["train_rows"], k))
        arms[form] = dict(selected=selected, census=by_k)
    return arms


if __name__ == "__main__":
    print(json.dumps(summary(), indent=2))
