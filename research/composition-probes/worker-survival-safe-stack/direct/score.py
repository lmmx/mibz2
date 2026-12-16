"""Round-paired geometric ratios. VM transfer screen only."""
import csv
import math
import statistics
import sys

T = [None, 12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262,
     2.228, 2.201, 2.179, 2.160, 2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086]


def estimate(ratios):
    logs = list(map(math.log, ratios))
    avg = statistics.mean(logs)
    half = T[len(logs) - 1] * statistics.stdev(logs) / len(logs)**.5
    return [math.exp(z) for z in (avg, avg - half, avg + half)]


def read(file):
    cells = {}
    with open(file) as f:
        for row in csv.DictReader(f, delimiter="\t"):
            key = row["corpus"], row["route"]
            metrics = {
                "api": int(row["api_ns"]) / 1e6, "full": int(row["full_ns"]) / 1e6,
                "cpu": (int(row["user_us"]) + int(row["sys_us"])) / 1000,
                "rss": int(row["rss_kib"]), "minor": int(row["minor"]),
            }
            rows = cells.setdefault(key, {}).setdefault(row["arm"], {})
            assert int(row["round"]) not in rows
            rows[int(row["round"])] = metrics
    return cells


def score(file):
    cells = read(file)
    for key, arms in cells.items():
        counts = {len(x) for x in arms.values()}
        assert len(counts) == 1, (key, counts)
        print(file, *key, f"rounds={counts.pop()}")
        for arm, rows in sorted(arms.items()):
            means = [statistics.fmean(r[k] for r in rows.values())
                     for k in ("api", "full", "cpu", "rss", "minor")]
            print(arm, "means", *(f"{x:.3f}" for x in means))
        for ref, control in sorted(arms.items()):
            if not ref.startswith(("S-", "W-")):
                continue
            for name, rows in sorted(arms.items()):
                if name == ref or name.startswith("S-"):
                    continue
                assert sorted(control) == sorted(rows)
                print(f"{name}/{ref}", *(
                    f"{k}=" + ",".join(f"{v:.4f}" for v in estimate(
                        r[k] / control[t][k] for t, r in rows.items()))
                    for k in ("api", "full", "cpu", "rss", "minor")))


if __name__ == "__main__":
    for file in sys.argv[1:]:
        score(file)
