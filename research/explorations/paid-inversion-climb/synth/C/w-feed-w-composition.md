# feed-w-composition: whole-call composition at ten workers (climb instance w)

Status: IN PROGRESS (skeleton). Inventor file for the principal feed item "Whole-call composition at ten
workers: is 10 GB/s reachable on the direct route, and what minimum set of new operations does it need?"
Root RawRuns -> Output (whole call). Pins: decoder 10ffe9de12b6, captures per ../../captures/MANIFEST.json.

## Questions

1. Which set of holes could reach the 135-161 ms x1 cut, with sub-additivity (alpha 0.164; the 0.5.35
   stack measured ~38%)?
2. Which stages are on the critical path at ten workers versus hidden behind memory?
3. Where do the 25-30 ms x1 of the 352.677 whole call that the corrected stage prices leave unattributed sit?
4. Is 10 GB/s reachable at all on this route, and what minimum set of new operations does it require?

## Sections (to fill)

- A. Corrected whole-call ledger (attributed vs unattributed)
- B. Critical path at ten workers
- C. Composition arithmetic: required cut, sub-additivity, the sub-bar stack
- D. Candidates
- E. Witness and next action
