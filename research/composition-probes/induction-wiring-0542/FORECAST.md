# Induction and wiring on the published 0.5.42 decoder

Frozen before writing any candidate. Investigation decoder-composition--induction-wiring-0542.
Start 10:47 UTC, January 1. Reprice any remaining opportunity at 11:47 if still running.
Hard stop 12:17 UTC. No workstation request or production change. No spelling, chase,
streaming algorithm, dispatch, or unsafe addition.

## Baseline and attribution

Both release tags peel to 139e39d32f452fc86df4fcc0b93f2b9b2301da32. The published
crate SHA256 cd9467045cb160509d0adcab2953367715be9bd65d70047c9ddf107520d053fc
has that VCS pin and identical src/. The i9 data are the existing
research/cost-map/calibrations/v0.5.42/{calibration,ledger}.json at
f08bbb9ce5a356815563b69ca782af39efb44417. For whole x4 (103.973 ms,
1002.01 CPU ms) they give

|stage|CPU ms|cycles M|instructions M|branch misses M|miss %|bad spec %|backend %|
|---|---:|---:|---:|---:|---:|---:|---:|
|induction|118.67|615.84|1236.88|8.57|4.64|30.11|18.96|
|wiring|97.33|506.10|757.03|6.54|6.99|23.11|37.58|

The release's stages.py charges project_gaps to wiring. Changing just the vector
writer cannot claim that whole stage. Treating all bad-spec slots as recoverable
cycles would give only 5.81 wall points at constant concurrency. This is a scale
check, not an attainable speedup or a bound on other savings. Five points needs
23.2% off both stages in aggregate. Ten needs 46.4%.

Local Xeon Platinum 8573C KVM, 4 CPU quota, no CPU PMU. Files base-{D,J}-{wiki,h06}.tsv
give Callgrind 3.24.0 self counts (Ir, conditional branches Bc and simulated misses
Bcm, indirect branches Bi and Bim), plus objdump sites executing >=10k times.
Branch simulation is a control-flow diagnostic. It is not the Intel predictor.
The full default-feature driver uses the release ledger's machine hook at four
workers to expose the whole-output path. Counts are x1. Actual 10T wall will not be
inferred from local time. The two census files are untimed, separate instrumented
executions. Hashes 7c8f9ec6cf35f47a and 27d8fdfe8a3cb025 respectively.

|Input, D|steps|strict less / equal / greater|one or both words empty|adjacent|bands|retained rows|
|---|---:|---|---:|---:|---:|---:|
|wiki, 233 BM8 blocks|2286440|509205 / 779317 / 997918|638694|1879|613942|26567581|
|h06, 136 BM8 blocks|1773737|509843 / 371437 / 892457|679730|666|622241|27896313|

## Prices and choice

Use a transparent cycle price per ordinary x1 of 1/4 per simple instruction
removed plus 14 per miss avoided, converted to percent at 5.05 GHz, four copies
and 1002 CPU ms. One million priced cycles buys 0.079 points with proportional
transfer. Discount point estimates by 20% for overlap and imperfect transfer.
This rough screening model ignores changes in memory stalls. Its input counts,
assumptions and predictions are separate.

* **I, implicit tails and word tests.** In D the elimination's width-site misses
  are 390k and 538k. Selecting a side before loading the predecessor serializes
  compare, select, link load and next width load. BM1–6 already lost there
  (docs/journal/2026-12-19-branch-misprediction.md). Preserve speculation on
  that chain. The head instead tests two stack-carried words for zero (295k
  and 319k Bcm, 4.228M tests), then two length bounds and the tape bound.
  The BM8 function has 28.45M dynamic rsp operands in each layout. A word
  is current in the arena even on a repeated winner. Shorten live ranges
  by sourcing it there, combine zero into one test with OR as identity and
  fuse the size predicates. Keep both copies and all overflow checks. Unlike
  BM9 this does no speculative stores on empty joins. BM12 alone was layout
  sensitive. Pair this with deleting the writes that zero the new tails'
  successors on every pop. Only non-tail successors are queried. Detect an
  adjacent move by the old successor equalling the popped label. Restore both
  tails once on exit. Removes 3.066M link clears (2.145M on h06), breaks the
  pop-store to successor-reload dependency, preserves the join and both orderings.
  Model 13M net instructions (3M clears, 4M predicate and loop work, 7.5M
  avoided spill operations less 1.5M extra word reads), 0.12M fewer simulated
  misses, **0.31%** wall. Wrong if reloading the winner hurts or LLVM spills
  elsewhere. Ideal deletion of all 614k empty misses and 28M stack operations
  would still price at only 1.24 points.
* **W, one vector loop for complete and split bands.** Of 612870 main vector
  bands, 35239 cross chunks/epochs. The 8-row slow filler takes 1.172M
  backedge tests, and its helpers plus slow body cost 18.4M instructions.
  Let the existing checked reader deliver fragments to the existing AVX2
  callback with their own epoch and remaining slice. A single saturating final
  offset can replace the long loop's parity and cleanup tiers (D sites 62729,
  6278a, 62790 together 287k Bcm). Preserve masks and exact overlaps. Estimate
  7M net instructions and 0.13M misses off after refill and loop costs,
  **0.23%**. Risk from extra bounds, reduced unrolling and a serial index.
* **G, materialize and merge two gap streams.** project_gaps costs 121.7M Ir
  and 892k Bcm in D. x < rank, r < d and d < r account for 543k. The existing
  b2v9 experiment (research/composition-probes/strip-constructor-lb64-i9) paid
  13.7M extra instructions to remove 458k misses, a gross price here of
  **0.19%** after discount before extra cache traffic. Reject a repeat.
  Even free removal of the three branches' misses prices at 0.60 points.
  Likewise open-strip-chain-precollapse M1's standalone discovery cost exceeded
  downstream savings. No extra strip discovery pass.

Implement I and W together as IW in an isolated patch against the tag. Predictions
are a joint paid **0.55% whole wall reduction** (about 0.57 ms on the i9 x4 scale,
D and J, plausible range 1% slower to 2% faster), **0.6%** on h06 (more empty
operands and slow rows per instruction), **0 to 0.5%** on default one, memory and
stream. Zero new heap storage. Even the point forecast is small. H06 here is the
distinct difficult window used by the strip-constructor study. Neither profile
input is a blind holdout. Other files are breadth checks.

## Decision and budget

One paired ordinary and difficult screen. Build base and IW in D and J (Rust
1.99.1 release defaults and the repo's jcc32 flags). Verify hashes, byte and
error parity before using time. Require lower combined instruction or conditional
branch counts in both layouts on both inputs, meaningful attribution at the
changed sites, and >=5% paired median elapsed reduction on exposed wiki whole
in both layouts, with no >2% h06 or other full-API median loss on wiki and no
new allocation or >5% median RSS growth there, for a candidate handoff. No
layout selection. Otherwise STOP for that arm. Report wide intervals honestly.
Use >=12 balanced alternating pairs per layout on exposed wiki and h06 whole,
>=6 on wiki one, native whole, stream and memory and >=4 on breadth whole.
Sample one x4 whole cell in both layouts with >=6 pairs. RSS from child high
water. Full API calls include construction, fallback, CRC and ownership. Use
one warmup per process, no concurrent build or profiling during timing.
No trimming. At most one separately priced rescue after reviewing the
structural profile, frozen before coding with its own rule. Keep every result.
