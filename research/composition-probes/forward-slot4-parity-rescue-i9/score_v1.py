#!/usr/bin/env python3
"""Variant V1's registered rule (REGISTRATION.md section 7) over its two final bundles, and the
composite reading with attempt 1's frozen cells (results/attempt1-score.json).

    python3 score_v1.py WIKIDATA4_BUNDLE TEXT14_BUNDLE
"""

import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import score  # noqa: E402

V1_CELLS = ("wikidata/4", "text/1", "text/4")


def v1(report, arm):
    cells = {k: report[k] for k in V1_CELLS}
    if not all(c["valid"] for c in cells.values()):
        return {"verdict": "V1-INVALID"}
    w = cells["wikidata/4"][arm]["wall"]
    wiki = "GAIN" if w[2] < 1 else "HARM" if w[1] > 1 else "NEUTRAL"
    text = {}
    for k in ("text/1", "text/4"):
        t = cells[k][arm]["wall"]
        text[k] = ("HARM bounded below 2%" if t[2] <= 1.02 else "HARM") if t[1] > 1 else "no harm"
    return {"wikidata/4": wiki, **text}


def composite(att1, r):
    other = {k: c for k, c in att1["cells"].items() if k not in V1_CELLS}
    arm_rows = {k: c for k, c in other.items() if r["arm"] in c}
    primary_harm = any(
        c["valid"] and c[r["arm"]]["wall"][1] > 1
        for k, c in arm_rows.items()
        if k.split("/")[0] in score.PRIMARY
    )
    repair = any(
        c[r["arm"]]["wall"][0] > score.GUARD_HARM for k, c in arm_rows.items() if k.split("/")[0] in score.GUARDS
    ) or any(c[r["arm"]]["rss"] > score.RSS_REPAIR for c in arm_rows.values())
    gain = any(
        c["valid"] and c[r["arm"]]["wall"][2] < 1
        for k, c in arm_rows.items()
        if k in ("wikidata/8", "wikidata/10")
    )
    v = r["v1"]
    if v.get("verdict") == "V1-INVALID" or primary_harm or repair or not gain or v["wikidata/4"] == "HARM":
        return "NOT TRANSFERRED"
    texts = [v["text/1"], v["text/4"]]
    if any(t == "HARM" for t in texts):
        return "STILL-HARMS"
    if any(t.startswith("HARM") for t in texts):
        return "TRANSFERS WITH A BOUNDED TEXT COST"
    return "TRANSFERS on the original screen's terms"


def main():
    all_cells = {}
    for b in sys.argv[1:]:
        plan, samples = score.load(b)
        all_cells.update(score.cells(plan, samples))
    report = score.score_cells(all_cells)
    att1 = json.loads((HERE / "results/attempt1-score.json").read_text())
    out = {"cells": report, "candidates": {}}
    for arm in score.CANDIDATES:
        r = {"arm": arm, "v1": v1(report, arm)}
        r["composite"] = composite(att1, r)
        out["candidates"][arm] = r
    print(json.dumps(out, indent=1, sort_keys=True))


if __name__ == "__main__":
    main()
