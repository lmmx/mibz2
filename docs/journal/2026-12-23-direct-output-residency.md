# What finished output does to the next block, and a constructor `decode_parallel` never ran

23 December 2026. Investigation `decoder-composition--direct-output-residency`, on v0.5.35's direct route
(`decode_parallel`, fresh output every call). No `src/` change and no i9 timing: VM timings, a cache
replay, and a registered i9 recipe. Predictions were committed before the results they judge
([PREDICTIONS.md](../../research/composition-probes/direct-output-residency/PREDICTIONS.md)).

## Result

1. **`decode_parallel` skips retained ranks, the main gain 0.5.35 shipped on its other routes, and it need
   not.** The deferred tour wants run-length metadata, so the constructor is switched off on all 233 Open
   blocks. It lacked one item of that metadata: how many retained rows come before each letter's bucket.
   The strip list gives it in one pass. With it, bytes and metadata are identical on 233 Wikidata and 927
   distinct blocks. On this VM at four workers it gains on Wikidata x4, 0.981 [0.969, 0.993], and is
   not resolved on distinct blocks, 0.995 [0.980, 1.009]. The rule asked for both, so **no production PR
   before the i9 result.** It is an arm of the registered recipe.
2. **95% of the lines a block brings into a worker's own buffers are written before they are read.** Their
   old contents are dead. In a ten-worker replay on the i9's cache shape, a block still fetches about
   16,400 of them from DRAM, and writes as many dead ones back.
3. **Flushing finished output removes 57% of that and costs too much.** STOP. **Passing one buffer from
   stage to stage removes 38%, or 56% with the word tape moved too, and has no per-line cost.** This VM
   cannot judge it, because its L3 is 260 MB. Goes to the i9 in the same recipe.

## 1. Where the question came from

The i9 stage counters (v0.5.33) hold a cost no ledger had priced. MTF, Pass 1, induction, wiring and the
chase never touch the output. On the direct route they cost 34, 74, 116, 164 and 108 M cycles more than on
the streaming route, 495 M of 7,248 M (6.8%), with nearly the same instructions. Wiring is the clearest:
+69% cycles, IPC 1.55 to 1.02.

One account: each block's output is written, checksummed and never read again, but the shared 20 MB L3
does not know that. Ten workers hold about 1.4 MB each and write 0.9 MB of output a block. That is about
23 MB between two uses of the same buffer line, just more than the cache.

## 2. The replay

One worker's real accesses (Valgrind's Lackey on v0.5.35's `try_decode_into`), merged to 64-byte lines, ten
workers on private 32 KiB and 256 KiB caches and one inclusive 20 MiB L3, LRU, no prefetch. Four Wikidata
windows shared between the ten workers. Lines a block:

| | non-output lines from DRAM | written to DRAM |
|---|--:|--:|
| shipped | 16,439 | 30,361 |
| finished output leaves the caches after its tile | 7,134 | 21,453 |
| output never cached (ceiling) | 5,480 | 5,748, output excluded |
| shipped, L3 victim at random | 19,543 | 31,242 |
| retired, L3 victim at random | 9,998 | 23,612 |

Half the tiles retired gives about half the saving. P1 (at least 4,000) held. P2 (at least 60% removed)
missed at 57%. The i9's real replacement policy is neither of these two, and the replay has no prefetcher.

## 3. `clflushopt`: STOP

Flushing each 32 KiB tile after its CRC is exact and costs 1.065 [1.035, 1.097] of the call on this VM,
about 8 ns or 17 to 22 cycles a line. P3 said at most 4%. Charging all of the counters' 495 M cycles to
the replay's fills prices a fill at 32 cycles, so a flushed line, which prevents 0.65 of a fill, saves
about 21. The frozen rule stops a mechanism that costs more than half of what it can save.

## 4. The lines are dead

For one window, a block touches 23,326 of its worker's own lines (1,458 KiB), and 22,106 of them are
stored to first. Each buffer is live for a short part of the block:

| buffer | lines | live, as a share of the block's accesses |
|---|--:|---|
| Huffman symbols | 1,427 | 0.00 to 0.18 |
| run records | 1,788 | 0.10 to 0.33 |
| rank queues and word tape | 5,460 | 0.19 to 0.61 |
| strips, arena, then links | 5,791 | 0.19 to 0.79 |
| tour tape | 3,673 | 0.68 to 1.00 |

