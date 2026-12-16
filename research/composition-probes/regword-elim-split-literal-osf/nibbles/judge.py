"""Read the three frozen cells. Never infer a verdict from a partial set of pairs."""
import argparse
import csv
import math
from pathlib import Path
import statistics

from campaign import CELLS
from score import T, read
from stage import P


def paired(sample, arm, control, metric):
    logs = [math.log(int(sample[arm][r][metric]) / int(sample[control][r][metric]))
            for r in range(1, 9)]
    mean = statistics.mean(logs)
    margin = statistics.stdev(logs) * T[8] / math.sqrt(8)
    return tuple(math.exp(x) for x in (mean, mean - margin, mean + margin))


def check(base, spec, winner):
    data, n = read(base / f"{spec}.tsv")
    assert n == 8
    wanted = {"stock", "pq", "b3", winner} if spec == "x4-10-direct" else {"stock", winner}
    assert set(data) == wanted
    with open(base / f"exact-{spec}.tsv") as exact:
        guards = list(csv.DictReader(exact, delimiter="\t"))
    assert len(guards) == len(wanted) and {row["arm"] for row in guards} == wanted
    for row in guards:
        assert row["exact"] == "1" and row["build"] == "plain"
        assert int(row["length"]) == (176400166 if spec.startswith("hold-") else 838800784)
        assert row["spec"] == spec
        for measured in data[row["arm"]].values():
            assert all(measured[k] == row[k] for k in ("spec", "build", "length", "checksum", "sha256"))
    for r in range(1, 9, 2):
        for arm in wanted:
            assert int(data[arm][r]["pos"]) + int(data[arm][r + 1]["pos"]) == len(wanted) + 1
    return data


def report(base, winner):
    cells = {spec: check(base, spec, winner) for spec in CELLS}
    primary = cells["x4-10-direct"]
    for arm in ("stock", winner):
        assert primary[arm][1]["sha256"] == cells["hold-10-direct"][arm][1]["sha256"]
    best = min(("pq", "b3"), key=lambda arm: paired(primary, arm, "stock", "api")[0])
    acc, _, upper = paired(primary, winner, "stock", "api")
    stronger = paired(primary, winner, best, "api")[0]
    rss = paired(primary, winner, "stock", "rss")[0]
    for name, data in cells.items():
        for metric in ("api", "consumed", "cpu", "rss", "minflt", "wall"):
            point, lo, hi = paired(data, winner, "stock", metric)
            print(name, metric, f"{point:.6f}", f"{lo:.6f}", f"{hi:.6f}", sep="\t")
    guards = [paired(rows, winner, "stock", "api") for name, rows in cells.items()
              if name != "x4-10-direct"]
    checks = [
        ("primary >=5% lower", acc <= 0.95),
        ("primary upper <1", upper < 1),
        (f"stronger than {best}", stronger < 1),
        ("RSS <=1.03", rss <= 1.03),
        ("no detected material guard loss", not any(p > 1.03 and lo > 1 for p, lo, _ in guards)),
    ]
    for label, passed in checks:
        print("PASS" if passed else "MISS", label, sep="\t")
    print("eligible for transfer review" if all(x[1] for x in checks) else "no timing pass")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("winner", choices=["nib", "pairs"])
    ap.add_argument("--destination", type=Path, default=P / "data")
    args = ap.parse_args()
    report(args.destination, args.winner)
