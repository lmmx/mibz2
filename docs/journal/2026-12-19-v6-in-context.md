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

### The same brackets on the i9

The i9 run (§4) repeated the brackets with cycles, instructions and Top-Down L1 per stage,
6 rotated rounds, 1T Wikidata. Its master decode is 1,479 M cycles (default) and 1,484 M (jcc32).
Each term below is a stage's change as a share of master's whole decode:

| build | arm | `elimination` | `elim_construct` | other stages | whole decode (stage sum) |
|---|---|--:|--:|--:|--:|
| default | V6 | −26.8 M (−19.9%): −1.81% | +19.9 M (+40%): +1.35% | +0.10% | −0.36% |
| default | V6b | −25.5 M (−19.0%): −1.72% | +12.8 M (+25%): +0.87% | +0.07% | −0.78% |
| default | V6c (ceiling) | −25.5 M: −1.72% | +1.9 M: +0.13% | −0.34% | −1.93% |
| jcc32 | V6 | −26.4 M (−19.5%): −1.78% | +22.1 M (+44%): +1.49% | −0.31% | −0.60% |
| jcc32 | V6b | −26.9 M (−19.9%): −1.81% | +14.7 M (+29%): +0.99% | −0.05% | −0.87% |
| jcc32 | V6c (ceiling) | −26.8 M: −1.81% | +2.8 M: +0.19% | −0.04% | −1.66% |

The VM's diagnosis carries over, with one refinement.
- **(1) does not hold.** The elimination is 9.07% (default) and 9.12% (jcc32) of decode cycles.
- **(2) does not hold.** The other stages together move by no more than 0.34% of decode.
  The largest single change is 2.7 M cycles, in `pass1`, which no arm changes. That is
  placement, not a stall moving elsewhere. Nothing absorbed the loop's saving.
- **The port's added construction work is the main cause:**
  - It costs back 74% (default) and 84% (jcc32) of V6's loop saving.
  - It costs back 50% and 55% of V6b's.
  - Construction's instructions rise from 154 M to 240 M under V6, 215 M under V6b and 168 M
    under V6c. The `memset` calls are therefore about 25 M instructions of V6's rise. The
    per-node asserts are about 47 M of V6b's.
- **The isolated loop also overstated the loop's own cut by about a third.** In context the cut is
  19-20%, against the kernel bench's 27% (default) and 29% (jcc32) on the same i9. That is the
  genuine harness part of explanation (3). Instructions fall 32% (360 M to 244 M), as in
  isolation, but in-context cycles do not follow.

**What sets the pace inside the loop is now misprediction.** Top-Down shows:
- master's elimination is 28% bad speculation (default; 26% jcc32);
- V6's is 35% (33%);
- in cycles, bad speculation is 37.5 M before and 37.6 M after (35.2 M and 35.9 M in jcc32).

V6 removed retiring and back-end work, including the store-forwarding round trip, and left the
mispredicted branches untouched. Those branches are now over a third of the remaining loop.
Across the whole decode, no other stage stalls more because of V6. The largest stages are
unchanged: `rle1` (259 M cycles, 43% back-end bound), `spelling` (206 M) and `chase_or_walk`
(178 M, 56% back-end bound). A further elimination gain must attack the step's data-dependent
branches, not its stores.

## 3. Corrections to method

