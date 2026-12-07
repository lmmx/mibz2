# Dense-anchor architecture in the existing crossover

Status: prospective diagnostic; no physical results, production activation or adoption verdict.
Claim: `dense-anchor-crossover`. Motivation: #2391 / #2422; early validation under §2c/#2397.

## Decision and exact inputs

The existing `bench-crossover` gains an architecture panel using the existing
composition-transfer driver and paired bootstrap estimator. Its normal invocation
revisits this panel automatically; `just bench-dense-anchor-crossover` (equivalently `just bench-crossover 10 4,5,6,7,8,9,10,12,16,20 only-dense-anchor`)
runs just the bounded architecture panel. `off` retains the historical plan panel.
The architecture panel's counts and rounds are frozen here, independent of the two
historical recipe arguments. Do not confuse those arguments with its actual grid.

Both arms link the same root decoder and toolchain at the ready commit. Record the
full commit, Rust version, clean checkout, corpus digests and topology in `meta.json`.
The candidate is the preserved `V2_a32_k12_dual2inl`: sequential at 1T, overlapping
pool above 1T; the reference is shipped BzReader, sequential at 1T and automatic
parallel dispatch otherwise. No performance inputs from #2422 are silently reused:
the shared research MTF reserve safety fix landed since that run.
Freeze the reviewed PR's full SHA with the normal ready tag before collecting data.
No default decoder change is part of this diagnostic.

## Grid, placement and semantics

- Primary Wikidata x4 (existing pinned digest) and pinned text scale 4: requested
  1/2/3/4/5/6/7/8/10/12 threads, 10/16 paired rounds respectively.
- Existing records/random/runs/pattern/onebyte guards, scale 4: every count 1–8,
  eight paired rounds. Keep all guard results, including noisy onebyte cells.
- Unpinned uses all 20 logical CPUs; pinned uses one logical CPU per physical core,
  exactly the requested count, through 10T. 12T is unpinned SMT reporting only.
- The existing machine validator requires the physical i9-10900K, ten cores with
  both siblings available. Default release codegen and Rust 1.99.1; no new compiler
  or alignment setting. JCC-aligned VM results are not substituted for this contract.
- `requested_threads` is an API argument, not a promise about OS thread count.
  Each untimed parity decode records the actual shipped `observe_builds` result,
  effective independent block workers (team count for teams), decoder threads and
  window. Sequential means one caller performing decoding, no spawned worker.
  The research overlap pool uses T workers, an additional scanner and the caller
  committing output, with max(8,4T) slots. Production also has pipeline support
  threads; the recorded decoder-thread count excludes these. Do not fit a policy
  against nominal T alone or equate team threads with independent workers.

Full output is delivered into a reused Vec and verified against libbzip2's SHA-256
before timing, with construction and ordered output charged in each decode.
The experiment is a whole-input architecture comparison; it does **not** establish
streaming latency, bounded-input memory, malformed-input equivalence or per-arm RSS.
The two arms share a process, so its peak RSS cannot qualify an adoption memory gate.

## Frozen interpretation and budget

Use the existing paired median-ratio bootstrap (10,000 resamples), rotated arm
order and shuffled cell order; settle one second between cells. Require every
registered paired round exactly once, successful exit, positive durations and
both arm IQR/median values <= 0.10. Missing, duplicate or noisy data is INVALID,
never intersected away. Report every credible loss (95% interval wholly above 1),
not only losses above the old diagnostic's 2% threshold. Preserve the original
composition-transfer registration and scorer unchanged.

Report the full per-corpus/per-placement curve; no monotonic crossing is assumed.
A count is only a prospective dispatch candidate when Wikidata is faster beyond
noise, text has no credible loss, and all guards are valid and within §2's applicable
trade-offs. UNRESOLVED is not a faster result. Record holes and reversals rather
than filling them with a hardcoded <=4T rule. Do not infer new results at 2/3/5/6/7T
from #2422's 1T and 4T wins. A primary loss excludes that cell; a noisy guard blocks
its qualification, not unrelated engineering. No unchanged rerun to chase a pass.

Expected architecture-panel runtime: approximately 15–25 minutes including build;
this is an estimate, not a measured duration. Only two arms are needed to decide
whether a minimal guarded port is justified, rather than repeating #2422's many
research-control contrasts. The full legacy-plus-architecture run can exceed 30
minutes: it settles two independent dispatch choices. Keep the existing plan panel
because architecture speed does not establish workers-versus-teams performance;
use the architecture-only mode for this initial screen. No additional workstation
infrastructure, spending authority or benchmark reweighting is introduced.

## Minimal production successor and continuing calibration

A useful valid low-count envelope earns a minimal feature-guarded port, not an
unconditional second decoder. Preserve the production high-concurrency path and
streaming/error/memory contracts. Whole-input buffering to call the research pool
from BzReader is not an acceptable port. Start with the dense-anchor kernel and
compatible handover inside the production pipeline; measure that exact port rather
than attaching the research percentages to it. Keep refusal/fallback based on
runtime-observed block structure; never dispatch on corpus names.

Architecture selection belongs beside the existing Plan/trim/kernel decision,
after resolving machine/affinity and effective worker counts. A future calibrated
cell must specify architecture as well as worker count/window/kernel, with shipped
fallback for unknown topology, quota, placement, unsupported block properties or
unmeasured cells. Do not introduce a separate numeric low-thread threshold or a
second cache of calibration state. The research-only arm remains a forced contrast;
the production port becomes another forced arm of this same crossover machinery.

Before default activation: C6 independent review of exact port/base and proposed
cells, correctness/error and memory qualification, held-out validation of any fitted
block guard, and the port's own §2c screen (including unchanged 8/10/12T paths).
Before release: §5c jointly sweeps architecture and neighbouring effective worker
counts in both placements, then §3.5 validates the final combined candidate.
After release: §5a's automatic architecture panel can narrow, remove or expand the
eligible cells as shipped decoding evolves. A newly faster research arm requires
fresh production evidence; a lost advantage triggers ordinary recalibration, never
a silent runtime policy rewrite. Existing claim/queue/readback/release authority
covers these steps without routine owner involvement.

## Independent review corrections (6 December 2026, before any data)

The independent integration review of #2428 found two mechanical defects and corrected them
without changing the grid, arms, estimator or interpretation above:

- The workstation queue's `args=` column splits on commas, so it cannot pass
  `bench-crossover`'s THREADS list (and the architecture-only mode ignores it anyway). The
  physical screen runs as the argument-free recipe `just bench-dense-anchor-crossover`,
  queued under `ready/bench-dense-anchor-crossover`; `ready/bench-crossover` stays the release
  recalibration's own tag. Its bundle is `target/dense-anchor-crossover/run-*.tar.gz`, with the
  panel under `architecture/` and its outcome line copied to the bundle root for the receipt.
- In `bench-crossover`'s default mode the architecture panel is reported beside the plan panel
  but no longer sets the recipe's exit status: a noisy research guard cell must not fail §5a's
  release recalibration. The panel's own `outcome.txt` still records INCOMPLETE.

Measured guide for the queue estimate: #2422's larger arm set on the same driver ran in about
ten minutes on the i9 (receipt `bench-composition-transfer/20261203T010738Z-e62385d9fad3`);
this panel has two arms over 118 cells, so the entry declares `expect=20m`.
