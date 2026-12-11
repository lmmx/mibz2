"""Compare the final co-evolved five-fact rules (window-256-*.txt) with Smart LTR call for call."""
import re
from pathlib import Path
from random import Random
from runpy import run_path
HERE = Path(__file__).resolve().parent
W = run_path(str(HERE / "window.py"))
STATES, READ = W["STATES"], W["read_rule"]
smart = {s: "M" for s in STATES}
rng = Random(11)
tapes = [W["TILES"]["repaired"](16)[1], W["MODEL"]["pattern"](2048, "1110", "1100")[0]]
for m in (64, 256, 1024):
    for _ in range(30):
        tapes.append(W["JOIN"]([1] + [rng.randrange(2) for _ in range(m - 2)] + [1])[0])
for f in sorted(HERE.glob("window-256-*.txt")):
    rule_name = re.findall(r"^\s+\d+\s+([MB]{32})", f.read_text(), re.M)[-1]
    rule = dict(zip(STATES, rule_name))
    diff = [READ(t, rule) - READ(t, smart) for t in tapes]
    print(f"{f.name:24} {rule_name}  differs on {sum(d != 0 for d in diff)} of {len(tapes)} tapes; "
          f"cost difference range {min(diff):+d}..{max(diff):+d}")
