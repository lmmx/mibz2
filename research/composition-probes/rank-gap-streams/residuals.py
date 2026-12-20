"""Which pairs set the medians? Decompose those same rounds to avoid adding medians."""
import csv
import json
from pathlib import Path
from statistics import median

DATA = Path(__file__).resolve().parent / "results"
PINNED = DATA / "rust-1.99.1"


def report(build, group, keys):
    predicted = json.loads((PINNED / "prediction.json").read_bytes())[build]["worker_ratio"]
    past = json.loads((DATA / "worker.json").read_bytes())[build][group]["paired_median"]
    point = json.loads((PINNED / "worker.json").read_bytes())[build][group]["paired_median"]
    with (PINNED / f"worker-{build}.tsv").open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    pairs = []
    for i in range(15):
        a = {r["arm"]: r for r in rows[2*i:2*i+2]}
        before, after = [[int(a[arm][key]) for key in keys] for arm in ("control", "rank")]
        ratio = sum(after) / sum(before)
        parts = {key: (v-u)/1e6 for key, u, v in zip(keys, before, after)}
        pairs.append((ratio, i, sum(before), sum(after), parts))
    r, i, t, _, parts = sorted(pairs)[7]
    assert r == point
    return dict(prior=past, pinned=r, shift_pp=100*(r-past), miss_pp=100*(r-predicted),
                median_round=i, delta_ms_by_set={k.removesuffix("_ns"): v for k,v in parts.items()},
                expected_change_ms=t*(predicted-1)/1e6,
                rank_first=median(row[0] for row in pairs[1::2]),
                control_first=median(row[0] for row in pairs[::2]),
                total_time_ratio=sum(p[3] for p in pairs)/sum(p[2] for p in pairs))


if __name__ == "__main__":
    groups = {"train": ["train_ns"], "held": ["held_ns"], "open": ["train_ns", "held_ns"],
              "all": ["train_ns", "held_ns", "other_ns"]}
    print(json.dumps({b: {g: report(b,g,keys) for g,keys in groups.items()}
                      for b in ("default", "jcc32")}, indent=2))
