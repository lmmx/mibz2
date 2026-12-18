"""Score every observation from the frozen primary and guard grids."""
from collections import Counter
import json
import math
from statistics import mean, median, stdev

from measure import ARMS, COUNTS, RESULTS, digest, inputs, parse, read_rows
from run import GUARDS, SEED, order

T7 = 2.3646242510102993
PRIMARY = ("api_ns", "wall_ns", "api_cpu_us", "process_cpu_us", "rss_kib", "minor", "process_ns")
COMPARISONS = ("BS", "ES", "EB", "QS", "QB", "QE", "TS", "TB", "TE", "TQ")


def validate():
    env = json.loads((RESULTS / "environment.json").read_text())
    assert env["seed"] == SEED
    for name, value in env["validation"].items():
        assert digest(RESULTS / name) == value
    rows = read_rows(RESULTS / "paid.tsv")
    launches = (RESULTS / "launch.txt").read_text().splitlines()
    assert len(rows) == 56 and len(launches) == 112
    reference = {(r["name"], r["arm"]): r for r in read_rows(RESULTS / "verification.tsv")
                 if r["mode"] == "service"}
    cells = {}
    for idx, ((name, r, arm), row) in enumerate(zip(order(), rows, strict=True)):
        assert row["arm"] == arm and int(row["round"]) == r and row["case"] == name
        assert int(row["slot"]) == idx + 1
        assert launches[2 * idx].split() == [str(idx + 1), name, str(r), arm, row["utc"]]
        code, status = launches[2 * idx + 1].split(" ", 1)
        assert code == "0" and all(int(row[k]) == v for k, v in parse(status).items())
        check = reference[name, arm]
        assert all(row[k] == check[k] for k in COUNTS[:5])
        assert int(row["bytes"]) == inputs()[name][2]
        for key in row:
            if key not in ("case", "utc", "arm", "load1"):
                row[key] = int(row[key])
        assert 0 < row["api_ns"] <= row["wall_ns"] <= row["process_ns"]
        row["process_cpu_us"] = row["user_us"] + row["system_us"]
        row["api_cpu_us"] = (row["user"] + row["system"]) * 1e6 / env["ticks"]
        row["load1"] = float(row["load1"])
        cells.setdefault((name, arm), []).append(row)
    return cells


def estimate(x, y):
    """Geometric mean and paired 95% Student interval for eight ratios."""
    v = [math.log(a / b) for a, b in zip(x, y, strict=True)]
    assert len(v) == 8
    center = mean(v)
    radius = T7 * stdev(v) / math.sqrt(len(v))
    return math.exp(center), math.exp(center - radius), math.exp(center + radius), sum(z < 0 for z in v)


def primary(cells):
    def series(arm, field):
        return [v[field] for v in cells["wiki4", arm]]

    print("Wikidata x4, per-arm medians")
    print("arm api_ms read_ms API_cpu_ms total_cpu_ms RSS_MiB api_minor api_major"
          " process_ms GB/s budget capacity workers")
    for a in ARMS:
        def med(k):
            return median(series(a, k))
        print(a, *(f"{n:.4f}" for n in (
            med("api_ns") / 1e6, med("wall_ns") / 1e6, med("api_cpu_us") / 1e3,
            med("process_cpu_us") / 1e3, med("rss_kib") / 1024, med("minor"), med("major"),
            med("process_ns") / 1e6, med("bytes") / med("api_ns"))),
            med("budget"), med("capacity"), med("workers"))
    estimates = {}
    print("\nmetric pair ratio low high faster/8")
    for field in PRIMARY:
        for a, b in COMPARISONS:
            stats = estimate(series(a, field), series(b, field))
            estimates[field, a + b] = stats
            print(field, f"{a}/{b}", *(f"{x:.6f}" for x in stats[:3]), stats[3])
    print("\nFrozen numerical screen (memory and exactness require separate inspection)")
    for a in "QT":
        ratio, _, upper, _ = estimates["api_ns", a + "S"]
        gates = dict(stock=ratio <= .95, b3=estimates["api_ns", a + "B"][0] < 1,
                     eager=estimates["api_ns", a + "E"][0] < 1, upper=upper < 1,
                     cpu=estimates["api_cpu_us", a + "S"][0] < 1)
        print(a, "develop" if all(gates.values()) else "hold", gates,
              "plan threshold", ratio <= .90)
    rows = [r for a in ARMS for r in cells["wiki4", a]]
    print("\nPrimary interference and faults")
    for field in ("load1", "nr_throttled", "throttled_us", "major", "process_major"):
        v = [r[field] for r in rows]
        print(field, min(v), median(v), max(v))
    share = [r["process_cpu_us"] / r["group_us"] for r in rows]
    print("process CPU share of cgroup", min(share), median(share), max(share))


def guards(cells):
    print("\nGuards, one row per point")
    print("case arm workers api_ms read_ms API/stock API/B3 process_CPU_ms RSS_MiB API_minor API_major")
    for case in GUARDS:
        stock = cells[case, "S"][0]["api_ns"]
        b3 = cells[case, "B"][0]["api_ns"]
        for a in "SBQT":
            [row] = cells[case, a]
            api = row["api_ns"]
            print(case, a, row["workers"], *(f"{n:.5f}" for n in (
                api / 1e6, row["wall_ns"] / 1e6, api / stock, api / b3, row["process_cpu_us"] / 1e3,
                row["rss_kib"] / 1024)), row["minor"], row["major"])


def diagnostics():
    for table in ("differential-small.tsv", "differential.tsv"):
        rows = read_rows(RESULTS / table)
        outcomes = Counter(r["outcome"].split()[0] for r in rows)
        print(table, dict(outcomes), "accepted a new program on",
              sum(r["audit_programs"] not in ("0", "-") for r in rows), "successful inputs")
    print("\nJoin ledger x4")
    print("arm buffers pre program metadata tape_over_call capacity_at_join raw final declines")
    for row in read_rows(RESULTS / "verification.tsv"):
        if row["name"] == "wiki4" and row["arm"].endswith("-audit-dev"):
            print(*(row[k] for k in ("arm", "buffers", "pre", "program", "metadata", "tape",
                                     "bytes_at_join", "raw", "final", "declines")))


if __name__ == "__main__":
    data = validate()
    primary(data)
    guards(data)
    diagnostics()
