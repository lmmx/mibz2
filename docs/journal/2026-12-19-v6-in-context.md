# V6 in context: where a 28% loop cut went

*19 December 2026. Claim `v6-in-context` (owner direction). Readback of
`bench-elimination-chain-i9` run-20261219T144021Z, Cachegrind and Callgrind of the whole decoder,
and stage-counter brackets of the Narrow elimination and its arena's construction. The VM
measurements are indicative only: a 4-vCPU Xeon @ 2.30 GHz, `rustc 1.99.1`, release profile,
`corpora/wikidata.bz2`, 1 thread. The i9 measurement is the recipe `bench-v6-in-context-i9`.
Its rule was frozen in `research/explorations/v6-in-context/README.md` before any data. Scripts
and raw data are in that directory.*

V6 (#3724) ports the elimination-chain kernel (`docs/journal/2026-12-19-elimination-chain.md`)
into `FlatSliceElim::<Narrow>`. On the i9 kernel bench (#3733) it cut the loop 27-29% and was
exact in both builds. In the full decoder it moved 1T Wikidata decode 0.7% (default) and 0.4%
(jcc32) against a 2% bar, so `bench-elimination-chain-i9` stopped it. That verdict is frozen and
stands. V6's disposition is **parked: composable candidate**, not a dead end. (#3724 nonetheless
added a `frontier/dead-ends.tsv` row when it merged its records. That file is append-only, so
whether the row stays is Louis's decision.) This entry asks three questions: is the gain real, where did it go,
and what should be merged?

## 1. Is the gain real? The interval readback

The stopping run had 16 paired rounds per cell. Each figure below is the geometric mean of the
paired V6/master wall ratios, with its 95% t-interval.

| cell | geo mean [95%] | median | sd of log ratio | resolvable at 80% power |
|---|--:|--:|--:|--:|
| default wikidata 1T | 0.9939 [0.9842, 1.0036] | 0.9928 | 1.82% | 1.28% |
| jcc32 wikidata 1T | 0.9981 [0.9927, 1.0035] | 0.9960 | 1.01% | 0.71% |

**Neither 1T interval excludes zero.** The run could not have told a 0.5% gain from none.
The same bundle's whole-process `perf stat` (5 pinned repetitions per arm) is tighter. Cycles
fall by 0.26% [0.06, 0.45] (default) and 0.52% [0.28, 0.76] (jcc32), so a gain is there. But it
is about 3.3-6.8 M cycles a decode, against the kernel bench's 38 M.

So the right question is not whether V6 helps but where 85-90% of the kernel's saving went.
Instructions fall by the expected 37-47 M, and `ld_blocks.store_forward` falls 60%, yet cycles
barely move.

## 2. Where the saving went

The owner named three candidates:
1. the step is a small share of in-context time;
2. its stalls were overlapped by other work, so another stage now sets the pace;
3. the harness misrepresents context.

The stage counters were bracketed around the elimination loop (`elimination`) and, separately,
around the construction of the arena it walks (`elim_construct`: `node`, `append_to`, `close`).
That split is `i9/stage_patch.py`. Medians are in ms per decode, from 6 rotated rounds:

| stage | master | V6 | V6 − master |
|---|--:|--:|--:|
| `elimination` | 34.13 | 26.62 | −7.51 (−22%) |
| `elim_construct` | 10.26 | 16.67 | **+6.41 (+62%)** |
| every other stage | 310.95 | 310.10 | ≈0 |

- **(1) does not hold.** The elimination is 9.6% of in-context decode time, close to the 10%
  instruction share the projection used. Time share and instruction share agree here.
- **(2) does not hold.** No other stage's time moves. Nothing absorbed the loop's saving.
- **The loop cut survives in context**, at 22% against the kernel's 27-30%. The gap is
  legitimate: in context, master's loop already runs 110.8 instructions a step, not the copied
  kernel's 136, because LTO and the caller's surrounding code trim it.
- **What cancels it is new work the port added outside the loop.** V6's arena construction
  costs 62% more. The cause, from Callgrind:
  - `node()` gained `self.a[at..at + L::STRIDE - 2].fill(0)`, which establishes the B5
    argument's invariant I (a fresh node's link words are zero).
  - LLVM did not fold the slice length, so each of `node()`'s five inlined sites calls
    `memset@GLIBC` to clear 8 bytes. That is 1,803,440 `memset` calls a decode against 466
    (+23.4 M instructions).
  - The rest is the construction asserts the port added to `node`, `append_to` and `close`.

So the answer is closest to **(3)**, but the harness did not misrepresent the loop. It
measured only the loop, and the port's cost lies outside it. The kernel bench compared two
copies of the elimination loop over pre-built arenas. Construction was identical in both
copies there, so it was never timed. Production V6 changed construction to prove its unsafe
loop safe.

The arithmetic closes:
- the projection is (0.73 − 1) × 9.6% ≈ −2.6%;
- in context, the loop's −22% × 9.6% = −2.1%;
- construction's +6.41 ms of 355 ms is +1.8%;
- that nets −0.3%, the i9's −0.26% cycles.

**A rescue follows directly.** V6b writes the two or four link words with direct stores, guarded
by a `const` assert on the stride. It has the same semantics and the same invariant, but no
call. Construction then costs +2.66 ms instead of +6.41. The remaining +2.3 ms is the asserts:
V6c, a ceiling arm that makes them debug-only and is not B5-valid, brings construction to
10.61 ms against 10.26. On the VM, V6b nets about −1.4% of decode, and a design that hoisted
the asserts would net about −2%. V6b passes the 308 lib tests and is byte-exact on Wikidata and
text at 1T and 10T in both builds (smoke).

## 3. Corrections to method

- **Projection.** A whole-decode estimate from a copied-kernel result must be the in-context
  change of every stage the port touches, divided by total time. It is not kernel cut × share.
  The construction-side cost of making the kernel safe belongs in the estimate. Stage counters
  bracketed around the changed region (here `stage_patch.py`'s two brackets) give it directly.
  Kernel cut × time share is an upper bound on the loop's term only.
- **Kernel bench flag.** Until a variant's construction and caller changes are timed with it,
  an isolated-loop result from the kernel bench (#3733) is an upper bound, not a prediction.
  This applies to any port that adds work outside the copied loop: asserts, zeroing, or a changed
  call shape. Before projecting, check the port's diff for code outside the copied region. The
  stage-counter recipe here is the in-context check that the kernel bench lacks. The flag is now
  at the top of `research/explorations/i9-kernel-bench/README.md`.

## 4. The powered measurement and the composite

`bench-v6-in-context-i9` puts these arms in every round, in rotated order:
- master;
- V6;
- V6b;
- `t5`: a research port of the spelling keeper T5 into production `out_tail_tour`, not
  B5-reviewed;
- `v6b_t5`: the composite of V6b and `t5`.

It runs 120 rounds for Wikidata 1T and 10T and 60 for text, in default and jcc32 builds. It
also runs stage counters with cycles, instructions and Top-Down L1 per stage, and whole-process
`perf stat`. Additivity is tested per round: the composite's ratio against the product of its
parts' ratios. On composite membership:
- single-thread-fused-settle has not landed;
- P6 lives in `Program::spell`, which only `decode_parallel` uses and no cell runs;
- so the composite is V6b plus T5.

**A VM indication**, not evidence, from 8 rotated rounds of stage brackets in the default build:
- the paired wall ratios are V6b 0.970 [0.951, 0.991], `t5` 0.979 [0.957, 1.001] and the
  composite 0.968 [0.945, 0.992];
- the elimination gains carry into the composite intact;
- T5's spelling gain (−4.0 ms, or −9%) almost disappears there (−0.5 ms).

The patches touch disjoint files, and the composite's spelling code is the same size. Only its
placement differs: the hot kernel starts at 0 mod 64 alone and at 16 mod 64 in the composite.
In jcc32 builds, where both start at 32 mod 64, alone and composite spell alike (43.2 against
44.1 ms), and T5's default-build gain is gone. So on the VM the apparent interference is
layout. T5's in-context gain is placement-sensitive, which a port must address, for example
by aligning its hot loop. The i9 run records every hot function's offset (`layout.tsv`) to
tell layout from mechanism there.

**Status:** frozen, smoke-tested end to end with all five arms (40/40 decodes byte-exact),
independently reviewed FIT TO QUEUE at 65c6354c (review 6425053739), and queued behind the
general-dispatch runs. Results will be added here when the bundle returns.

## 5. Recommendation

Pending the i9 run. The VM diagnosis already points to one change. Whichever arm wins, V6's
construction-side `fill(0)` should become direct stores (V6b): same invariant, no `memset` call.
That delta to #3724's B5 argument is small but changes unsafe-adjacent code, so it needs a B5
re-check. The merge decision is recorded in `needs_louis` on claim `v6-in-context`.
