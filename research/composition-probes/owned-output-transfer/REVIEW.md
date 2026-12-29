# Review of the frozen candidates

**Disposition** — R, G and the actual joint build qualify for the
proposed diagnostic screen. None has established an improvement on
the i9. The method and runner used for local rehearsal are pinned at
286bccb0cac00885364116ba5eacf096dee65d7b. The candidate overlays are
unchanged from the freeze at eca175eb9.

This is a source review with independently implemented executable
checks. There is no second-person or independent-agent sign-off.
This proposal supplies neither a C6 adoption review nor a reason to
bypass one. No physical run, registration, queue change, merge or
release is part of it.

## Scope and identity

[review.py](review.py) independently reconstructs a Git archive at
cb1d3f1be and applies the patches using git apply. Staging uses a different
patch tool. The checker compares the complete decoder source tree, not
just the edited files. [sources.json](sources.json) also fixes the staged
manifest, dependency lock, examples and tests. Checked against the four
release source copies. The only shared library addition in these copies
is a bridge to invoke the actual admission or forced path for diagnostics.
The production caller, public signature, fallback, scanner, inverse,
program format, CRC kernels, allocator, frame policy and validation walk
are untouched. The extra counters in stage.py apply only to the separate
development builds. There is no unsafe addition, including in the tests.

The source's existing `demand_zero::try_zeroed` encapsulates an unsafe
allocation internally. It was left byte-identical. Each success yields
a fully initialized, ordinarily owned Vec. The experiments use no
uninitialized output, transmutation, spare-capacity promise, hidden
thread-local result cache or caller-provided storage.

## R • ownership and the 40-slot queue

1. All entry points clamp to 1–10 workers. The original window is
   four per worker. Planning increments next only if next − front is
   below the window. While any plan can still publish, its ticket is
   in [front, next). A span of at most 40 consecutive tickets has
   distinct residues modulo 40. With fewer candidates the actual
   array is shorter, but no ticket reaches 40. The empty case exits
   before indexing. Freeing a queue slot transfers the packet by value
   under the same mutex and checks its ticket before advancing front.
   A finishing thread can still be using those bytes when the slot
   wraps. It already owns them.
2. Planner scratch can be exchanged only when the previous job's
   storage is dead. In particular an active program, a nonempty run
   list, a length mismatch, or a result above 192 bytes forces the
   original full buffer path. A small pre-RLE count alone cannot
   release an expanded job. A ready packet copies exactly the whole
   valid prefix into an initialized array. Its rest is ignored.
   Returning the original buffer to the free list cannot alias that
   array. The finish checks CRC over precisely the output length
   and copies that slice. Settled short jobs can pay a second
   CRC. The packet deliberately forgoes that micro-optimization.
3. Only an exact plan can acquire a destination via split_at_mut.
   Insufficient tail leaves the packet pending at its original ticket.
   Growth only happens after join, and rebind preserves plans, front,
   next and the pending array. No outstanding slice can survive the
   capacity change. A parse, finish or chain failure still cancels or
   discards the entire attempt. The public path retains exact recovery.
4. The ring is bounded to 8,320 B here. The retained idle Vec is
   **per worker**, with possible additional high-water cost. The
   array initialization and two full queue-entry movements per ticket
   are accounting allowances. Actual generated moves and cache traffic
   remain unknown. On the 102,500 B burst the allowance and extra copies
   together cost 333,000 B. This is a real reason to keep tiny guards.

[ownership.py](ownership.py) explored 418,446 reachable states across
miniature geometries with out-of-order completion and epoch growth. A
deliberately undersized queue collided. It also checked 400 origins and
window sizes at the actual modulus. This checks indexing and ordered
assignment, not Rust's scheduler, fairness or memory model.

## G • capacity is never output authority

Each level is validated before use. Classifications reuse offsets and
levels already obtained by the scanner. Nominal and compact totals
saturate. Each subtraction of capacity is guarded by a strictly larger
total. The mixed branch bounds the increase by the lesser of four times
the original capacity and 256 MiB. The near branch bounds it by the
lesser of one quarter and 64 MiB. Both require a strictly larger guess
within the original reservation ceiling. The existing ability to try
an ordinary estimate above 1 GiB is unchanged.

The original capacity, worker count, projection rule and exact growth
limits remain separate. A larger successful request can change where
the pool joins, which plans it sees there and hence subsequent growth.
The first failed request retries the original path. The checked plan
length and final chain still decide what is returned. Shrink and caller
ownership are unchanged. See [refusal evidence](RESIDENCY.md) for both
allocation failures and malformed data while the hint is active.

