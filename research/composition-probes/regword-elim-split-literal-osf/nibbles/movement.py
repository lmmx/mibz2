"""Reconcile the separate diagnostic builds. These counts do not score."""
import argparse
import csv
from pathlib import Path

from stage import P


def table(folder, name, arms, build, spec):
    with open(folder / (name + ".tsv")) as file:
        rows = list(csv.DictReader(file, delimiter="\t"))
    assert len(rows) == len(arms) and {r["arm"] for r in rows} == arms
    result = {}
    for r in rows:
        assert (r["build"], r["spec"], r["exact"]) == (build, spec, "1")
        assert int(r["length"]) == 838800784
        result[r["arm"]] = {k: int(v) for k, v in r.items()
                            if k not in ("spec", "build", "arm", "sha256")}
    return result


def report(base, arm):
    wanted = {"stock", arm}
    meters = table(base, "routes-direct", wanted | {"b3", "pq"}, "meter", "x4-10-direct")
    stores = table(base, "movement", wanted, "route", "x4-10-direct")
    api = table(base, "routes-api", wanted, "route", "x4-10-api")
    all_rows = list(meters.values()) + list(stores.values()) + list(api.values())
    assert len({r["checksum"] for r in all_rows}) == 1
    for r in meters.values():
        assert r["placed"] > 0 and r["tours"] == r["metered"] > 0
    for row in wanted:
        assert all(meters[row][key] == stores[row][key]
                   for key in ("placed", "tours", "steps", "fallbacks", "fallsteps"))
        assert meters[row]["tape"] == meters[row]["pages"] * (512 if row == "stock" else 384)
    # Only compare movement across identical amounts of accepted work.
    assert all(stores[arm][k] == stores["stock"][k] for k in ("tours", "steps", "fallbacks", "fallsteps"))
    assert stores["stock"]["steps"] == sum(stores["stock"][k] for k in ("literals", "short", "long"))
    assert all(stores[arm][k] == api[arm][k] for k in
               ("literals", "short", "long", "long_bytes", "copied", "reopened"))
    print("arm\tpages\ttape_B\ttransfers\tliteral16\tshort16\tLONG\tLONG_B"
          "\trequested_B\tevac_B\treopen_B\tdirect_reserve_B\tepoch_calls\tepoch_peak_B")
    for name in ("stock", arm):
        r, m, a = stores[name], meters[name], api[name]
        unit = 4 if name == "stock" else 384
        fixed = r["literals"] + r["short"]
        print(name, m["pages"], m["tape"], fixed + r["long"], r["literals"], r["short"],
              r["long"], r["long_bytes"], 16 * fixed + r["long_bytes"], unit * r["copied"],
              unit * r["reopened"], r["reserve"], a["epochs"], a["epoch_peak"], sep="\t")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("arm", choices=["nib", "pairs"])
    ap.add_argument("--destination", type=Path, default=P / "data")
    args = ap.parse_args()
    report(args.destination, args.arm)
