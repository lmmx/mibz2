# A dispatch point after MTF/RLE2 in the recycled worker

21 December 2026 · `decoder-composition--post-mtf-dispatch`

The [reflection journal](2026-12-21-reflection-migration-and-implementation-towers.md)
identifies the end of MTF/RLE2 as a safe decision point (§§3.3, 3.6).
The question here is what the block can still choose at that point, and
whether doing so is worth its price in the whole decoder.

## Matching matters

I reproduced [v5's score](../../research/composition-probes/factorial-stack-composition/v5/score.py)
from the final cooperative bundle at evidence commit
`9660fcf1529ebd408817a154158f1d6617020191`. Ratios to the original
base were 1.0255 for runs and 1.0226 for pattern on default at ten threads.
The scanner had already run before the proposed checkpoint. V5's base had
M off and its winner had M on. Its original comparison cannot supply a
matched downstream control.

Every arm here uses `par-fused,worker-kernel-stack,atlas-magic-avx2`.
The fixed downstream base adds nothing. The fixed winner (star) adds
retained ranks, BM8 elimination and V6 settlement. The dispatcher builds
on star. The [source trace and protocol](../../research/composition-probes/post-mtf-dispatch/README.md)
explain which record consumers, fallback paths and column consumers can
read this state. The release gate and the separate factorial confirmation
are unchanged.

The census found **zero Open blocks in all five breadth files**. Runs
is one 63,372-row block that expands to 2,500,444 bytes. Pattern has six
blocks below the 1/64 density threshold. These admissions make a local
switch among R, B and S ineffective on those guards. They do not explain
the cause of a difference in the earlier parallel run.

## Original-block prices

On a single pinned Xeon vCPU I built private copies of `d22f44bb1` in
both layouts, with a trace census and 28 timed arms per layout. The
clock covers the output take after the compact front and pointer check
through RLE1 and CRC. I compared every byte with libbzip2, verified
compiled code and paired 12 shuffled/reversed sweeps per original.
The minimum of per-block medians is optimistic. The cross-sweep estimate
selects on even sweeps and prices on odd ones, then swaps. Both pay the
measured whole counted branch including a consumer call. On 431 Wikidata
blocks this costs 0.975 / 1.198 µs (default / jcc32).

| All originals | Blocks | Optimistic net saving vs star, % | Cross-sweep net saving vs star, % |
|---|---:|---:|---:|
| Wikidata | 431 | 7.17 / 7.27 | −0.67 / −2.48 |
| text | 8 | 29.07 / 29.97 | 28.20 / 25.37 |
| runs | 1 | 2.91 / 11.66 | −1.81 / 12.64 |
| pattern | 6 | 10.30 / 4.02 | 7.15 / −2.73 |
| records | 3 | ≈0 / ≈0 | ≈0 / ≈0 |
| random | 3 | ≈0 / ≈0 | ≈0 / ≈0 |

A correction matters on runs. Below 65,536 rows Segmented already calls
the plain walk. Choosing the faster of those identical walks in different
binaries had given a spurious 7.35% default cross-sweep saving. I removed
the duplicate before selecting a rule. The [full table](../../research/composition-probes/post-mtf-dispatch/findings.tsv)
separates the training, held and pooled results and gives the two-control
ceiling. Negative savings mean a loss. These times cannot predict
ten-thread wall time.

## What changed

The [rule](../../research/composition-probes/post-mtf-dispatch/RULE.md)
was frozen at `ef8492062` before inspecting held costs. It retains star
for the 233 Open originals, which account for 209,697,662 of 209,706,557
Wikidata rows. A count or dense-cap refusal before induction admits two
other consumers on blocks of at least 4,096 rows.

* **Sparse records.** Coalesce up to 64 maximal L runs and sort by byte and
  L position to represent the forward inverse of LF. Within each band
  the output byte and displacement are constant. Intersect the allowed
  shifts through a short word. Repeating its displacement within those
  bounds proves each extra copy and the next row. Stop at the block
  length even when a cycle is shorter and does not divide it. On each
  training pattern block the reference orbit certified 899,969 copied
  bytes in a single jump with 12 other steps. The paid path discovers
  the proof on the fly. It falls back if the band or search budget runs
  out.
* **Dense refusals.** Invert into reusable scratch and expand directly
  into the pool result. Supplying the output length as a training oracle
  helped on synthetic long runs, but paying for a complete length pass
  removed the saving. Instead, below the segment cutoff a possible long
  run in the first 256 inverted bytes may reserve at most
  `259 floor(n/5) + n mod 5 + 384` bytes, under 4 MiB. On 20 independent
  short synthetic blocks summed across layouts this cost 21.647 ms vs
  27.504 ms for ordinary staging. The hint only changes allocation. The
  existing checked RLE1 decoder determines the bytes.

The feature is off by default. Only recycled workers enable it. No new
unsafe code, saved index, sidecar or machine test. The stock path handles
small tails, columns, failed attempts and any later construction or
settlement retry. New scratch is lazy, at most one extra inverted block
per worker, and appears in the allocation ledger.

## Fresh paired test of the frozen rule

The split keeps each original intact. Wikidata windows 2, 5, 8 and 11
(zero-based) were held together, plus every third original elsewhere.
There are 271 training and 181 held blocks. Runs has no independent held
original. The integrated grid at `2a8961ca5` compares both controls and
the paid dispatcher. The cells below are dispatch/star, lower is better.

| File | Training | Held | All | Leave this file out |
|---|---:|---:|---:|---:|
| Wikidata | 0.991 / 0.973 | 1.001 / 0.985 | 0.995 / 0.977 | 0.995 / 0.977 |
| text | 0.952 / 0.916 | 0.823 / 0.829 | 0.919 / 0.894 | 0.919 / 0.894 |
| runs | 0.639 / 0.686 | — | 0.639 / 0.686 | 0.639 / 0.686 |
| pattern | 0.092 / 0.088 | 0.089 / 0.089 | 0.091 / 0.088 | 1.000 / 1.000 |
| records | 0.957 / 0.924 | 1.043 / 1.117 | 0.975 / 0.963 | 0.975 / 0.963 |
| random | 1.062 / 1.057 | 1.111 / 1.069 | 1.065 / 1.058 | 1.065 / 1.058 |

The leave-one-corpus-out stress test refits inclusion on other training
files. Without pattern there is no sparse training family. That fold
therefore gets ordinary star plus the dispatch charge. The other folds
retain the rule. A visible risk remains on random, where the unchanged
column route measured slower locally.

[Omitting each pair of opposite schedules](../../research/composition-probes/post-mtf-dispatch/VERIFICATION.md#sensitivity-of-the-local-totals)
leaves random slower than star and records slower than the matched base
in every subset. Neither runs the new record branch. Within each layout
the four main column kernels match in disassembly after address
normalisation across the three probes and three clocks. The physical
test needs both controls even on files that always take the same route.

## Output and recovery

With a private entry flag on the recovery path, the pre-change base
and star at `d22f44bb1` and the candidate at `2a8961ca5` each returned
979,105,736 bytes across the registered repetitions at ten threads.
Every byte matched libbzip2. All block counts matched and no file
entered streaming recovery. In a separate [transcript comparison](../../research/composition-probes/post-mtf-dispatch/parity.json)
315 generated cases at one and four threads gave 594 errors with
recovery and 36 successes without it. The three arms agreed on the
delivered bytes up to the error, diagnostic including position, and
entry into recovery, even where the return value lacks statistics.
Cases include truncation, corruption, a valid preceding stream,
trailing bytes and excessive false candidates. This is differential
evidence over the specified inputs. The induction and streaming retry
contracts themselves are unchanged.

An additional [structured differential](../../research/composition-probes/post-mtf-dispatch/VERIFICATION.md)
exercised both new retry paths on arbitrary columns, short cycles and
incomplete runs. All 504 transcripts agreed at 1, 4 and 10 threads.
In 345 cases delivery completed normally. All 159 failures agreed on
the diagnostic, bytes delivered and entry to streaming recovery.
An [untimed 10-thread trace](../../research/composition-probes/post-mtf-dispatch/routes.json)
found the same paths for all copies of each original in both layouts.
Runs took the bounded reserve after a capacity refusal. All six pattern
blocks took the sparse path. Text had four count and four capacity
refusals. Neither new consumer needed a retry on the registered inputs.

## Follow-up on the unchanged column path

The [remaining column walks](../../research/composition-probes/post-mtf-dispatch/COLUMNS.md)
were priced from the same L and counts. The closest of five additional
options, removing prefetch, cost 1.051 / 1.045 times the normal LF walk
on the four training originals. None earned a nomination in either
leave-one-file-out check. The optimistic, charged minimum over all
six column originals saved 1.12% / approximately zero. This exhausts
the column sweeps. The frozen rule is unchanged.

The initial accounting in COLUMNS conservatively counted the two
integrated controls again. A [comparison of the actual timed code](../../research/composition-probes/post-mtf-dispatch/control_pairs.json)
found byte-identical text in each pair, with matching options and probe.
That leaves two of the original 40 distinct arms for the remaining
record consumers. Their [diagnostic plan](../../research/composition-probes/post-mtf-dispatch/RECORDS.md)
keeps the 32-sweep bound and cannot change the workstation registration.
On the original training groups [A6b and staged Cells](../../research/composition-probes/post-mtf-dispatch/RECORDS-results.md)
cost 1.124 / 1.131 and 1.637 / 1.930 times RBSM, respectively,
including the charge. Neither qualified for another comparison.
These last two alternatives complete the 40 distinct local arms per
layout. No further local block timing under this registration.

## Physical decision

The comparison uses the decoder from the paired test. Before any
workstation request, Taplo sorted the six Cargo dependencies of the
feature at `bfec3a06e`. The candidate pin and source hashes were
refreshed for this formatting change. The decoder tree
(`82ebc3deb2f2b312931123e46dae55826d0d45ec`), dependency set,
lockfile, contrasts, budget, scoring code and thresholds are unchanged.
For both fixed strategies and both layouts the local clock's entire
compiled `.text` section [matched the original parent byte for byte](../../research/composition-probes/post-mtf-dispatch/control_code.json).

[Registration](../../bench/cooperative/bench-post-mtf-dispatch-i9.json)
for 144 paired 10-thread rounds in two layouts. Require a clear Wikidata
win over the matched base. Either beat star clearly too, or retain its
Wikidata result within a 1% point margin and a 1.5% upper confidence
limit while improving runs and pattern against both controls. Check all
five guards against both controls, with point ratios at most 1.015.
The registered scorer also enforces memory and integrity gates. Until
a complete i9 readback, the local result is only a reason to run that
comparison. This says nothing about fresh-buffer `decode_parallel`.

At 13:27 UTC a separate factorial guardrail follow-up on the i9 returned
`RESOLVED_PASS` (evidence `5a251ddfb`, run `20261221T132440Z`, SHA-256
`52f6330416f41ac641f6a0dd890036aeab5a35f1adbb9594363ce8093ea1de9a`).
Its paired pattern ratios were 0.99721 / 0.99979 and runs ratios
0.98933 / 0.98991 in its own comparison. This is further reason to
measure both matched controls in the same rounds. These observations
are separate from the frozen screen and do not enter the decision.

Master subsequently incorporated the new defaults in `be447b48a`
(#3858). That change was external to this experiment. The comparison
still requires the original feature graph. Enabling just the scanner on
top of the new defaults would leave R+B+S enabled in the base arm.
The workstation registration binds the old defaults, both fixed feature
lists and the decoder source, including the opt-in code. Use the
experiment branch for the measurements. The separate
[compatibility check](../../research/composition-probes/post-mtf-dispatch/VERIFICATION.md#current-source-and-workstation-gate)
exercises the revised route split on the source tree merged by #3858.
