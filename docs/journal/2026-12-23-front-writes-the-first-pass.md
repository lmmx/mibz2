# The front can write Open's first pass itself (23 December 2026)

**Result.** On `decode_parallel`'s fresh-output route, the MTF front now queues Open's retained ranks and
lists its strips directly. The run records and the whole of Pass 1 are gone. On a 4-core VM the call is 7 to 10% shorter
on Wikidata and on held-out Wikidata chunks, in both code layouts. Output is exact. Its
first i9 run was a small gain (section 8). The second, on top of #3628, says ACCEPT for #3940's default (`front-ranks`): 4 to 5% less
time on Wikidata at 10 threads (section 10). A side effect on other
decoders, found through CI's bench, was removed before it merged (section 11).

Files, frozen rule and raw results:
[research/composition-probes/program-retained-ranks](../../research/composition-probes/program-retained-ranks/README.md).
Base: 0.5.35 at `0164e72d`.

## 1. Where the route computed things twice

| boundary | one stage knows | the next recreated |
|---|---|---|
| retained constructor and the RLE1 edit | each byte's first retained rank, while it writes its nodes | the whole older constructor ran, because only it recorded that table |
| front and Pass 1 | byte, width and rows so far, for every run | the front wrote a record; Pass 1 read it, split at 16 rows and queued it |
| front and Pass 1 | a run of more than 127 rows is one run | cut into records of 127, then merged again |

The first was a known gap. 0.5.35 made retained ranks the default, but all 233 Open blocks on this route are
captured as Programs, and a capture turned them off (`RankSkipProgram`). The Program needs `ret_start`: how
many retained rows come before each byte's first row. The retained constructor passes every one of those rows in
order, so it now writes the table with one comparison a strip.

## 2. What each step was worth

Million cycles over Wikidata x1, two workers, minimum of nine:

| stage | 0.5.35 | front queues the ranks |
|---|--:|--:|
| front | 69.0 | 96.2 |
| check before Pass 1 | 1.7 | 0.3 |
| Pass 1 | 70.8 | 0.5 |
| strip coordinates and node build | 31.7 | 20.7 |
| elimination, seal, wiring, RLE1 edit, chase | 180.1 | 183.1 |
| spelling into fresh pages, with CRC | 184.9 | 187.4 |

Pass 1 cost 71 and its work inside the front costs 27. The 0.5 left is a few dense blocks that still take the old way.

## 3. The two attempts before it

**Queues at their own addresses: STOP.** The front counts each byte's rows, so each queue could sit at a fixed
address, with no chunks to link and no capacity check. It was slower. Given exact sizes for free, Pass 1 gained
about 2 of 71 and wiring lost as much. The chunk allocator looks like waste and costs nothing measurable.

**The front separates thick runs, Pass 1 stays: worked, then superseded.** This connected `split-flatq`'s front to the
retained constructor. Pass 1 halved, from 71 to 36, and the front rose by 23. The mispredicted "is this run over 16
rows?" branch had moved, not gone. What was left of Pass 1 only copied records into queues, which is what
suggested not writing the records.

## 4. Why an earlier fold stopped and this one does not

`mtf-fold` (November) also skipped the records, and was 3 to 8% faster on Wikidata workers. It stopped because
text blocks ran the whole fold before Open refused them (text 36 to 47% slower), and because of a buffer swap on `runs`.

- Here the symbol-share test runs first, so text does not enter, but for one short final block.
- A Program has no such swap.
- Ranks are stored as each run is decoded, not batched and flushed. There is no call in the loop.

One guard did fail at first: `runs` was 1 to 3% slower. My first explanation, the cost of zeroing an unused
buffer, was wrong; the fix for it changed nothing. The file's second block has 219,475 symbols, passes the share
test and is refused by Open at the very end (28.7% of rows kept against a 27% limit). The front now declines a
block with more literals than 16% of its bound, which it knows before the costly loop. That limit was set after
seeing the failure. Since then `runs` is level and two new Wikidata chunks gain as much as before.

## 5. Whole calls

Later calls in a process, ratio to 0.5.35, 95% interval:

