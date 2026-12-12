"""Apply the frozen service-price test to an immutable archive. Offline analysis only."""

import csv
import hashlib
import io
import json
import statistics
import sys
import tarfile
from pathlib import Path

DIGEST = "cb5c1741d74b5204d3ebf88fc4e7ae77a5556d8d22045f6926abdb755b06d976"
PIN = "fa25974a0aa88edc82facaeeb8c22427fe446844"
DIR = "run-20261207T090829Z"
GOAL_NS = 838800784 / 10


def measured(path):
    """Extract paid scanner intervals for the issued jobs in each actual round."""
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != DIGEST:
        raise ValueError("wrong timeline archive")
    result = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        assert PIN.encode() in archive.extractfile(f"{DIR}/commits.txt").read()
        assert not json.load(archive.extractfile(f"{DIR}/score.json"))["problems"]
        for row in map(json.loads, archive.extractfile(f"{DIR}/raw_runs.jsonl")):
            if row["arm"] != "Ca0nLt":
                continue
            r, child = row["round"], row["child"]
            assert r not in result and row["rc"] == 0 and not row["timed_out"]
            assert child["traced"] and child["termination"] == "success"
            assert (child["blocks"], child["out"]) == (1724, 838800784)
            assert (child["threads"], child["window"], child["lazy"]) == (8, 32, True)
            (scanner,) = [t for t in child["timeline"] if t["name"] == "mibz2-scan"]
            result[r] = service(scanner["marks"])
    assert len(result) == 12
    return result


def service(marks):
    """Integrate SlotGot to Issued, subtracting nested input waits exactly once."""
    spans = []
    start = pause = None
    prev = 0
    for t, kind, i, *_ in marks:
        assert t >= prev
        prev = t
        if kind == "SlotGot":
            assert start is None
            start = t
        elif kind == "InputWait":
            assert start is not None and pause is None
            pause = t
        elif kind in ("InputGot", "InputEnd"):
            assert pause is not None
            start += t - pause
            pause = None
        elif kind == "Issued":
            assert i == len(spans) and pause is None and start is not None and t >= start
            spans.append(t - start)
            start = None
    # The scanner takes one more slot in order to discover EOF.
    assert pause is None and start is not None and len(spans) == 1724
    return spans


def load(path):
    """Keep raw counts integral."""
    with path.open() as f:
        return [{k: int(v) for k, v in r.items()} for r in csv.DictReader(f, delimiter="\t")]


def screen(times):
    """Use the original twelve rounds in every cell."""
    middle = statistics.median(times)
    fits = sum(t <= GOAL_NS for t in times)
    return round(middle / 1e6, 4), fits, middle <= GOAL_NS and fits >= 8


def summary(*args):
    """Send summaries to stderr and raw rows to stdout."""
    print(*args, file=sys.stderr)


def report(path, folder):
    """Cross-check the lookup census before scaling each scan."""
    spans = measured(path)
    rows = load(folder / "native.tsv")
    grid = load(folder / "grid.tsv")
    assert [t["i"] for t in rows] == list(range(1724))
    assert [x["w"] for x in grid] == list(range(10, 25))
    assert sum(t["symbols"] for t in rows) == 4 * 24979299
    assert sum(t["raw"] for t in rows) == 4 * 209706557
    assert sum(t["strips"] for t in rows) == 4 * 15148086
    assert sum(t["tagbits"] for t in rows) == 4 * 73083048
    assert sum(t["end"] - t["start"] for t in rows) == 4 * 93636008
    for t in rows:
        base = rows[t["i"] % 431]
        for field in ("start", "end"):
            assert t[field] - base[field] == 8 * 11854933 * (t["i"] // 431)
        assert t["symbols"] == t["special"] + t["single"] + 2 * t["pair"] + 3 * t["triple"]
        for w in range(10, 25):
            assert t[f"w{w}"] == base[f"w{w}"]
    native = [sum(t[k] for k in ("special", "single", "pair", "triple", "retry")) for t in rows]
    n = sum(native)
    summary(
        "native",
        n,
        "retry",
        sum(t["retry"] for t in rows),
        "scan",
        screen([sum(a) for a in spans.values()]),
    )
    summary("W geometry global, geometry blockwise, relaxed, whole, revisit fraction")
    dest = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    dest.writerow(
        ("w", "round", "scan_ns", "equal_price_ns", "block_price_ns", "cross_ns", "whole_ns")
    )
    for g in grid:
        w = g["w"]
        warm = [t[f"w{w}"] for t in rows]
        assert sum(warm) == g["geometry"] and g["cross"] <= g["geometry"] <= g["whole"]
        assert g["deferred_lines"] <= g["payload_lines"]
        tests = []
        for r, s in sorted(spans.items()):
            total = sum(s)
            estimates = (
                total * sum(warm) / n,
                sum(a * b / c for a, b, c in zip(s, warm, native, strict=True)),
                total * g["cross"] / n,
                total * g["whole"] / n,
            )
            tests.append(estimates)
            dest.writerow((w, r, total, *(round(t, 2) for t in estimates)))
        summary(
            w,
            *map(screen, zip(*tests, strict=True)),
            round(g["deferred_lines"] / g["payload_lines"], 5),
        )


if __name__ == "__main__":
    report(Path(sys.argv[1]), Path(sys.argv[2]))
