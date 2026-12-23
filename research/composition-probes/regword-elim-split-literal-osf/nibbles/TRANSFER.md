# Address-plane control and target discrimination

## Decision at this pin

**Keep the executable controls. Do not dispatch this build.** Both x4
API point estimates are adverse. Even with almost a gigabyte fewer
requested spelling bytes, there is no measured x4 wall gain to confirm.
The experiments neither establish an i9 loss nor qualify nib for a port.
The original ×1 composition and the combined B3/direct result in #3567
do not establish a benefit here. Repeating any of those comparisons
unchanged is outside this proposal.

A useful future question would be whether a materially different
implementation can use the sparse controls without serial digit
extraction or speculative empty-run stores, while preserving the page
size and dead-link relocation. It needs its own investigation, a paid
constructor and a frozen screen. Preserve nib as the representation
control. Only consider the target comparison below after that screen
meets its predeclared threshold, or under a separate authorized request
to discriminate the observed physical effect on the i9.

## Reviewable ingredients

* Use the 0.5.31 base, benchmark pins and release builds in
  [RUN.md](RUN.md). Pin the integrated research source and SHA-256
  of every control, candidate, driver and input before execution.
  The candidate must run the public API with stock hardware admission.
  A forced branch would answer a different question.
* [stage.py](stage.py) produces stock, B3, PackedQuantumV4 and nib on
  that identical tree. B3 retains the original page representation,
  PackedQuantumV4 introduces mask compaction and run spelling, and nib
  instead uses each address digit as its own run delimiter. Each keeps
  actual acquisition and output. Do not add a supplied tape, cross-copy
  memoization or an oracle to a measured arm.
* [validate.py](validate.py) checks the direct/API source difference and
  links the ordinary release decoder rlibs into the source pin's
  `examples/ab.rs`. Each compiled example must accept
  `validate --arms mibz2-whole` with `ab validate/1 parallel`.
  These local check drivers use unoptimized glue for a quick interface
  test. They must never time a run. The archived timed builds use the
  optimized driver [decode.rs](decode.rs) and fat LTO. A future queue
  adapter must itself compile and validate the exact release children.
* Preserve paired process rows in [screen.py](screen.py) format with
  the separate `api`, `consumed`, `wall`, `cpu`, `rss`, `cap` and
  fault columns. The integration driver should reuse the established
  compiled A/B validation and cooperative controls. Ensure the
  whole-output clock still ends at the returned contiguous vector.
  The child wall clock cannot substitute for this field.
* [AUDIT.md](AUDIT.md) bounds the inherited AVX2 control. The default
  implementation of nib requires no unsafe code or target feature.
  A production overlay requires fresh review of the actual caller,
  bounds, refusal, short-cycle and fallback semantics.

## Prospective discrimination protocol

This is a review plan for the archived four arms, with no queue entry
or ready pin. A changed candidate, protocol or machine needs independent
registration **before** collecting its data. The existing VM score
and its failed gate stay frozen.

* Linux i9-10900K on AC, normal unpinned scheduling, unrestricted CPU
  set, stable governor, EPP, turbo, SMT and thermal conditions. Record
  these for each batch. No background benchmark, forced placement or
  target-specific compilation. Use matched 1.99.1 release builds and
  one exact build pin. Abort on a changed pin or unsupported CPU.
* Start with a fresh, unscored all-byte check against libbzip2 on each
  input, then use fresh processes, a resident compressed buffer and
  lossless consumption of every result. Recheck all 26 guard cases per
  arm and witness the x4 route separately. Require the production
  direct planner to succeed on the ten-thread primary. Track actual
  worker count, tour counts and fallbacks for every arm. A changed
  route invalidates attribution. CRC, errors, output limits, memory
  safety or byte discrepancies veto a result.
* Primary cell first, x4 at 10 threads, ordered input list stock,
  nib, pq, b3. Eight rounds in shuffled/reversed pairs, seed 348200.
  Eight paired stock/nib guard cells follow. Use the disjoint windows
  at 10, then x4 at 4, 8 and 12, then text at 4, 8, 10 and 12, seeds
  348201 to 348208 respectively. Text is the pinned scale-16 set
  from `ab gen` (55,563,809 raw bytes). Record its digests and verify
  full bytes independently. Include an ordinary small-data and random
  input check in the correctness guards. No case or round trimming.
* Nine complete cells, 160 timed children and 40 full exact warmups,
  plus 104 guard calls and four route witnesses. Two independently
  balanced four-round batches. A budget of 900 elapsed seconds covers
  360 seconds for four cached release builds and their validation,
  60 seconds for settling, 308 children at an average allowance of
  1.15 seconds each and 120 seconds for verification and packaging.
  Four rounds per batch, a complete batch before yielding. A cold
  build overrun, missing row or budget exhaustion yields incomplete
  evidence. Never infer a score from a truncated batch.
* Use [score.py](score.py) for paired geometric mean ratios and
  two-sided descriptive 95% Student intervals on all eight log pairs.
  For an archival hardware discriminator require nib/stock at most
  0.95 and upper endpoint below 1 on the primary API, a lower point
  ratio than both B3 and pq, geometric mean peak RSS at most 1.03 of
  stock and no guard API ratio over 1.03 with lower endpoint above 1.
  Report all elapsed, CPU, memory, capacity, and fault results. Apply
  `bench/primary_tradeoff.py` to all Wikidata and text API cells under
  the current policy. An unresolved or adverse judgment grants no port.
  A pass earns only a distinct production transfer review.

## Route to a future transfer

An eligible holder would first check pending qualifications and the
existing evidence for duplication. Use a separate claim for the
compiled cooperative recipe, validation, harness and scoring review.
A qualified, green recipe is still subject to C5/C6, the workstation
budget and ordinary queue ownership. Under #3555 the exact signal
commit must include **all** queue rows and arguments the current runner
would consume. Check the integrated queue commit, the candidate and
baseline refs, `bench/ab_recipe_ci.py signal` and
`bench/run_requests.py check-refs` at that pin before a ready signal.
A version tag predating the rows is insufficient. No signal here.

Read back the exact start, end and evidence receipts, verify the
archived bundle SHA-256, source and executable pins, resource records,
complete pair set, route and all parity checks. A missing publication
requires recovery. Do not rerun an unchanged experiment to seek a pass.
Only after a qualifying physical result should a separate change port
the checked constructor and writer into `src/open/out_tail_tour.rs`,
preserving the ordinary planner, independent guards and exact rejection
semantics. Review allocation bounds and production safety again. The
normal paired CI, transfer and release gates still apply.
