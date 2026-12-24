"""Compare counted work with L's fixed 5% allowance. Prices are scenarios only."""
from collections import Counter
from statistics import median

from price import joint
from verify import table
from weights import rows


def totals(parts, stage, predicate=lambda row: True):
    s = Counter()
    for name in parts:
        for row in rows(stage + "-" + name):
            if predicate(row):
                s.update(row)
    return s


def controls():
    print("mode control_first candidate_first process_peak_KiB")
    for arm in (1, 2, 3, 4, 5, 10, 11, 13):
        calls = list(table(f"direct-{arm}"))[2:]
        by_order = [[], []]
        for first, second in zip(calls[::2], calls[1::2], strict=True):
            c, t = sorted([first, second], key=lambda r: int(r["mode"]))
            by_order[int(c["order"])].append(int(t["wall_ns"]) / int(c["wall_ns"]))
        assert list(map(len, by_order)) == [5, 5]
        with open(f"data/direct-{arm}.txt") as f:
            peak = int(f.readlines()[-1].split()[-2])
        print(arm, *(f"{median(v):.5f}" for v in by_order), peak)


def report(parts):
    print("+".join(parts))
    print("t K used ids seeds B_probes/n single_pass_probes/n max_base_ns")
    for t in (8, 16, 32):
        x = totals(parts, "b", lambda row: row["t"] == t)
        n, r, k, u, q, s = (x[key] for key in ("n", "r", "labelled", "used", "queries", "seeds"))
        build = k + s * t
        allowed = (joint - .10) * n - .294 * (k + r) - 4.45 * q
        print(t, k, u, q, s, *(f"{v:.6f}" for v in ((build+k+q)/n, (build+q)/n, allowed/build)))
    s = totals(parts, "k")
    print("rows bytes Q flags edits flagged_fraction")
    print(*(s[k] for k in ("n", "bytes", "quartets", "flags", "edits")), f"{s['flags']/s['queries']:.8f}")


if __name__ == "__main__":
    controls()
    for splits in (["train"], ["held"], ["train", "held"], ["distinct"]):
        report(splits)
