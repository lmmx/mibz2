"""Price a two-word scatter ticket using pinned training-block observations."""
import csv
import json
from statistics import median
import sys

sys.dont_write_bytecode = True
from ceiling import DATA, estimate  # noqa: E402

CEILING = json.loads((DATA / "ceiling.json").read_bytes())


def read(name):
    with (DATA / f"{name}.tsv").open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def report(build, form, width, part):
    pick = CEILING[form]
    k = pick["selected"]
    assert k == 2
    census = pick["census"][str(k)]
    train_m = sum(int(r["m"]) for r in [x for x in read("counts") if int(x["k"]) == k][:117])
    base = median(int(x["wire_ns"]) for x in read(f"wire-{build}"))
    scale = census["builds"][build]["wiring_ns"] * train_m / base
    observations = [x for x in read(f"{part}-{build}") if x["form"] == form and x["width"] == width]
    assert [int(x["round"]) for x in observations] == list(range(11))
    rows = {"training": census["train_rows"], "held": census["rows"]-census["train_rows"],
            "all": census["rows"]}[part]
    groups = {"training": census["train_groups"], "held": census["groups"]-census["train_groups"],
              "all": census["groups"]}[part]
    assert all((int(x["rows"]), int(x["groups"])) == (rows, groups) for x in observations)
    ns = median(int(x["ns"]) for x in observations)
    charge = ns / groups * scale * census["groups"] / 1e6
    priced = estimate(build, census["rows"], charge)
    return dict(
        build=build, form=form, width=width, subset=part,
        training_wire_ns=base, training_m=train_m, scale=scale, local_ns_per_group=ns/groups,
        estimated_ns_per_row=charge*1e6/census["rows"], **priced,
        passes=priced["charge_share"] <= 0.5 and priced["wall_save_ms"] >= 1,
    )


def panel(part):
    return [report(b, f, w, part) for b in ("default", "jcc32")
            for f in ("whole", "pieces") for w in ("exact", "padded")]


if __name__ == "__main__":
    part = sys.argv[1]
    results = panel(part)
    if part != "training":
        forecasts = json.loads((DATA / "training.json").read_bytes())
        for prior, now in zip(forecasts, results):
            assert all(prior[k] == now[k] for k in ("build", "form", "width"))
            now["cost_miss_percent"] = 100*(now["local_ns_per_group"]/prior["local_ns_per_group"]-1)
            now["share_miss_points"] = 100*(now["charge_share"]-prior["charge_share"])
    print(json.dumps(results, indent=2))
