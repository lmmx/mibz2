# The whole-block pool on shared cores only, with text given back after 4 KiB

27 December 2026. `bench-stream-placement-i9` returned `PARTIAL all` with the contract `VALID FAIL` (`frontier/deltas/2026-12-25-stream-placement-readback.md`). On shared cores every count passed. The contract failed on one text file of 16 MB, 4.6% slower at 8 and 10 threads,
a fixed cost of about 0.9 ms. That verdict stands. Louis asked on 27 December for the loss to be repaired and a new reviewed test registered, and for no repeated attempts to chase a pass.

## What is new

1. **Text goes back after 4 KiB.** Whether the pool suits an input is judged from its first 4 KiB, but the feeder read 1 MiB before judging. Text then waited for that read, and its bytes were copied twice. The feeder now reads the 4 KiB alone, judges, and only then reads on.
   Today's decoder is also started before the verdict instead of after it. An input that suits the pool drops it unused.
2. **Shared cores only.** One CPU a core, where 8 threads failed, keeps the stream decoder, as the last registration's outcome requires. That is release scaling's placement up to 10 threads, so **no gain there is expected at 1 to 10 threads**.
3. **A pause after a whole chunk is not the end.** `Par::new` asks once more when a source gives nothing just after a 4 MiB chunk was filled, as the pool's feeder does. Giving text back had moved where such a pause ended the input early. This applies to every parallel reader.

**What the repair rests on.** Stamps inside the process, on a 4-CPU VM, the contract's text file at 10 threads, 250 runs of each, medians: when today's decoder is handed its first input after the reader is made.

| build | first input |
|---|---|
| today's reader | 2.56 ms |
| the last i9 build | 3.46 ms (+0.90, as on the i9) |
| its decoder started early, 1 MiB read as before | 3.34 ms (+0.78) |
| 4 KiB read, decoder started late | 2.88 ms (+0.32) |
| **4 KiB read, decoder started early (this build)** | **2.65 ms (+0.09)** |

On Wikidata x1 (90 runs) all four take 102.3 to 102.7 ms in whole, against 114.2 for today's reader, but the early start delays the first block there from about 2.4 to 6.7 ms; today's reader gives it at 3.9.

**A correction.** The last readback said the late start of the threads was the cost, and the first read was not. That is wrong: it is mostly the first read. It rested on whole decodes timed on this VM, where one command timed against itself has since read 0.60 ms apart [0.16, 1.08] over 645 pairs, so those timings cannot tell such builds apart. No end-to-end timing of this build on text is claimed here; that is what the run is for.

**The base has moved.** Master now has #4027, whose front writes the ranks, so ratios are not comparable with earlier runs' and no gain is added to another's.

## Registration (`bench-stream-shared-i9`, about 95 minutes, expect=110m)

The builds and every input come first, and a wrong input or an uncounted event stops the run before anything is timed. Then:

1. **The contract.** `bench/release_preflight.py run`, unchanged, this commit against its merge base (`base.txt`), 12 rounds, its own judge.
2. **The other cells** (`i9.py`, decoding and counting with `placement/i9.py`): one decode a process under `perf stat`, arms alternated, a dropped warm-up, 2 s settle, every output compared first. `serial` is the stream decoder as planned, `api` is `BzReader::parallel`, in the same binary, all CPUs allowed.
   - At 8, 10, 12, 16 and 20 threads: Wikidata x1, x4 and distinct-1200; `text-x1`, `text-x8` and `mixed`. `pattern` and random at 8, 10 and 20; zeros at 10. At 10 a second build, with branches kept off 32-byte boundaries.
   - **`text-x1` is the contract's own text file** (its hash is checked against the contract's), the input the last build lost on. The contract times it at 8 and 10 only on pinned cores, where this change does nothing, so it is timed here on shared ones.
   - 12 rounds, 48 for `text-x1` and 24 for `text-x8`. A fixed cost shows on the short file; `text-x8` had 48 rounds last time and was level.

**Rule at a count.** Each of the three primaries has an upper bound of at most 0.95. No guard's ratio is above 1.05. Neither text input is slower beyond noise, unless the best primary's conservative gain is at least three times its loss. At 10 both builds must meet it.

**Outcome.** `ACCEPT` if every count passes, otherwise `REJECT`. #3923 merges on `ACCEPT` with the contract's judge passing.
- `REJECT`: this dispatch is given up. No other cut or repair of it is registered from this run.
- `ACCEPT` with the contract failing: it does not merge on the author's authority. The policy reserves such losses for Louis, who gets the cells, their milliseconds, and whether the change acts there.
- **Either way there is no second run.** That includes a contract failure that looks like noise.

**How often the contract fails by chance.** Resampling the last run's own residuals, with no text loss and that run's Wikidata gains, the judge refuses about one build in five, mostly at cells the change does not touch (its rule reads 16 primary cells at 95%). At 24 rounds the figure is the same, so 12 are kept.

**Reported, not judged:** CPU, peak RSS, the share of thread time with the core's other thread halted, and any decode 20 ms and 15% over its cell's median.

**Not covered.** Machines of 8 cores or more other than the i9 take the pool on shared cores without having been measured. The unused threads' cost is inside the primaries' figures, not timed apart, and the time to the first block is not measured.

**Predictions.** x1 0.80 at 8, 10 and 20, 0.81 at 12, 0.77 at 16 (each give or take 0.06); x4 0.76 to 0.83; distinct 0.77 to 0.84. `text-x1` 1.01 at every count (0.98 to 1.03); `text-x8` 1.01 (0.98 to 1.03). `mixed` 0.92 to 0.99.
The contract: x1 level at 1 to 10; 0.93 at 12, 0.88 at 16, 0.91 at 20 (each give or take 0.05); text 1.00 to 1.03 at 12, 16 and 20.
