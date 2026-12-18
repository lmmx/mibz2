"""All-round descriptive paired log ratios and raw medians, standard library only."""
import csv
import math
import statistics
import sys

# q_t(.975, n-1), for n=2..12 complete paired rounds
T = [None, None, 12.706205, 4.302653, 3.182446, 2.776445, 2.570582,
     2.446912, 2.364624, 2.306004, 2.262157, 2.228139, 2.200985]


def read(path):
    with open(path) as f:
        lines = f.readlines()
        if any(line.startswith("#") for line in lines):
            raise ValueError(f"failed child in {path}")
        tab = list(csv.DictReader(lines, delimiter="\t"))
    assert all(int(row["exact"]) == 0 for row in tab)
    assert len({(row["spec"], row["build"], row["length"], row["checksum"]) for row in tab}) == 1
    obs = {}
    for row in tab:
        by_arm = obs.setdefault(row["arm"], {})
        r = int(row["rep"])
        assert r not in by_arm
        by_arm[r] = row
    n = max(map(len, obs.values()))
    assert all(sorted(runs) == list(range(1, n + 1)) for runs in obs.values())
    return obs, n


def compare(obs, n, arm, control, key):
    values = [int(obs[arm][r][key]) for r in range(1, n + 1)]
    base = [int(obs[control][r][key]) for r in range(1, n + 1)]
    logs = [math.log(v / b) for v, b in zip(values, base)]
    mu = statistics.mean(logs)
    margin = T[n] * statistics.stdev(logs) / math.sqrt(n)
    return [f"{statistics.median(values):g}", f"{statistics.median(base):g}",
            *(f"{math.exp(x):.5f}" for x in (mu, mu - margin, mu + margin)),
            sum(v < b for v, b in zip(values, base))]


if __name__ == "__main__":
    print("file\tarm\tcontrol\tmetric\tn\tmedian\tbaseline_median\tratio\tlo\thi\twins")
    for path in sys.argv[1:]:
        obs, n = read(path)
        metric = ["api", "consumed", "wall", "cpu", "rss", "minflt", "cap"]
        if all(int(rows[1]["metered"]) > 0 for rows in obs.values()):
            metric.extend(["phase1", "phase2", "combined", "tape"])
        for control in ["stock", "pq", "b3"]:
            if control not in obs:
                continue
            for arm in sorted(obs):
                if arm != control:
                    for key in metric:
                        print(path.split("/")[-1], arm, control, key, n,
                              *compare(obs, n, arm, control, key), sep="\t")
