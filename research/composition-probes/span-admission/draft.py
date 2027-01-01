"""Emit an unregistered review copy only. Preserve all original decision code."""
import hashlib
import json
from pathlib import Path
import sys

from inputs import HERE, ROOT, PLAN

sys.path.insert(0, str(HERE / "i9"))
import arms
import score
import validate

original = json.loads(PLAN.read_bytes())
assert score.coop.registration_digest(original) == "e66ba1ecf7d2a8f1cb7bf3b612493b2f6a0330fb80de4f1febf6ac706b4352b3"
plan = json.loads(PLAN.read_text().replace("stream-critpath", "span-admission"))
assert plan["decision_rule"] == original["decision_rule"]
plan.update(
    question="Does budgeting decoder owners by BZh level on runs of short spans and reserving caller delivery at one block of backlog recover periodic-stream performance and memory while keeping most of the Wikidata acceleration in ordinary BzReader::parallel Read?",
    note="One new comparison to v0.5.42. #4233 remains LOSS. No repeat or release. See research/composition-probes/span-admission/FORECAST-B.md and README.md. Give upigz 0.1.6 the first workstation slot.",
    prediction={
        "basis":"Frozen at 98e26fb91 before B, informed by #4238 and retired A. Ratios are candidate/stock.",
        "wikidata@10T":[0.85,0.93], "wikidata-x4@10T":[0.85,0.93],
        "text@10T wall and last byte":[0.85,1.00], "records and random@10T":[0.82,0.96],
        "runs and onebyte@10T":[0.65,0.90], "pattern@10T":[0.95,1.12],
        "pattern-gen@10T":[0.88,1.02], "pattern-gen CPU@10T":[0.55,0.90],
        "pattern-gen peak RSS growth MiB@10T":"<0",
        "wikidata RSS growth MiB@10T":[6,16], "wikidata-x4 RSS growth MiB@10T":[4,16],
        "every file@2T":[0.97,1.03],
    },
)
plan["roles"]["candidate"] = arms.CAND
assert arms.CAND == "b6e1733f8505860c775bfa73a3b70f9422848e51"
for group in (plan["sources"],plan["measure"]["builds"]):
    for path in group:
        group[path] = hashlib.sha256((ROOT/path).read_bytes()).hexdigest()
assert list(plan["measure"]["files"].values()) == list(original["measure"]["files"].values())
dest = HERE/"review-copy.json"
dest.write_text(json.dumps(plan,indent=2)+"\n")
score.PLAN = dest
validate.main(False)
