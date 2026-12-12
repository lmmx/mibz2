"""Split paired time at the reader's receive boundary. Run after receipt checks."""

import csv
import hashlib
import json
import runpy
import sys
from pathlib import Path
from statistics import median

PIN = "3acd4f7f594d89ae4105f8dbb266320b400c1ae8"
SCORER = Path(__file__).resolve().parents[1] / "island-loans-i9" / "physical.py"
SCORER_SHA = "240649c6c4b65f5ef6f1bcfd028d8c7f4dddbbc94e293856713017b48f7db0d2"


def stats(x):
    a = sorted(x)
    if len(a) != 12:
        raise ValueError("expected twelve paired rounds")
    return f"{median(a)/1e6:.4f} [{a[2]/1e6:.4f},{a[9]/1e6:.4f}]"


def split(rows):
    # Paired differences of integer nanoseconds, never differences of medians.
    index = {(x["round"], x["arm"]): (x["ns"], x["wait"]) for x in rows}
    if len(rows) != 96 or len(index) != 96:
        raise ValueError("incomplete grid")
    rounds = range(1, 13)
    print("left-right\tdT_ms\tdV_ms\tdU_ms\tdV-dU_ms\tmajority")
    for left, right in [
        ("I", "C"), ("G", "P"), ("I", "G"), ("C", "P"), ("I", "P"),
        ("GC", "PI"), ("R", "I"), ("B", "I"), ("F", "P"), ("S", "P"),
    ]:
        def diff(r, j):
            return sum(index[r, a][j] for a in left) - sum(index[r, a][j] for a in right)

        t = [diff(r, 0) for r in rounds]
        v = [diff(r, 1) for r in rounds]
        u = [a - b for a, b in zip(t, v)]
        margin = [a - b for a, b in zip(v, u)]
        m = sorted(margin)
        if sorted(t)[2] <= 0:
            verdict = "no positive call"
        elif m[2] > 0:
            verdict = "inside"
        elif m[9] < 0:
            verdict = "outside"
        else:
            verdict = "unresolved"
        print(left + "-" + right, *map(stats, (t, v, u, margin)), verdict, sep="\t")

    p = [index[r, "P"] for r in rounds]
    # Units are 0.1 ns at 10 decimal GB/s, so the budget is N/10 ns.
    target = rows[0]["bytes"] / 10
    print("P margin_ms", stats(target - t for t, v in p), sep="\t")
    print("P fixed_U_margin_ms", stats(target - (t - v) for t, v in p), sep="\t")


def windows(rows):
    """Exploratory bound on ready or in-progress payload, excluding stale bytes."""
    path = SCORER.parents[1] / "pulse-debt" / "program.csv"
    if hashlib.sha256(path.read_bytes()).hexdigest() != (
        "a2358737be6cf7bca2ca4354fefc2979aaf167de12ea029ae6524d39940946f1"
    ):
        raise ValueError("changed block sizes")
    with path.open() as f:
        blocks = [(int(x["raw"]), int(x["bytes"])) for x in csv.DictReader(f)] * 4
    if (len(blocks), sum(x for x, _ in blocks), sum(y for _, y in blocks)) != (
        1724, 838826228, 838800784
    ):
        raise ValueError("wrong population")
    grouped = []
    raw = size = 0
    for x, y in blocks:
        raw += x
        size += y
        if raw >= 450000:
            grouped.append(size)
            raw = size = 0
    if raw:
        grouped.append(size)
    print("arm\tworkers\tgroups\tloan_capacity_B\tmin_B\tmedian_B\tmax_B")
    for a, w in (("C", 9), ("F", 5), ("S", 7), ("P", 9)):
        lengths = [y for _, y in blocks] if a == "C" else grouped
        (capacity,) = {x["loans"] for x in rows if x["arm"] == a}
        if {x["groups"] for x in rows if x["arm"] == a} != {len(lengths)}:
            raise ValueError("group count")
        width = 2 * w
        sums = [sum(lengths[i:i+width]) for i in range(len(lengths) - width + 1)]
        print(a, w, len(lengths), capacity, min(sums), median(sums), max(sums), sep="\t")


def channels(sample, frozen):
    """Exploratory direction split, checked against the registered total."""
    fields = [line.split(",") for line in sample["perf"].splitlines()]
    counts = {f[2].strip(): float(f[0]) * frozen["UNITS"][f[1].strip()]
              for f in fields if len(f) >= 3 and f[2].strip() in frozen["EVENTS"]}
    if sum(counts.values()) != frozen["parse_imc"](sample["perf"]):
        raise ValueError("counter fields")
    return [counts[k] for k in frozen["EVENTS"]]


def read(root):
    if hashlib.sha256(SCORER.read_bytes()).hexdigest() != SCORER_SHA:
        raise ValueError("changed scorer")
    if (root / "commit.txt").read_text().strip() != PIN:
        raise ValueError("wrong commit")
    frozen = runpy.run_path(str(SCORER))
    result = frozen["report"](root)
    if result.encode() != (root / "outcome.txt").read_bytes():
        raise ValueError("score differs")
    rows = [json.loads(s) for s in (root / "wall.jsonl").read_text().splitlines()]
    split(rows)
    windows(rows)
    if "repeated IMC GB " not in result:
        print("IMC unavailable")
        return
    # The original scorer has checked the complete, separate panel above.
    parse = frozen["parse_imc"]
    print("arm\tround\tnet_GB_per_decode\tbytes_per_output_byte\tread_GB\twrite_GB")
    for line in (root / "imc.jsonl").read_text().splitlines():
        q = json.loads(line)
        idle, busy = q["idle"], q["busy"]
        rate = parse(idle["perf"]) / idle["seconds"]
        net = (parse(busy["perf"]) - rate * busy["seconds"]) / 8
        delta = [(x - y * busy["seconds"] / idle["seconds"]) / 8
                 for x, y in zip(channels(busy, frozen), channels(idle, frozen))]
        if abs(net - sum(delta)) > 0.01:
            raise ValueError("direction sum")
        print(q["arm"], q["round"], f"{net/1e9:.6f}", f"{net/frozen['N']:.6f}",
              *(f"{x/1e9:.6f}" for x in delta), sep="\t")


if __name__ == "__main__":
    read(Path(sys.argv[1]))