So one allocation can be symbols, then records, then queues and word tape, then the tour. Ten copies of
that window, replayed with the buffers laid over each other:

| | from DRAM | written |
|---|--:|--:|
| shipped | 13,940 | 27,990 |
| O1: tour over the dead queues | 13,073 | 26,878 |
| O2: also symbols | 11,611 | 25,414 |
| O3: also records | 8,707 | 22,539 |
| O4: also the word tape, in the links' unused top | 6,088 | 19,925 |

With random replacement: 17,263 shipped, 14,242 for O3, 12,051 for O4.

O1 to O3 are built as switches on a scratch copy and are exact on both corpora and 1,500 damaged inputs.
Here, beside arm R, no depth is resolved from arm R alone. O3 is a pricing prototype: it lends raw memory to
the record writer, and plans a refused block twice. O4 is not built, because a block with few retained rows
has no spare room above its arena.

## 5. Arm R: the constructor and the tour are not alternatives

Release 0.5.35 found the two exclusive and tried retained ranks *instead of* the tour on this route. It
lost about 5%, so the tour stayed and retained ranks were left off. The choice was unnecessary. The seal
collects every other field for both constructions. For `first[b]`, the first row of letter `b`,

`ret_start[b] = min(first[b], from) - (strip rows before it)`

where `from` is the start of the strip holding `first[b]`, if one does, and `min` drops out otherwise. The two-order construction gets
this while laying out gaps. The retained one works in retained coordinates and never needed it. The added
cost is one pass over about 3,240 strips and 257 stores.

| against shipped | pairs | call time |
|---|--:|---|
| Wikidata x1, one pinned worker | 100 | 0.972 [0.953, 0.992] |
| the same, a second run | 54 | 0.977 [0.955, 0.999] |
| Wikidata x4, four workers, two first runs | 60, 41 | 0.985 [0.965, 1.006], 0.978 [0.949, 1.009] |
| distinct blocks, four workers, two first runs | 60, 28 | 0.989 [0.965, 1.014], 0.989 [0.956, 1.023] |
| **Wikidata x4, the extension that decides** | 240 | **0.981 [0.969, 0.993]** |
| **distinct blocks, the extension that decides** | 160 | **0.995 [0.980, 1.009]** |

The first four-worker runs could not resolve 2%, so one extension was declared, with its size and rule,
and judged on its own rows. Distinct blocks have about 1.7 times the retained rows, so construction is
probably a smaller share of their call; that was not measured. The change as it would go to production, in safe Rust with its tests, is
[arm-r.patch](../../research/composition-probes/direct-output-residency/arm-r.patch). It makes `decode_parallel`
build 233 of 233 Open blocks with retained ranks at the i9's simulated cell and passes the library's tests.

## 6. Also considered, and not built

- **No links array: chase the rank queues.** The queues already hold every link's target in 2 bytes, so
  wiring and a 456 KB array could go. Each hop then needs the band of its target row: a bit-vector rank and
  a band record, about 9 more micro-operations and three more dependent loads. That gives back in the chase
  what the smaller array saves. Wiring is about 3.2 ms of wall. Paper estimate at best 1 to 2%. Not built.
- **Find block starts from the previous block's end** instead of scanning every compressed byte. The scan is
  1.6% of direct cycles at v0.5.33, before its AVX2 kernel. Under 1% now. Not built.
- **Learn output lengths before the chase** so placement resolves sooner. Already so: `edited_length` reads
  only the links' order, and #3612's early publication showed no gain.

## 7. Next

`bench-output-residency-i9` ([registration](../../research/composition-probes/direct-output-residency/i9/README.md)):
arms 0, R, R+O1, R+O2, R+O3 in one binary, ten workers, both corpora and three guards, with L3-miss
counters. It needs an independent exact-head review, then a queue row. If R is a GAIN there, apply
`arm-r.patch` and take it through production acceptance. If an O depth advances, it needs a production
form first: the prototype's lent memory cannot ship.

**Not shown:** any i9 time; the i9's real L3 policy; whether 6.8% is mostly this effect, since the v0.5.33
counters do not separate it from fault handling or memory bandwidth; peak memory for the overlays, which
the recipe records.