| input | default | JCC-32B |
|---|--:|--:|
| **Wikidata x1, corrected base, 40 rounds** | **0.901 [0.874, 0.928]** | **0.929 [0.911, 0.947]** |
| **held out, c07, corrected base, 40 rounds** | **0.925 [0.907, 0.944]** | **0.909 [0.876, 0.944]** |
| Wikidata x1, first base | 0.924 [0.915, 0.932] | 0.925 [0.917, 0.933] |
| held out, c07, first base | 0.911 [0.904, 0.918] | 0.914 [0.906, 0.923] |
| held out, c02, first base | 0.910 [0.896, 0.924] | 0.913 [0.901, 0.925] |
| held out, c05, first base | 0.903 [0.895, 0.911] | 0.902 [0.894, 0.910] |
| the same build again, final run | 1.002, 1.000 | 1.003, 1.000 |
| `runs` | 0.993 [0.978, 1.009] | 0.993 [0.981, 1.006] |
| `text` | 1.011 [0.9995, 1.023] | 1.008 [0.999, 1.018] |
| `pattern` | 0.994 [0.980, 1.008] | 0.999 [0.988, 1.010] |

`text` may be about 1% slower: its short last block is tried and refused. `records` and `random` were level in an earlier,
noisier run and never enter. Peak RSS on x4 is unchanged (876 against 880 MiB).

**Correction, same day.** The base in every timing here was this branch built without the feature, and that build was
not quite 0.5.35: three of Open's construction functions carried the unused `ret_start` recorder. Output was
unaffected. The recorder is now compiled only with the feature, and every library function of the default build has
master's machine code (`onebyte`'s 2 to 3% in CI prompted the comparison; it runs none of those three). The bold rows
repeat the timing against the corrected base, on a noisier machine after a restart. The first base, timed beside it, is
0.984 [0.949, 1.020], 1.012 [0.992, 1.032], 1.009 [0.994, 1.025] and 0.998 [0.967, 1.030], so the mistake does not show. An
earlier 16-round repeat was too noisy to settle and is kept (`pair-vm-4`). The guards were not repeated.

## 6. Checks

- Wikidata and c05 match libbzip2. Every timed run's output matched the base's.
- Queues, strips, primary row and counts equal a row-by-row model for every primary row of a mixed column, and across
  chunk ends and 65,536-rank boundaries. On 4,000 blocks of arbitrary symbols, whenever the new front finishes, the
  shipped one finishes with the same rows and records.
- 7,200 damaged files, on the final code, give the same error, block and bit position as the base.
- All 233 Open blocks are still captured as Programs, now with retained ranks.
- All test suites pass with the feature on, clippy is clean, and the default build has master's machine code.

**Not done.** `src/runs/ranks.rs` has a new unsafe loop. It needs an independent B5 review before any merge into a
default, and no Miri run has covered it. The mutation test never produced a damaged file that still decodes.

## 7. What it might be worth on the i9

Unknown until it runs. Earlier worker changes kept about half their VM gain there, and page faults are a larger
share of this route. I predict 2 to 4% off the whole process on Wikidata x4 and a little more on distinct blocks.
`bench-front-ranks-i9` is written, with its rule frozen.

The recycled-buffer readers still write records and run Pass 1. The same front could serve them; that is a separate
change with a different consumer.

## 8. The i9 result: a small gain, and a corpus that was decoded twice

By the frozen rule the verdict is SMALL GAIN. The whole process takes 0.960 [0.952, 0.967] of the time on Wikidata
x4 and 0.987 [0.979, 0.995] on the distinct blocks (0.967 and 0.988 with aligned branches). I predicted 0.950 to
0.975 for distinct, and that was wrong. In the aligned build `records` and `random` read 2% slower, past the
guard limit, with intervals that include no change; the default build does not show it. That is not settled.