The largest risk is an accepted but wasteful first allocation. A custom
allocator may eagerly zero it. A later operation can exhaust address
space even if the lazy allocation succeeded. On decoy the first request
rose by 223,102,876 B. On alerts, the eager tail disappeared but median
CPU rose from 18 to 23 ticks. Mixed can pay for another prefix copy
even when the initial hint does not fire. G has no x4 growth opportunity
on the measured input. A useful result on trail applies to that shape.

## Independent quantitative checks

[ledger_check.py](ledger_check.py) does not import the acquisition or
scoring modules. It reconstructs rotations, identities, lengths, charges
and screen decisions with integer comparisons. All 355 training and 288
held-out receipts passed. The 11 earlier oracle and setup calls are
excluded. In particular, hint and inline64 fail CPU, exchange loses
to park. The inline192 predecessor only narrowly clears 90/82 ticks.
The fault difference that selected prefix over park was just 14. Neither
is an independently resolved speed result.

The decision used differences of medians. As a sensitivity check,
[paired.txt](results/paired.txt) subtracts each candidate **within**
its round, then reports min/median/max and the number of strictly
positive savings. The two summaries need not coincide.

|comparison|paired median charged bytes saved|paired median minor faults saved|rounds with fewer faults|rounds with less CPU|
|---|---:|---:|---:|---:|
|x4 R|135,477,240|986|9/9|5/9|
|x4 joint|134,715,777|918|9/9|5/9|
|d1200 R|83,997,707|852|9/9|5/9|
|trail G|148,648,000|19,529|9/9|9/9|
|alerts G|8,732,119|248|6/9|3/9|

For R the charged column covers handoff. For G it covers explicit
growth. None of these columns measures DRAM directly. Physical eligibility
depends on the archived controller counts and paid public timing in
[QUALIFICATION.md](QUALIFICATION.md). Do not add percentage gains or price
one removed logical byte as a saved memory-controller byte.

## Executed review

* [Build identity](BUILD-CHECK.md) caught a shared Cargo target before
  evidence collection. In the clean build, four arms × two layouts ×
  two programs yielded 16 different executables. Comparing the 12
  archived tracing trees to fresh staging matched their decoder, probe
  and Cargo inputs exactly, including rejected variants. The original
  binaries separately matched their recorded SHA-256. No claim of
  path-independent binary reproducibility.
* [Library](results/library.txt) on the combined staged sources. The
  full-affinity VM run failed the unchanged topology assertion (5 cores
  seen under a 4-CPU quota). Restricting affinity to CPUs 0–3 produced
  354 passes, 7 ignored. The separately requested ignored x4 witness
  passed with 932 accepted programs. It uses a simulated topology.
  Clippy on the default library was clean. No-default and the older
  out-scratch-flat + par-fused library builds checked. The latter has
  one existing unused-mut warning in untouched endpoint code.
* [Differential stress](results/stress.txt) against the four optimized
  default libraries. For each arm, 18 pairs of live mutable outputs
  plus 442 stream checks at packet boundaries, varied levels, multiple
  wraps, CRC and header damage, truncations and spliced false markers.
  400 exact error records, with identical ordered transcripts in the
  four builds. The error oracle is the one-worker public fallback.
  [Refusal tests](RESIDENCY.md) also cover large active hints.
* [Rehearsal](results/rehearsal) ran from a clean tree at the pin
  above. In each build, 233 differential cases including 220 errors,
  plus two live results mutated separately at four worker counts.
  All 144 forced calls matched the libbzip2 references byte-for-byte
  including EOF, matched worker shapes and exact capacities, and had
  zero major faults. Both input digests and decoded digests matched
  on a fresh reconstruction of all 18 fixtures. Rehearsal rows are
  preserved for verification only. The bundled physical scorer rejected
  these rows on the host check. The supplementary paired arithmetic
  and offline verifier were added after this run. Its own method
  inventory resolves against its exact commit.
* [Control protocol](results/gates.txt) used local FIFO peers with
  the real eight binaries. Both routes proceeded on correct acknowledgments,
  and both bad acknowledgments, a short file, an altered byte and a long
  file failed as required. Seven scorer test groups cover all possible
  gate subsets, full synthetic archive replay, corrupted evidence, raised
  reads, layout reversal, peak breach and a timing gain that never appears.
  Actual perf privileges, counter formats, idle machine conditions and
  ten-worker public admission remain unverified on hardware.

No twelfth variant was selected from the held-out results. The remaining
question on x4 is the physical cost of the missing fills. Another
threshold or layout selected from these same guards would need new,
independent confirmation. [The proposed test](QUALIFICATION.md) can
stop each arm at its own counter gate.
