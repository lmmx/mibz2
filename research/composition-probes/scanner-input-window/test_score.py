#!/usr/bin/env python3
"""score.py on synthetic batches in the archived shape: one case for each clause of the rule."""

import contextlib
import io
import json
import pathlib
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import score  # noqa: E402

GAIN = {("wikidata-x4", 10): 0.95}
# name: (wall ratios, peak RSS ratios, last word)
CASES = {
    "gain": (GAIN, {}, "ADMIT"),
    "level": ({}, {}, "STOP"),
    "a gain at four threads only": ({("wikidata", 4): 0.95}, {}, "STOP"),
    "a Wikidata cell slower": ({**GAIN, ("wikidata", 4): 1.03}, {}, "STOP"),
    "text one per cent slower": ({**GAIN, ("text", 8): 1.01}, {}, "ADMIT"),
    "text three per cent slower": ({**GAIN, ("text", 8): 1.03}, {}, "STOP"),
    "random four per cent slower": ({**GAIN, ("random", 20): 1.04}, {}, "ADMIT"),
    "random seven per cent slower": ({**GAIN, ("random", 20): 1.07}, {}, "STOP"),
    "a Wikidata cell slower at sixteen threads": ({**GAIN, ("wikidata-x4", 16): 1.03}, {}, "STOP"),
    "memory": (GAIN, {("text", 4): 1.2}, "STOP"),
}


def rows(wall, rss):
    for rnd in range(score.ROUNDS):
        for corpus in score.CORPORA:
            for t in score.THREADS:
                for arm in ("window", "copied"):
                    new = arm == "window"
                    noise = 1 + 0.004 * ((rnd * 7 + t + len(arm)) % 3)
                    yield {
                        "round": rnd,
                        "position": 0,
                        "file": f"some/corpora/{corpus}.bz2",
                        "threads": t,
                        "arm": f"{arm}@child.sh",
                        "wall": noise * (wall.get((corpus, t), 1.0) if new else 1.0),
                        "rss_kb": 60000 * (rss.get((corpus, t), 1.0) if new else 1.0),
                        "hash": corpus,
                        "termination": "success",
                    }


def verdict(runs):
    """Score the runs as the runner archives them: rounds 0-7 and 8-15 in two batch files."""
    with tempfile.TemporaryDirectory() as d:
        paths = [pathlib.Path(d) / f"batch-{i:04d}.json" for i in range(2)]
        for i, path in enumerate(paths):
            half = [r for r in runs if (r["round"] >= 8) == bool(i)]
            path.write_text(json.dumps({"index": i, "samples": half}))
        out = io.StringIO()
        try:
            with contextlib.redirect_stdout(out):
                score.main(paths)
        except SystemExit as e:
            return str(e).split(":")[0]
        return out.getvalue().split()[-1]


for name, (wall, rss, want) in CASES.items():
    got = verdict(list(rows(wall, rss)))
    assert got == want, f"{name}: {got}, not {want}"
good = list(rows(GAIN, {}))
last = good[-1]
BROKEN = {
    "a missing run": good[:-1],
    "a repeated run": good + [last],
    "a wrong output": good[:-1] + [{**last, "hash": "x"}],
    "a round past the last": good + [{**last, "round": score.ROUNDS}],
    "a negative round": good + [{**last, "round": -1}],
    "a time that is not a number": good[:-1] + [{**last, "wall": float("nan")}],
    "a zero time": good[:-1] + [{**last, "wall": 0}],
    "no peak RSS": good[:-1] + [{**last, "rss_kb": None}],
    "a failed run": good[:-1] + [{**last, "termination": "signal"}],
    "an unregistered thread count": good + [{**last, "threads": 6}],
}
for name, runs in BROKEN.items():
    got = verdict(runs)
    assert got == "INVALID", f"{name}: {got}, not INVALID"
print(f"score.py: {len(CASES) + len(BROKEN)} cases")
