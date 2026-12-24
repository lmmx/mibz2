"""Check the archived cohorts, charges and exactness summaries without decoding again."""

import hashlib
import itertools
from collections import defaultdict
from pathlib import Path
import subprocess as sp
import sys

from prices import data

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"
TRAIN = ("text", "wiki", "pattern")
HELD = ("docs", "articles", "source", "held", "phase", "random", "wikidata")
ARMS = ("dynamic", "carry", "cuts")


def checked():
    """All checked training builds report the same per-stream hashes and transcript."""
    cases = {}
    transcripts = set()
    for arm, name in zip(ARMS, ["old", "carry", "cuts"], strict=True):
        lines = (RESULTS / (name + "-checks.txt")).read_text().splitlines()
        checks = 0
        for row in map(str.split, lines):
            if row and row[0] in TRAIN:
                assert row[1:4] == ["0", arm, "checked"]
                assert cases.setdefault(row[0], row[4:]) == row[4:]
                checks += 1
            if row[1:2] == ["streams"]:
                assert row[2:6] == ["150", "delivered", "transcript", "195127494"]
                transcripts.add(row[6])
        assert checks == 3 and len(cases) == 3
    assert len(transcripts) == 1
    logs = (RESULTS / "joined.txt").read_text().splitlines()
    assert len(logs) == 5 and all(r.split()[-1] in transcripts for r in logs)
    return cases


def trial(row):
    """Key one observed process and all of its blocks."""
    return tuple(row[k] for k in ["input", "round", "position", "arm"])


def paired(variant, expected):
    """Compare each ordered sequence with the independent untimed LF-check build."""
    arms = ["base", "dynamic"] + ([] if variant == "oracle" else [variant])
    calls = data(RESULTS / (variant + ".tsv"))
    blocks = data(RESULTS / (variant + "-blocks.tsv"))
    rows = defaultdict(list)
    for b in blocks:
        rows[trial(b)].append(b)
    assert len(calls) == len(rows) == 15 * len(arms)
    assert {(c["input"], c["round"], c["arm"]) for c in calls} == set(
        itertools.product(TRAIN, range(5), arms)
    )
    for c in calls:
        group = rows.pop(trial(c))
        for k in ["c", "e", "cw", "ew"]:
            assert c[k] == sum(b[k] for b in group)
        key = "\n".join(f"OK {b['rows']} {b['records']} {b['primary']}" for b in group)
        digest = hashlib.sha256(key.encode()).hexdigest()
        assert expected[c["input"]] == [
            str(len(group)),
            str(sum(b["rows"] for b in group)),
            "delivered",
            str(c["bytes"]),
            "keys",
            digest,
        ]
    assert not rows
    score = sp.check_output([sys.executable, HERE / "prices.py", RESULTS, variant])
    assert score == (RESULTS / (variant + ".txt")).read_bytes()
    print(
        variant,
        len(calls),
        "calls",
        len(blocks),
        "matched block charges",
        score.splitlines()[-1].decode(),
    )


def held():
    """Parallel check lines are sorted, so compare hashes only within each placement."""
    lines = (RESULTS / "held-checks.txt").read_text().splitlines()
    need = set(itertools.product(HELD, ["0", "w10"], ARMS))
    keys = {}
    totals = defaultdict(list)
    for case, mode, arm, marker, count, rows, label, size, tag, digest in map(str.split, lines):
        need.remove((case, mode, arm))
        assert (marker, label, tag) == ("checked", "delivered", "keys")
        assert keys.setdefault((case, mode), digest) == digest
        totals[mode, arm].append((int(count), int(rows), int(size)))
    assert not need
    for observations in totals.values():
        assert tuple(map(sum, zip(*observations, strict=True))) == (415, 339531079, 618149887)
    print(len(lines), "held calls", sum(x[2] for ys in totals.values() for x in ys), "bytes")


if __name__ == "__main__":
    reference = checked()
    for panel in ("oracle", "carry", "cuts"):
        paired(panel, reference)
    assert (
        sp.check_output([sys.executable, HERE / "traffic.py"])
        == (RESULTS / "stores.txt").read_bytes()
    )
    held()
