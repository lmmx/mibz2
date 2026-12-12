"""Reproduce the historical pulse table, then measure paired progress at fixed places."""

import contextlib
import csv
import hashlib
import io
import json
import runpy
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path
from statistics import median
from types import SimpleNamespace

PIN = "1901c3bbc12f529eb16f2d4f1adc311d488727cf"
SHA = "64162665416ce23ac69c16667e80a7bac749415d804c652d99436de9eeeb0973"
REPORT = "docs/journal/2026-11-24-algorithm-level/math-targets/data/character-stage2/report.txt"
TARGETS = (799, 849, 999, 1230, 1661, 1723)
START, ISSUE, END = 14, 9, 15


def show(revision):
    return subprocess.check_output(["git", "show", revision], text=True)


def check(ok, why):
    if not ok:
        raise ValueError(why)


def reproduce(d):
    script = d / "stage.py"
    script.write_text(show(PIN + ":bench/character_stage2.py"))
    cells = dict(enumerate(json.loads((d / "plan.json").read_text())["cells"]))

    def find(section, k, arm):
        return next(
            i for i, c in cells.items() if (c["section"], c["k"], c["arm"]) == (section, k, arm)
        )

    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        runpy.run_path(str(script))["pulses"](SimpleNamespace(out=d), None, cells, find)
    check(buf.getvalue().strip() in show("7e6daa1f1:" + REPORT), "published table")
    check(PIN == (d / "commit.txt").read_text().strip(), "pin")
    check("i9-10900K" in (d / "lscpu.txt").read_text(), "cpu")
    check(
        "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
        in (d / "inputs.sha256").read_text(),
        "input",
    )
    runs = {}
    layout = None
    for line in (d / "runs.jsonl").read_text().splitlines():
        row = json.loads(line)
        if row.get("section") != "pulse" or row["k"] != 8:
            continue
        ci, b, a = row["cell"], row["block"], row["arm"]
        check(cells[ci]["arm"] == a and (b, a) not in runs, "arm")
        check(
            row["kind"] == "decode"
            and row["on"] == 1
            and row["identities_ok"]
            and row["window"] == 32
            and row["blocks"] == 1724
            and row["majflt"] == 0,
            "decode",
        )
        check(("range[600..800]" in row["treat"]) == (a != "base"), "range")
        data = [
            tuple(map(int, s.split()))
            for s in (d / f"pulse-c{ci:03}-b{b:02}.tsv").read_text().splitlines()
        ]
        check(
            len(data) == 1724 and sum(x[5] for x in data) == row["bytes"] == 838800784, "delivery"
        )
        layout = layout or [x[1:6] for x in data[:431]]
        for i, x in enumerate(data):
            check(x[0] == i and x[1:6] == layout[i % 431], "same input")
            check(x[START] <= x[ISSUE] <= x[11] <= x[12] <= x[13] <= x[END], "order")
            if i:
                check(data[i - 1][END] <= x[END], "caller")
        runs[b, a] = data
    check(set(runs) == {(b, a) for b in range(6) for a in ("base", "A3", "A7")}, "missing")
    return runs, layout


def join(layout):
    def table(rev, field, value):
        sep = "," if rev.endswith(".csv") else "\t"
        rows = [
            r for r in csv.DictReader(io.StringIO(show(rev)), delimiter=sep) if r[field] == value
        ]
        check([int(r["block"]) for r in rows] == list(range(431)), "block order")
        return [{k: int(v) for k, v in r.items()} for r in rows]

    one = table(
        "fbc4deb1e40151509d1850e72cee51080128878a:research/synthesis/retire/actual.csv", "W", "32"
    )
    strict = table(
        "e44f205591306bc8b4f181f8b4039710e3a363a7:research/inverse-floor/strict.tsv", "h", "0"
    )
    alarm = table(
        "2a8e453514979103de0efce66093c1692fa854ef:research/inverse-floor/anchors.tsv", "mode", "1"
    )
    for l, x, y, z in zip(layout, one, strict, alarm, strict=True):
        check(l[1] == x["n"] == z["n"], "length")
        check(
            x["defs"] == y["strict"]
            and x["calls"] == y["copies"]
            and x["old_defs"] == y["eligible"] == y["strict"] + y["equal"],
            "strict",
        )
    check(sum(z["counts"] for z in alarm) == 12029, "count")
    for name, rows, fields in (
        ("synthesis", one, ["defs", "calls", "n"]),
        ("inverse", strict, ["equal", "pulls"]),
        ("ordinal", alarm, ["counts", "alarms"]),
    ):
        print(name, {k: sum(r[k] for r in rows[169:369]) for k in fields}, file=sys.stderr)


def measure(runs):
    out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    out.writerow(
        (
            "arm",
            "round",
            "place",
            "consumed_ms",
            "issued_ms",
            "lag_ms",
            "passage_ms",
            "paired_passage_ms",
        )
    )

    def passage(r):
        durations = [r[q + 199][END] - r[q][START] for q in range(169, 1724, 431)]
        return durations[1] - median([durations[i] for i in [0, 2, 3]])

    for arm in ("A3", "A7"):
        debt = []
        for b in range(6):
            t, base = runs[b, arm], runs[b, "base"]

            def delta(q, key):
                return t[q][key] - base[q][key] - t[600][START] + base[600][START]

            debt.append([delta(q, END) for q in TARGETS])
            for q in TARGETS:
                end, issue = delta(q, END), delta(q, ISSUE)
                out.writerow(
                    (
                        arm,
                        b,
                        q,
                        *[
                            x / 1e6
                            for x in (
                                end,
                                issue,
                                end - issue,
                                passage(t),
                                passage(t) - passage(base),
                            )
                        ],
                    )
                )
        n = sum(r[3] > r[0] / 2 > 0 for r in debt)
        center = median(r[3] for r in debt) / 1e6
        print(arm, n, center, n >= 5 and center > 2, file=sys.stderr)


def main(path):
    check(hashlib.sha256(path.read_bytes()).hexdigest() == SHA, "archive")
    with tempfile.TemporaryDirectory() as work, tarfile.open(path) as tar:
        d = Path(work)
        for m in tar:
            if m.isfile():
                (d / Path(m.name).name).write_bytes(tar.extractfile(m).read())
        runs, layout = reproduce(d)
        join(layout)
        measure(runs)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
