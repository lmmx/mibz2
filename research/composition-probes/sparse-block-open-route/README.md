# Sparse blocks on the open kernel, with the chunk-indexed streaming reader

A candidate for the parallel streaming reader, separate from #4233. `FORECAST.md` was frozen before this source was built or timed against 0.5.42, `RESULTS.md` holds the VM readings, and `i9/` with `bench/cooperative/bench-sparse-open-stream-i9.json` is its own registration. There is no i9 result.

## Successor entry

- **Prior evidence.** #4233's reader read Wikidata in 0.853 of 0.5.42's time at 10 threads on the i9 (6.19 GB/s) and lost, because the generated pattern file took 1.094 [1.082, 1.105] and 34 MiB more (`frontier/deltas/2027-01-01-stream-critpath-readback.md`). That result stands. On a VM the pattern file's cost is memory traffic, from the 3.6 MB table `Segmented` writes for each of its blocks (`../stream-fallback-width/RESULTS.md`, #4241). The crossover note of 30 November 2026 had found the open kernel about 6x faster on such blocks, and one shape on which it was 3.6x slower.
- **Remaining defect.** The open kernel refuses every block with fewer than one run record in 64 rows, because of that shape. Repeated text therefore takes the route that writes most.
- **New mechanism, and what would refute it.** Admit such a block when it has at most 64 retained rows, at most 64 strips and an elimination within one step for 256 rows, counted beforehand on the strips' widths. It is refuted if the generated pattern file stays above 0.60 of 0.5.42's time at 10 threads, or if a file with no such block moves by more than 3% from #4233's measurement.
- **Expected exposed gain.** At 10 threads on the i9: the generated pattern file 0.15 to 0.40 and no more memory, Wikidata 0.83 to 0.88, `text` 0.83 to 0.86. The route by itself gives Wikidata and `text` nothing; their gain is the reader's. 8 GB/s is not expected.
- **Reassessment.** Started 12:37 UTC on 1 January 2027. At 60 minutes, 13:37: continue, because the VM keeps the Wikidata gain, removes the pattern loss and finds no slower file beyond noise. Exploration ends there. What remains is review and one registered i9 attempt, and a LOSS there ends this candidate.

Limits on how many blocks decode at once belong to the separate rescue of #4233. This candidate has none, so the two can be compared or combined.

## For the reviewer

- The commit before the route is #4233's `src/` at `3eaa17ed1`, byte for byte. The route is the commit after it, which the registration pins: `src/open/sparse.rs`, `Cap::SPARSE` in `src/open.rs`, and a refusal in `src/runs/ranks.rs` so that the records are always there for the step count.
- The route adds no unsafe code. Against 0.5.42 the reader moves one existing unsafe call in `src/joined/front.rs` (`self.dense.beside`) into a branch, with the same obligations. The open kernel's own unsafe code now runs on blocks it used to refuse, so its preconditions on those blocks belong in the B5 review.
- Two behaviours come from #4233's reader, not from the route. When the source itself fails, the bytes delivered before the error, and sometimes which error comes first, differ from 0.5.42. The reader asks its source for 512 KiB before its first byte, where 0.5.42 asks for 128 KiB.

## Files

- `paired.py`, `vm/`: the paired runner and every sample behind `RESULTS.md` section 1, by code layout and thread count.
- `shapes_differential.py`: constructed repeats, whole and damaged, read by both builds.
- `i9/`: arms, scorer and dry validation, from #4233's with its limits unchanged.
