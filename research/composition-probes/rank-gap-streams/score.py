"""Apply the A1 rule to the frozen local worker pairs."""
import csv
import sys
import json
from pathlib import Path
from statistics import median

DATA = Path(__file__).resolve().parent / "results"


def score(build, prediction):
    with (DATA / f"worker-{build}.tsv").open() as f:
        series = list(csv.DictReader(f, delimiter="\t"))
    assert len(series) == 30
    assert "233 canonical arena pairs identical" in (DATA / f"arena-{build}.txt").read_text()
    assert "431 blocks, 233 selected, 0 retries, 209700196 bytes" in (
        DATA / f"worker-{build}.txt"
    ).read_text()
    result = {}
    for group in ("train", "held", "open", "all"):
        keys = {
            "train": ["train_ns"],
            "held": ["held_ns"],
            "open": ["train_ns", "held_ns"],
            "all": ["train_ns", "held_ns", "other_ns"],
        }[group]
        pairs = []
        for i in range(15):
            rows = series[2*i:2*i+2]
            assert [int(r["round"]) for r in rows] == [i, i]
            time = {row["arm"]: sum(int(row[k]) for k in keys) for row in rows}
            pairs.append((time["control"], time["rank"]))
        ratios = [r/c for c, r in pairs]
        result[group] = dict(
            control_med_ms=median(c for c, _ in pairs)/1e6,
            rank_med_ms=median(r for _, r in pairs)/1e6,
            paired_median=median(ratios), wins=sum(r < c for c, r in pairs),
            prediction_miss_pp=(median(ratios)-prediction["worker_ratio"])*100)
    result["passes"] = prediction["wall_ratio"] <= 0.99 and result["held"]["paired_median"] < 1
    return result


if __name__ == "__main__":
    if len(sys.argv) > 1:
        DATA = Path(sys.argv[1]).resolve()
    estimates = json.loads((DATA / "prediction.json").read_text())
    print(json.dumps({b: score(b, p) for b, p in estimates.items()}, indent=2))
