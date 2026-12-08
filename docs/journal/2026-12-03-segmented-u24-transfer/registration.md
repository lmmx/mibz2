# Colocated u24: physical i9 wall-time transfer screen

Frozen before physical data. Claim: `segmented-u24-i9-transfer`.
Diagnostic architecture screen under PERFORMANCE-POLICY §2c, using existing C5 submission
and independent C6 review. This is not production acceptance and changes no decoder.

## Question and exact inputs

Does #2378's colocated u24 representation transfer to physical many-worker elapsed time,
compared with its matched u32 representation? The source pin for **both** arms is
`c3e4b65ed1cccba3ecba34ef5eb9b8479f2582fd` (post-#2404 dependency repair).
The recipe refuses differences in `src/`, root Cargo files, the compiler configuration,
`research/fused-scan-mtf/`, or `research/composition-probes/maxruns-fused-segmented/`.
The ready tag identifies the exact driver, registration, dependency and analysis inputs;
`meta.json` additionally records HEAD, driver SHA-256 and registration SHA-256.

- Candidate `u24`: `pipeline::decode_parallel_magic(data, t, Backend::L2U24, false)`.
  The branchless `V2a` builder (`hybrid=false`) and colocated flat walk run unchanged.
- Matched base `u32`: the same API with `Backend::L2U32`. Scanner, MTF, block discovery,
  scheduling, output assembly, CRC and allocation lifetime are matched.
- `u32-aa`: the identical u32 call in a separate process, to detect order/drift problems.
- `ship`: current `mibz2::decode_parallel(data, t)`, for production context only.

This is a **scoped component-transfer comparison**. The research pipelines always use
Segmented; the shipped decoder can use Open on Wikidata. Their scanner and scheduling also
differ. A shipped comparison is not causal attribution to u24. Report it in full; a matched
win cannot authorise replacing the full production pipeline. It may justify a narrow u24
Segmented port with normal routing, safety and production validation still required.

The earlier frozen Rule 2 obstruction stands. In particular, the VM `runs`/`onebyte` costs
(+0.25–0.70 ms, approximately 6–12%) and `docs_md` cost remain historical findings. This
screen cannot waive a guard. It does not duplicate #2408, which measures Open compositions.

## Machine, build and inputs

Physical i9-10900K, ten cores and twenty online/available hardware threads, no hypervisor
or finite CPU quota, no affinity restriction. Default x86-64 codegen; reject external
RUSTFLAGS overrides. Compiler **1.99.1**; release `opt-level=3`, locked dependencies,
no JCC alignment override. Actual topology, compiler and code hashes are archived.
All arms share one binary. Threads are the API's requested count; research uses up to `t`
block workers and serial discovery/assembly, while shipped planning is its existing API.

- Primary `wikidata`: canonical `bench/wikidata.json` sample concatenated four times,
  compressed SHA-256 `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`.
- Primary `text` and guards `records`, `random`, `pattern`, `onebyte`, `runs`: unchanged
  `ab gen DIR 4`; reject fallback text instead of the pinned source tree.
- Primary threads: **1, 4, 8, 10, 12** (including the physical scaling knee).
- Guard threads: **1, 8**. This is a shallow screen; omitted counts remain unknown.
- Record compressed and libbzip2-decoded SHA-256 and decoded length for every corpus.

## Paired measurements and validity

Twenty corpus/thread cells in deterministic shuffled order (seed 2378), twelve paired
rounds per cell. Each cell starts with one unmeasured complete warmup round. Four arms rotate
positions each round; twelve rounds balance all four positions. A 250 ms gap follows each
complete round. No selective trimming, retries, added rounds or changed gates after data.

Each arm is a fresh process: read compressed bytes before `Instant`, then time the full
requested decode through completed output, including scanning, allocation, construction,
walk, CRC and output assembly. File I/O, SHA-256 and process startup are outside that timer.
Outputs are newly owned vectors for every arm; no prebuilt LF table or unpaid output copy.
A streaming `sha256sum` checks **every** full output against Python libbzip2 outside timing.
Record wall nanoseconds, peak RSS before digesting, arm, position and round to `raw.jsonl`.
RSS includes compressed bytes and full output; it is diagnostic, not a memory-adoption gate.

Missing/duplicate/nonpositive/nonfinite measurements, crashes, parity failure, wrong
machine/compiler/source/corpus, dirty ready checkout, or absent RSS make the run **VOID**.
At each cell, the u32-aa/u32 paired geometric mean must lie in [0.95, 1.05]; otherwise VOID.
All raw observations stay archived, including warmups and any partial failed attempt.

Use the existing `bench/mtf_fold.py::paired_ratio_ci`: paired geometric mean and two-sided
95% t-interval on log ratios. Report absolute base/candidate milliseconds and every interval,
plus diagnostic RSS. No new statistical test or minimum effect target is introduced.

## Decision, scope and budget

For **u24/u32 primary** cells, interval low > 1 is REGRESSES; interval high < 1 is GAINS;
otherwise UNCERTAIN. Any REGRESSES cell gives **REGRESSES**: defer a port and retain exact
source/evidence. With no primary regression and at least one primary GAINS cell, record
**PROMISING-TRANSFER**: the component earns ordinary narrow production-port consideration.
This is risk reduction, not a proof of no loss at uncertain cells or an adoption PASS.
If neither condition holds, **INCONCLUSIVE**: defer; permit only a specifically justified
small follow-up through ordinary review, never an unchanged rerun to chase a pass.

Read every shipped, guard and RSS result before deciding the next action. Any credible
primary wall loss against shipped blocks wholesale pipeline adoption regardless of CPU/RSS.
Known secondary costs still require §2 disposition in an actual production proposal.
No all-cell win, fixed percentage gain or CPU proxy can replace standing §1–2 acceptance.

Expected 10–15 minutes including preparation; **25-minute hard attempt cap**. One attempt,
no automatic repeat. The shell timeout and per-process deadlines bound spending. A timeout
is incomplete/VOID, never PASS. Existing static evidence and VM results cannot determine
physical shared-cache transfer. This is below §4a's 30-minute threshold.

The recipe bundles one new timestamped directory using existing `bench/bundle.sh`; existing
`just submit`/workstation queue publishes it. Queue registration and exact ready signaling
follow green exact-head checks and independent review, respecting the separate queue hold.
The owner of this claim checks the returned archive digest, exact ready pin and completeness,
records wall-time readback and disposition, then retires only the evidenced/read pin.
`--smoke` runs the same executable/output plumbing on a tiny local mixed multistream fixture
with three rounds at 1/4 threads, without applying the physical A/A validity gate. Its timing and any available local compiler are **not evidence**.
