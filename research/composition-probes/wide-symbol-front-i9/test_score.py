"""`python3 test_score.py`: the scorer's verdicts on made-up runs, one per rule."""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

import score


def verdict(edit=None, drop=None, **ratios):
    rows = []
    for c in score.CORPORA:
        for t in score.THREADS:
            for r in range(1, score.ROUNDS + 1):
                for arm in ("wide-whole", "base-whole"):
                    x = 0.1 * (1 + 0.004 * ((r * 7 + len(arm) * r) % 5 - 2))
                    if arm == "wide-whole":
                        x *= ratios.get(c.replace("-", "_"), 0.7 if c in score.GAIN else 1.0)
                    row = dict(arm=f"{arm}@child.sh", corpus=c, threads=t, round=r)
                    rows.append(row | dict(api_s=x, wall=x + 0.05, hash="h"))
    if edit:
        rows[5].update(edit)
    if drop is not None:
        del rows[drop]
    with tempfile.TemporaryDirectory() as d:
        p = Path(d) / "runs.jsonl"
        p.write_text("".join(json.dumps(r) + "\n" for r in rows))
        s = subprocess.run([sys.executable, score.__file__, str(p)], capture_output=True, text=True)
    return (s.stdout + s.stderr).strip().splitlines()[-1].split(":")[0]


assert verdict() == "PASS"
assert verdict(wide_source=0.8) == "PASS"
assert verdict(wide_exe=1.0) == "FAIL"
assert verdict(wide_lib=1.0) == "FAIL"
assert verdict(wide_source=1.02) == "FAIL"
assert verdict(runs=1.03) == "PASS"
assert verdict(runs=1.07) == "FAIL"
for c in ("wikidata_x4", "wikidata", "text"):
    assert verdict(**{c: 1.01}) == "PRIMARY LOSS"
    assert verdict(**{c: 1.01, "wide_exe": 1.0}) == "FAIL"
assert verdict(edit={"hash": "other"}) == "INVALID"
assert verdict(edit={"err": "x"}) == "INVALID"
assert verdict(drop=3) == "INVALID"
print("ok")
