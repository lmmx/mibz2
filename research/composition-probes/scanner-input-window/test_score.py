#!/usr/bin/env python3
"""score.py on synthetic rows: one case for each clause of the frozen rule."""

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
                        "corpus": corpus,
                        "threads": t,
                        "arm": f"{arm}@child.sh",
                        "wall": noise * (wall.get((corpus, t), 1.0) if new else 1.0),
                        "rss_kb": 60000 * (rss.get((corpus, t), 1.0) if new else 1.0),
                        "hash": corpus,
                        "termination": "success",
                    }


def verdict(runs):
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as f:
        f.writelines(json.dumps(r) + "\n" for r in runs)
        f.flush()
        out = io.StringIO()
        try:
            with contextlib.redirect_stdout(out):
                score.main([f.name])
        except SystemExit as e:
            return str(e).split(":")[0]
        return out.getvalue().split()[-1]


for name, (wall, rss, want) in CASES.items():
    got = verdict(rows(wall, rss))
    assert got == want, f"{name}: {got}, not {want}"
all_rows = list(rows(GAIN, {}))
assert verdict(all_rows[:-1]) == "INVALID", "a missing run"
assert verdict(all_rows[:-1] + [{**all_rows[-1], "hash": "x"}]) == "INVALID", "a wrong output"
print(f"score.py: {len(CASES) + 2} cases")
