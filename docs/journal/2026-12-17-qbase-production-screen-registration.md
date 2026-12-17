# 0.5.33 Qbase production screen — prospective registration

Status: **draft, not yet frozen.** It freezes when a reviewer other than its author accepts it
and the candidate and runnable pre-merge plan below are pinned and verified. Nothing is
measured before then. Claim: `release-0-5-33` (#3613). Policy: PERFORMANCE-POLICY §2c (a
default-path change to output assembly needs a bounded physical transfer screen before
production merge) and RELEASING §3.4.

## Question

Does the Qbase deferred interval tour, ported to the 0.5.32 direct contiguous route (#3612),
keep an elapsed API-time gain on the complete public `decode_parallel` call against released v0.5.32,
without a Wikidata loss or a `text` loss outside the delegated envelope?

What is and is not known. Staged on the i9 (#3481, readback #3604), ten unrestricted threads,
Wikidata ×4: qbase 146.76 ms (5.715 GB/s) against the matched fused arm 160.49 ms (5.227 GB/s),
paired API ratio 0.9179 [0.9117, 0.9241], CPU 0.9278, process wall 0.9572, peak RSS 0.9962. The
fused comparator was staged on the 0.5.31 tree. Released 0.5.32 measured 160.6 ms (5.222 GB/s)
in the integrated build (#3586, #3608). The transfer to the integrated 0.5.32 tree is
**unproven**; `text` ×8 qbase/fused was 1.0277 [0.9969, 1.0595] and is the watched guard.

## Inputs (exact)

| role | pin |
|---|---|
| candidate | `CANDIDATE_PIN` (reviewed head of #3612; the squash is not measured) |
| baseline | v0.5.32 = `5d90372e61ac18445aeae3bed08ead16aebf898e` |
| recipe | `bench-release-decode-parallel-guards` (#3614), paired harness and guard grid, pinned inputs as above |
| harness | each side's own `ab` (`mibz2-whole`), built by the recipe from its exact commit |

Untimed correctness precedes timing: the 932-program diagnostic (`wikidata_x4_programs_accepted`,
932 accepted, 838,800,784 B, bytes equal the forced bypass) must be run and recorded on the exact
reviewed #3612 head; the count is a test input, never production policy.

**Pre-merge admission.** Do not queue the unmerged #3612 SHA as a raw release
argument. Both `bench/release_plan_validate.py:resolve` and
`bench/run_requests.py:check_release_refs` require such a SHA on master.
Use a reviewed pre-merge comparison with the exact candidate branch pinned,
the #3614 measurement plan and v0.5.32 pinned as above. Record its executable
recipe, exact runner pin, validated queue arguments and source identities
before freezing. Confirm full-history admission as well as shallow CI.
Do not merge production to satisfy the validator or bypass the ancestry gate.

## Design

Complete public `decode_parallel`, one newly allocated contiguous `Vec<u8>` returned and hashed
by the harness, unrestricted (`--unpinned`, every online CPU, nothing held), 12 paired rounds,
threads 10 and 20. Corpora: Wikidata ×4 (838,800,784 B, the primary cell), Wikidata ×1, `text-x8`,
`text`, `random` (all checked in or built from `bench-data`; their SHA-256 are the recipe's).
Charged to both sides: construction, validation, allocation, recovery, copying, final hash.
Expected duration 60–90 min; budget cap 90 min.

## Validity (all required, else the run is invalid, not a pass or a fail)

1. exit 0, every sample succeeded; bundle SHA-256 equals its sidecar and receipt.
2. every corpus's output hash is identical in both arms in every round.
3. `dispatch.txt` shows the direct contiguous route in every Wikidata cell on both sides. (The
   route for the guard corpora is recorded, not required.)
4. the console names the candidate and v0.5.32 by the exact commits above.
5. machine regime (governor, EPP, turbo, cpus allowed) equal between arms, as the recipe records.

## Decision for the registered screen

Pair by exact corpus, thread count and round before grouping. Require all 240
successful rows (five inputs × two thread counts × twelve rounds × two arms).
Missing, duplicated, unexpected or invalid observations invalidate the screen.
The two Wikidata sizes and the two text sizes each remain four distinct cells.
Map both sizes to their policy family only for the call to
`primary_tradeoff.assess`. Never pool sizes or average thread counts.

Use `api_s` for the elapsed public call. Separately evaluate process `wall`
under PERFORMANCE-POLICY §2 rule 2. Reading and final hashing are charged to
the process and excluded from the API timer. Report raw cell names, paired
geometric time ratios with 95% log-t intervals, absolute median times and
differences in ms, decimal output GB/s, CPU and RSS. Apply the shared rule
independently to each timing panel, never combining a gain on one clock
with a loss on another. Retain the policy's secondary, memory and safety checks.

1. Invalid evidence is INCONCLUSIVE. For valid evidence a confirmed Wikidata
   loss (lower bound above 1 in any cell on either clock) or a disallowed text
   loss is FAIL, even when the primary result is inconclusive.
2. A text interval crossing 1 does not establish a regression. For proven losses
   apply the shared envelope first. Report any accepted trade in full.
3. **Owner decision, 17 December 2026, Qbase only.** Louis accepts the discussed
   trade of about 8% less Wikidata ×4 call time for roughly 2.5% more on text ×8.
   For this screen only, if the ordinary API envelope falls short, accept that
   trade when the 10T ×4 API point is at most 0.92 with upper bound below 1,
   only text ×8 shows a confirmed API loss, and no text API point exceeds
   1.0277 (the discussed estimate). Record the unmodified policy result and
   the owner disposition separately. This does not waive a process-wall
   objection, a Wikidata loss, safety checks, review, or any later release gate.
4. Apply the secondary guard checks separately, reporting random losses and RSS
   ratios above 1.02 with their absolute costs. Then the 10T Wikidata ×4 API interval must be wholly below 1 for
   Transfer PASS. An interval touching or crossing 1 is INCONCLUSIVE.
   PASS requires the validity and policy checks above. Only PASS proceeds
   to merge, §5c and §3.5. No repeat to chase a pass.

### Reproduce the paired decision

After the archive, commits, roles, dispatch and machine checks above, run this
from the pinned registration checkout with the extracted runs.jsonl. The
candidate is the driving harness and the @build-v0.5.32 arm is the reference.
A different labelling scheme requires a reviewed mapping before measurement.
The printed cells retain the original names. CPU is in seconds and RSS in KiB.

```sh
PYTHONPATH=bench python3 - /path/to/runs.jsonl <<'PY'
import json
import math
import statistics
import sys
from itertools import product

import primary_tradeoff
import two_arm

families = {"wikidata": "wikidata", "wikidata-x4": "wikidata",
            "text": "text", "text-x8": "text", "random": "random"}
new, old = "mibz2-whole", "mibz2-whole@build-v0.5.32"
cells = list(product(families, (10, 20)))
rounds = range(12)
errors = []
rows = two_arm.load(sys.argv[1], set(product(families, (new, old), (10, 20), rounds)), errors)
if errors:
    raise SystemExit("INVALID: " + str(errors[:5]))
for (name, arm, threads, r), row in rows.items():
    v = row.get("api_s")
    if type(v) not in (int, float) or not math.isfinite(v) or v <= 0:
        raise SystemExit(f"INVALID api_s: {name} {threads} {arm} {r}")
    if name in ("wikidata", "wikidata-x4"):
        if row["out"] != (838800784 if name == "wikidata-x4" else 209700196):
            raise SystemExit("INVALID Wikidata length")

def panel(metric):
    result = []
    for name, threads in cells:
        def values(arm):
            return [rows[name, arm, threads, r][metric] for r in rounds]
        a, b = values(new), values(old)
        point, lo, hi, _ = two_arm.step([math.log(x / y) for x, y in zip(a, b)])
        result.append(dict(source=name, corpus=families[name], threads=threads,
                           point=point, lo=lo, hi=hi, metric=metric,
                           candidate=statistics.median(a), baseline=statistics.median(b)))
    print(json.dumps(result, allow_nan=False))
    return result

api, wall = panel("api_s"), panel("wall")
panel("cpu")
panel("rss_kb")
primary = next(c for c in api if c["source"] == "wikidata-x4" and c["threads"] == 10)
for group in (api, wall):
    status, _ = primary_tradeoff.assess(group)
    print(group[0]["metric"], "envelope", status)
    if any(c["corpus"] == "wikidata" and c["lo"] > 1 for c in group):
        raise SystemExit("FAIL: Wikidata regression")
    if status == "owner":
        losses = [c for c in group if c["corpus"] == "text" and c["lo"] > 1]
        if (group is api and primary["hi"] < 1 and primary["point"] <= 0.92
                and {c["source"] for c in losses} == {"text-x8"}
                and max(c["point"] for c in group if c["corpus"] == "text") <= 1.0277):
            print("Qbase only: owner-accepted API trade-off")
        else:
            raise SystemExit("FAIL: outside accepted envelope")
if primary["hi"] >= 1:
    raise SystemExit("INCONCLUSIVE: primary API gain unproven")
print("Primary screen clear, subject to validity and secondary checks")
PY
```

Reported alongside: the fraction of the staged gain transferred, `ln(candidate/base)` against
`ln(0.9179)`; the staged figure is a different baseline, so this is context, not a criterion.

## What this does not decide

§5c recalibration (the worker cost model has changed) and the §3.5 preflight follow on the merged
candidate and are separate frozen steps; a screen pass is not a release pass.