- **Projection.** A whole-decode estimate from a copied-kernel result must be the in-context
  change of every stage the port touches, divided by total time. It is not kernel cut × share.
  The construction-side cost of making the kernel safe belongs in the estimate. Stage counters
  bracketed around the changed region (here `stage_patch.py`'s two brackets) give it directly.
  Kernel cut × time share is an upper bound on the loop's term only. On the i9 that upper bound
  is −2.45% (default) and −2.63% (jcc32). The loop's own in-context term is −1.81% and −1.78%.
  V6's whole-decode change is −0.36% and −0.60% by stage sum, and −0.37% and −0.98% by
  `perf stat` cycles.
- **Kernel bench flag.** Until a variant's construction and caller changes are timed with it,
  an isolated-loop result from the kernel bench (#3733) is an upper bound, not a prediction.
  This applies to any port that adds work outside the copied loop: asserts, zeroing, or a changed
  call shape. Before projecting, check the port's diff for code outside the copied region. The
  stage-counter recipe here is the in-context check that the kernel bench lacks. The flag is now
  at the top of `research/explorations/i9-kernel-bench/README.md`.
- **What the kernel bench would need, and why it is not done here.** `elim-screen` loads each
  block's arena as dumped just before `eliminate`. Construction has already happened, so no
  variant of the harness can time it. A construction-inclusive bench needs a second capture point
  at the arena's first `node()` call, together with the sequence of construction calls. That is a
  new production dump hook plus a harness rewrite. The bracketed stage-counter recipe answers
  the same question in context, in about 20 minutes of the i9 run. So the bench keeps its flag,
  and its results are read as loop-only upper bounds. Even then, the in-context loop cut is about
  0.7× the isolated one (19.5-20% against 27-29%).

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

**Result.** The run is attempt `20261219T180702Z-65c6354c7317` (i9-10900K, 18:07-20:35Z). Its
evidence is in commit `867786a1` on `origin/evidence`: bundle
`v6-in-context-i9/run-20261219T180707Z.tar.gz`, SHA-256 `93bf1d02…c54c4`. 40/40 decodes are
byte-exact. Each figure is the geometric mean of paired arm/master wall ratios with its 95%
t-interval. Wikidata cells have n = 120 and text cells n = 60:

| arm | build | wikidata 1T | wikidata 10T | text 1T | text 10T | `perf stat` 1T cycles |
|---|---|--:|--:|--:|--:|--:|
| V6 | default | 0.9924 [0.9891, 0.9957] | 1.0031 [0.9908, 1.0155] | 1.0017 [0.9970, 1.0065] | 1.0041 [0.9905, 1.0179] | 0.9963 [0.9928, 0.9999] |
| V6 | jcc32 | 0.9940 [0.9916, 0.9963] | 0.9846 [0.9706, 0.9988] | **1.0047 [1.0004, 1.0090]** | 0.9969 [0.9788, 1.0154] | 0.9902 [0.9832, 0.9972] |
| V6b | default | **0.9854 [0.9824, 0.9884]** | 1.0005 [0.9884, 1.0127] | 1.0032 [0.9974, 1.0091] | 1.0004 [0.9855, 1.0155] | 0.9892 [0.9853, 0.9932] |
| V6b | jcc32 | **0.9907 [0.9881, 0.9933]** | 0.9788 [0.9660, 0.9918] | 1.0020 [0.9968, 1.0073] | 0.9905 [0.9747, 1.0065] | 0.9848 [0.9777, 0.9919] |
| `t5` | default | 0.9864 [0.9837, 0.9892] | 1.0029 [0.9907, 1.0152] | **1.0061 [1.0014, 1.0109]** | 0.9978 [0.9794, 1.0166] | 0.9898 [0.9857, 0.9939] |
| `t5` | jcc32 | 0.9885 [0.9857, 0.9913] | 0.9887 [0.9761, 1.0014] | 1.0024 [0.9988, 1.0061] | 0.9926 [0.9753, 1.0102] | 0.9816 [0.9749, 0.9883] |
| `v6b_t5` | default | 0.9761 [0.9728, 0.9795] | 1.0033 [0.9911, 1.0157] | **1.0085 [1.0026, 1.0145]** | 0.9973 [0.9821, 1.0127] | 0.9770 [0.9730, 0.9810] |
| `v6b_t5` | jcc32 | 0.9818 [0.9791, 0.9846] | 0.9868 [0.9738, 1.0000] | 1.0029 [0.9986, 1.0071] | 0.9922 [0.9749, 1.0099] | 0.9757 [0.9691, 0.9823] |

The frozen verdicts, exactly as the rule printed them:

> v6: NOT SHOWN (jcc32 text/1T regresses [1.0004, 1.0090]) | v6b: KEEP | t5: NOT SHOWN (default
> text/1T regresses [1.0014, 1.0109]) | v6b_t5: NOT SHOWN (default text/1T regresses [1.0026, 1.0145])

**V6b's gain is real.** At 1T Wikidata it is −1.46% (default) and −0.93% (jcc32). Both intervals
exclude zero, and no cell regresses beyond its interval. V6 alone is also faster on 1T Wikidata,
by −0.76% and −0.60% with intervals excluding zero. But its jcc32 text/1T cell regresses, so under
the frozen rule V6 is not shown. 10T walls do not resolve below about 1.2%. CPU time at 10T does:
V6b uses 1.3% less CPU in default (0.9867 [0.9771, 0.9963]) while its wall stays flat. At 10T
the wall is set by the parallel pipeline's critical path, not by total work.

**The text/1T regressions are not caused by the arms' code.** Text has no Open blocks (`text_x4`:
0 Open blocks under `OpenCells::cap`, `docs/journal/2026-12-19-hot-loop-chain-spelling.md`), so
no arm's changed code runs on it. All eight arm × build text/1T point estimates lie above 1, with
a mean of +0.39%. Only the three largest clear their intervals. This looks like a placement shift
common to every patched binary, measured against master's link. The hot functions' offsets move
by 16-48 bytes between binaries (`layout.tsv`). Stage counters were not taken on text, so this
remains an inference, not a measurement. The rule is frozen, so the verdicts stand as printed.

**The composite: the gains add.** The per-round interaction is log(composite) − log(V6b) −
log(`t5`) against master:

| cell | interaction [95%] | reading |
|---|--:|---|
| default wikidata 1T | 1.0043 [1.0001, 1.0085] | interfere, by 0.43% |
| jcc32 wikidata 1T | 1.0026 [0.9988, 1.0064] | add |
| jcc32 wikidata 10T | 1.0197 [1.0013, 1.0385] | interfere, in wall only |
| the other five | intervals contain 1 | add |

Neither interference is mechanism.
- The stage counters show the two gains carried intact into the composite:
  - elimination −26.8 M cycles, against −25.5 M for V6b alone;
  - spelling −16.5 M, against −16.9 M for `t5` alone (jcc32: −18.3 M against −15.9 M).
  - The stage sums add: −1.94% for the composite against −0.78% − 1.20% = −1.98% (default), and
    −2.19% against −1.87% (jcc32).
- The default 1T shortfall sits in `pass1`, which neither patch touches:
  - `pass1` is −2.1 M under V6b and −1.7 M under `t5`, but +1.4 M under the composite;
  - its front-end-bound share is 3% in the first two and 5% in the composite;
  - those 5 M cycles are 0.35% of decode, most of the 0.43%;
  - this is placement of unchanged code.
- The jcc32 10T interference is in wall time only. CPU time adds: V6b 0.9906 × `t5` 0.9904 =
  0.981, against 0.9785 for the composite.
- The VM's finding that T5's gain vanished in the composite does not reproduce on the i9. There,
  the spelling kernel's offset did not cost it the gain.

So V6b and T5 compose. The composite is the largest whole-decode gain measured here: −2.39%
[−2.72, −2.05] (default) and −1.82% [−2.09, −1.54] (jcc32) at 1T Wikidata, and −2.30% / −2.43%
in cycles. Under the frozen rule, though, it is not shown, because of the text/1T cell its code
never executes.

## 5. Recommendation

**Merge V6b**, not V6. It is the one arm the frozen rule keeps. It replaces V6's `fill(0)` with
direct link-word stores under a `const` stride assert: the same invariant I as #3741's B5
argument, without a libc call per node. The unsafe loop `eliminate_narrow` is, in source, identical
to the one #3741 accepted. Only `node()`'s safe construction code differs. A B5 re-check of that
delta is the remaining condition (section "V6b against #3741's B5 argument" in the exploration
README).

**The composite** adds T5 and is worth about 0.9 percentage points more at 1T. Its `t5` half
belongs to claim `hot-loop-chain-spelling-production`, not to this one. It has had no B5 review,
and it should not merge until a placement-controlled run settles the text/1T guard. Two
candidates: an arm that perturbs master's layout alone (a no-op patch), or pinned function
alignment in both arms.

**Next levers, in order of size:**
1. The construction asserts. V6c's ceiling shows another −1.15% (default) and −0.79% (jcc32)
   available. Getting it needs the invariant established once per arena, not per node, while
   staying B5-valid.
2. The elimination step's mispredicted branches. They are now over a third of the loop's cycles,
   and V6 did not touch them.

The merge decision, with these numbers, is in `needs_louis` on claim `v6-in-context`. So is the
`dead-ends.tsv` row, which conflicts with V6's parked status.