The distinct corpus decodes to 2.49 GiB. The direct route has room for 1 GiB. When it runs out it throws its work
away, and the stream route decodes the whole file again with the old front. So the new front only sped up work that
was then discarded. [#3628](https://github.com/lmmx/mibz2/pull/3628) already removes that second decode. I built the
two together and timed Wikidata x8, 1.68 GB, on the VM: the new front takes 0.982 [0.961, 1.004] of the time without
#3628 and 0.907 [0.881, 0.934] with it.

This explanation came after the verdict and does not change it. The rule says to compose first, so the next i9 run
of this front should sit on top of #3628. I should have checked the deciding input against the route's limit before
freezing a prediction for it.

## 9. Composed, and put forward as a default (24 December)

On top of #3628 the call takes 0.941 [0.922, 0.961] of the time on 1,832 distinct blocks (1.4 GB out, VM, 4 workers). #3925 and
#3936 supply the same `ret_start` table, so their 2% is already in that figure. #3925's AVX2 wiring is separate, and on top of this
front no whole call shows it, so it is left out. `records` and `random` run the same instructions with and without the front.

The loop now runs under Miri, which section 6 lists as not done. `bench-front-ranks-adopt-i9` was registered to decide the default (its result is in section 10); its rule is in
[adopt/README.md](../../research/composition-probes/program-retained-ranks/adopt/README.md), frozen before its data.

## 10. The second i9 run: ACCEPT (25 December)

`bench-front-ranks-adopt-i9` at `21115bc3`, i9-10900K, whole process, 12 paired rounds, against the same source without the front:

| input | 10 threads | 20 threads |
|---|---|---|
| Wikidata x4 | 0.961 [0.949, 0.973] | 0.960 [0.952, 0.969] |
| 3,532 distinct blocks | 0.953 [0.948, 0.959] | 0.944 [0.935, 0.953] |
| Wikidata x1 in 100 kB blocks | 0.802 [0.784, 0.821] | not run |
| `text` | 0.997 [0.966, 1.028] | 1.038 [0.998, 1.080] |
| `random` | 1.022 [0.996, 1.048] | not run |

`text` at 20 threads and `random` are not resolved, and `records` is 2.6% slower in the branch-aligned build, which the rule does not let
decide. The full table and the missed predictions are in the [readback](../../frontier/deltas/2026-12-25-front-ranks-adopt-readback.md).

**The losses in CI's bench.** CI has at most 4 threads and never runs the front. On an EPYC 9V45 it had `random` at 2 threads 7.4% and 6.5% slower
at two heads, and at the second also Wikidata 3.3% [0.2, 6.5] and `text` 4.0% [0.6, 7.5]. An EPYC 9V74 and, at the head with master merged, an
EPYC 7763 did not show them. Sixteen placement jobs never drew a 9V45. Section 11 has what it was.

## 11. The front slowed decoders that never use it (25 December)

A third CI bench of this source on an EPYC 9V45 had `random` 7.5% [4.3, 10.7] slower at 2 threads. Three in a row is no accident of one build, so the
two builds were compared function by function. The front kept its queues, totals and tables in `runs::Runs`, and every decoder's scratch holds a `Runs`. That
struct had grown from 1,112 to 5,344 bytes and the scratch from 6,096 to 10,328. The per-symbol count table had moved, and the streaming workers had
compiled to other code: 84 functions differed from master's, though the four hottest did not.

`85303eb5` keeps all of it in the one decoder that uses it. Then 22 functions differ, none on the streaming route `random` takes. The front's own loop is
the same instructions, but for memory offsets and padding. A test with its rule committed first timed the three builds side by side on two EPYC 9V45 runners:

| | before, over master | after, over master |
|---|---|---|
| `random`, 2 threads | 1.028 [1.020, 1.035] | 0.994 [0.987, 1.001] |
| `random`, 1 | 1.036 [1.032, 1.041] | 1.001 [0.997, 1.006] |
| `records`, 2 | 1.022 [1.014, 1.030] | 0.996 [0.988, 1.003] |
| `records`, 1 | 1.020 [1.016, 1.025] | 1.004 [0.998, 1.010] |

**What is not known.** The loss before was 2.8% there and 6.5% to 7.5% in CI's bench. Nothing explains the difference, and CI's bench has not run the merged source
on that CPU. Nor is it known whether the scratch's layout or the workers' code cost the time. Rule, harness and every round:
`research/composition-probes/program-retained-ranks/own-scratch/` on the branch `research/random-placement-zen5`, at `842b6057`.

**What to take from it.** "The hot functions are identical and no instruction is added" had been read as "so it must be placement, by chance". A struct that
every route shares had changed, and a count of instructions cannot see that. Compare the sizes of shared types as well.
