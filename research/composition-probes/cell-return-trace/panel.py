"""Run the exact consumer boundary with identical input panels and no unpriced bypass."""

import hashlib
from pathlib import Path
import subprocess
import sys
from cost import ROOT, archived, groups

from census_corpora import CORPORA

WD = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
FIELDS = (
    "index n m H B U gaps actions A nonempty unit_work longest cuts multi repaired "
    "repairs chart output steps metadata spiral tail"
).split()


def command(program, action, name, source):
    if name == "wikidata":
        assert hashlib.sha256(source.read_bytes()).hexdigest() == WD
    r = subprocess.run(
        ["taskset", "-c", "2", program, action, source], check=False, text=True, capture_output=True
    )
    print(name, r.stderr.strip(), file=sys.stderr, flush=True)
    if r.returncode:
        print(r.stdout[-1200:], file=sys.stderr)
        r.check_returncode()
    tag, size, out, workers, count = r.stderr.split()
    assert tag == "exact" and int(size) == source.stat().st_size and int(out) > 0
    assert int(workers) in (0, 1)
    assert int(count) == (233 if name == "wikidata" else 0)
    assert len(r.stdout.splitlines()) == int(count)
    print(r.stdout, end="", flush=True)


def observations(file):
    ref = archived()
    data = []
    for j, (line, original) in enumerate(zip(file.read_text().splitlines(), ref, strict=True)):
        extra = ["promoted", "escaped", "gaps_read"]
        if len(line.split()) == len(FIELDS) + 4:
            extra.append("ticks")
        fields = FIELDS + (extra if len(line.split()) > len(FIELDS) else [])
        r = dict(zip(fields, map(int, line.split()), strict=True))
        if "ticks" in r:
            assert 4 * r["ticks"] <= r["U"] + r["B"]
        if "promoted" in r:
            assert r["promoted"] <= 2 and r["escaped"] <= 16 * r["promoted"]
            assert r["gaps_read"] <= r["B"]
        assert r["index"] == j and all(r[k] == v for k, v in original.items())
        assert r["metadata"] == 1
        assert r["actions"] <= 2 * r["H"] + 1 <= 32767
        assert r["multi"] <= r["cuts"] <= r["actions"] - 1
        assert r["repaired"] <= r["repairs"] <= 15 * r["repaired"]
        assert 0 < r["gaps"] <= r["B"] <= r["m"]
        assert r["U"] + r["B"] <= r["n"]
        if data:
            assert data[0].keys() == r.keys()
        data.append(r)
    print(" ".join(data[0]))
    print(
        "split U+B gaps actions cells cuts multi repaired repairs extra_pct longest max_chart max_output max_total steps spirals"
        + (" promoted escaped gaps_read" if "escaped" in data[0] else "")
        + (" ticks tail_work ideal_parallel work_pct4" if "ticks" in data[0] else "")
    )
    for name, s in groups():
        sub = data[s]
        column = lambda k: sum(r[k] for r in sub)
        e = column("B") + column("U")
        nc = sum((r["n"] + 15) // 16 for r in sub)
        load = []
        if "ticks" in data[0]:
            t = column("ticks")
            tail = e - 4 * t
            load = [tail, f"{e / (t + tail):.6f}", f"{400 * t / e:.6f}"]
        print(
            name,
            e,
            column("gaps"),
            column("actions"),
            nc,
            column("cuts"),
            column("multi"),
            column("repaired"),
            column("repairs"),
            f"{100 * column('repairs') / e:.6f}",
            *(max(r[k] for r in sub) for k in ("longest", "chart", "output")),
            max(r["chart"] + r["output"] for r in sub),
            column("steps"),
            column("spiral"),
            *(column(k) for k in extra if k in data[0]),
            *load,
        )


if __name__ == "__main__":
    action, name = sys.argv[1:]
    if action == "summary":
        observations(Path(name))
    else:
        assert action in ("audit", "measure")
        for dataset, source in CORPORA:
            if action == "audit" or dataset == "wikidata":
                command(Path(name).resolve(), action, dataset, source)
