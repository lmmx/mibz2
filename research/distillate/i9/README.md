# bench-distillate-i9: the projectors' one i9 run

*Claim `cache-distillate`. Owner direction, 18 December 2026: test the cache-distillate tool
(#3659) on the i9-10900K. Research only: no `src/` changes, no production gates. The claim's
stop test allows one i9 counter run; this is it.*

**Predictions frozen at `05c92d654d8bd472ce98c12718a3ab139e3db670`**, committed and pushed before
this recipe existed and before any i9 data ([predictions/](predictions/)). Nothing in them was
fitted on the i9.

```sh
just submit bench-distillate-i9      # about 12 minutes; one tarball back
```

One recipe, three measurements, each in two builds of every binary: **`default`** (no
`RUSTFLAGS`) and **`jcc32`** (`-C llvm-args=-x86-branches-within-32B-boundaries`, the 32-byte
branch alignment the other i9 recipes use as their alignment control). Every output file names
its build. Corpus: `corpora/wikidata.bz2` (SHA-256 `82f65ace…`), built from its windows (the
`bench-data` branch) if absent, as `share-nothing` does; the recipe voids if it cannot be had.
Counters: the recipe voids unless `kernel.perf_event_paranoid` ≤ 1 and every core event counts
(measurement 1 is the pre-registered one, so there is no partial run without it).
Cores: the first CPU of each of the first ten cores (`bench/counters.py spread`), no
hyperthreads.

## 1. LLC misses per output byte: what step 5 projected

Open's whole worker decode (front end, construction, walk, RLE1, CRC) with one `Scratch` reused
from decode to decode, warm, as step 5's traces were: [`recorder/open_load.rs`](../recorder/open_load.rs)
built unchanged at v0.5.9 (`22afc64d`) and v0.5.10 (`15c01420`) with the workers' kernel
(`OpenCells`). `n` copies, worker `i` pinned to core `i` and decoding block `[81, 83, 85, 87,
89, 91, 93][i]` (step5.py's blocks) again and again for 3 s, all starting at one instant;
`n` = 1 (each block alone, 1 s), 6 and 7. Each worker's `perf stat` counts
`LONGEST_LAT_CACHE.MISS`, `.REFERENCE`, `MEM_LOAD_RETIRED.L3_MISS`, cycles and instructions; the
same cell run for 0 s (setup only) is subtracted, and counts are divided by the decodes. Three
repetitions, tag order alternating. Memory-controller reads (`uncore_imc/data_reads`) are added
if this user may count whole-machine events (`perf stat -a`); otherwise recorded as unavailable.

**Frozen predictions** (step 5, `ef1670ce`; reproduced from fresh traces in
[predictions/m1.tsv](predictions/m1.tsv)), DRAM line fills per worker and decode, every block
about 900,000 bytes out:

| | 1 worker | 6 workers | 7 workers |
|---|--:|--:|--:|
| v0.5.9 | 0 | 31,635 (35.1 a KB) | 44,585 (49.5 a KB) |
| v0.5.10 | 0 | 8,128 (9.0 a KB) | 16,308 (18.1 a KB) |

Also frozen there and scored as secondary: DRAM-served load instructions (2,240 / 3,329 and 897 /
1,887, against `MEM_LOAD_RETIRED.L3_MISS`) and the decode time `max(t_mem, t_ins)` (718.7 /
1,030.1 / 1,202.2 µs at v0.5.9, 757.8 / 753.8 / 779.3 µs at v0.5.10, for 1 / 6 / 7 workers;
the 1-worker figure is block 81's).

**Rule, frozen here.** The hardware analogue of a DRAM fill is an LLC miss (demand, RFO and
prefetch); a lone worker has some (prefetches, page walks) that the model has not. So the
scored quantity is the **spill**: a worker's LLC misses a decode at `n` workers less the same
block's alone, mean over the workers, median over the repetitions. Per (tag, `n` = 6 or 7):
spill/prediction below 0.5 is **"LRU over-spills"** (the i9's L3 retains more than true LRU,
step 5's point 2), 0.5–2 **"level confirmed"**, above 2 **"under-predicts"**. Shape, each
true or false: v0.5.9 spills more than v0.5.10 at 6 and at 7; 7 workers spill more than 6 for
each tag; the v0.5.9/v0.5.10 spill ratio within a factor 2 of the predicted 3.89 (6 workers)
and 2.73 (7). The 1-worker prediction (0) is reported as the lone worker's LLC misses a decode
and a KB, not scored as a ratio. The `default` build is primary; `jcc32` is the alignment
check, and a verdict that differs between them is reported as alignment-sensitive.

## 2. L3 latency against busy cores: the missing input

`distillate probe 128,1024,2048,4096,65536 5` on core 0 (the clock by dependent adds, then
minimum and median load-to-use latency of a random pointer chase at 128 KiB, 1, 2, 4 and
64 MiB) while `k` − 1 other cores each run `distillate load 1536`: eight independent chases
through a private 1.5 MiB buffer, the walk's eight lanes of dependent loads, sized to miss the
256 KiB L2 and hit the L3. `k` = 1, 2, 4, 6, 8, 10; the busy cores stop when the probe ends
(each also reports its own ns a load). No prediction: this is the curve the next projector
takes as a load-dependent L3 latency. At 2 MiB with 4 KiB pages about an eighth of the chase still
hits L2 and most loads miss the L1 DTLB, so the absolute figure is not a pure L3 latency. Decided
before the data: the projector takes the **ratio** to `k` = 1 of the 2 MiB median (ns), applied to
its own L3 latency (65 cycles, 13.3 ns at 4.9 GHz), and the 64 MiB ratio applied to its DRAM
80 ns, both read at the number of busy cores (`--l3-ns`, `--dram-ns`); the cycles ratio, which
also carries the turbo clock's fall with load, is reported beside it.

## 3. The settled walk on the i9

The patched throwaway worktree of this commit ([recorder/patch.py](../recorder/patch.py); the
walk in `src/open/` is unchanged since `9a5bb2f5`, which step 4 timed on the VM) times
`try_walk_settle` on every Open block through `StreamDecoder::workers(n, 4n, OpenCells)`,
25 whole decodes, every output checked (SHA-256 `3f075e30…`), at `n` = 1 and 10, unpinned.

**Frozen prediction** ([predictions/walk.tsv](predictions/walk.tsv), step 4's method on the i9
model, 4.9 GHz): per block `max(t_mem, t_ins)`, warm; at 10 workers the Open blocks in groups of
ten share the model's L3. Mean over the 233 blocks: **325.8 µs at 1 worker, 351.6 µs at 10**
(t_ins 194.8 µs; no-overlap upper bound 520.5 and 546.4). Secondary, carrying one VM-fitted
number: + 46 µs, step 4's fixed per-byte miss at the i9's clock (372.2 and 398.0 µs).

**Rule, frozen here.** Per build and worker count, the minimum over the 25 decodes per block:
level = mean measured over mean predicted, within the 8.5% resolution or not; slope against
retained rows, measured over predicted, within 8.5% or not; the share of blocks inside the band
between prediction and upper bound; correlation; the 10-over-1 ratio, measured against the
predicted 1.079.

## Reading the bundle

`python3 research/distillate/i9/score.py RUN_DIR` (run by the recipe into `score.txt`; its
`OUTCOME` line is `outcome.txt`). The scored results go to
[../results/](../results/) and the distillate README; the measured latency curve goes into the
cache/latency projector as a load-dependent L3 latency.

**Scored, 18 December 2026** (run-20261218T105848Z): [`../results/i9-score.txt`](../results/i9-score.txt),
and the post-hoc reruns by [`posthoc.py`](posthoc.py) (`results/step5-posthoc-i9-*.tsv`,
`results/i9-posthoc-walk.tsv`, `results/i9-m1-cycles.tsv`). The reading is in the distillate
README, "The i9 run".
