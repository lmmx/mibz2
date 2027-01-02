# Sparse blocks on the open kernel, with the chunk-indexed streaming reader

A candidate for the parallel streaming reader, separate from #4233. `FORECAST.md` was frozen before this source was built or timed against 0.5.42, `RESULTS.md` holds the VM readings, and `i9/` with `bench/cooperative/bench-sparse-open-stream-i9.json` is its own registration. The i9 run of 2 January 2027 is a PASS: section 6 of `RESULTS.md` and `readback/`. The registered candidate is the revised one, `477c99dea`: its forecast is `FORECAST-2.md` and its readings are section 5 of `RESULTS.md`.

## Successor entry

- **Prior evidence.** #4233's reader read Wikidata in 0.853 of 0.5.42's time at 10 threads on the i9 (6.19 GB/s) and lost, because the generated pattern file took 1.094 [1.082, 1.105] and 34 MiB more (`frontier/deltas/2027-01-01-stream-critpath-readback.md`). That result stands. On a VM the pattern file's cost is memory traffic, from the 3.6 MB table `Segmented` writes for each of its blocks (`../stream-fallback-width/RESULTS.md`, #4241). The crossover note of 30 November 2026 had found the open kernel about 6x faster on such blocks, and one shape on which it was 3.6x slower.
- **Remaining defect.** The open kernel refuses every block with fewer than one run record in 64 rows, because of that shape. Repeated text therefore takes the route that writes most.
- **New mechanism, and what would refute it.** Admit such a block when it has at most 64 retained rows, at most 64 strips and an elimination within one step for 256 rows, counted beforehand on the strips' widths. It is refuted if the generated pattern file stays above 0.60 of 0.5.42's time at 10 threads, or if a file with no such block moves by more than 3% from #4233's measurement.
- **Expected exposed gain.** At 10 threads on the i9: the generated pattern file 0.15 to 0.40 and no more memory, Wikidata 0.83 to 0.88, `text` 0.83 to 0.86. The route by itself gives Wikidata and `text` nothing; their gain is the reader's. 8 GB/s is not expected.
- **Revision after review.** Files of many very small streams read up to 1.6x slower at 1 thread (the route) and 2.3x at 4 (the reader). The route now starts at 65,536 rows and the reader wakes workers less often behind tiny blocks. Both losses are gone on the VM.
- **Reassessment.** Started 12:37 UTC on 1 January 2027. At 60 minutes, 13:37: continue, because the VM keeps the Wikidata gain, removes the pattern loss and finds no slower file beyond noise. Exploration ends there. What remains is review and one registered i9 attempt, and a LOSS there ends this candidate.

Limits on how many blocks decode at once belong to the separate rescue of #4233. This candidate has none, so the two can be compared or combined.

## For the reviewer

- The commits to read, in order: `11f788146` is #4233's `src/` at `3eaa17ed1`, byte for byte. `69d30545f` adds the route: `src/open/sparse.rs`, `Cap::SPARSE` in `src/open.rs`, and a refusal in `src/runs/ranks.rs` so that the records are always there for the step count. `477c99dea` starts the route at 65,536 rows and changes when `src/stream_composed.rs` wakes waiting workers. The registration pins the last.
- The head's `src/` differs from the registered candidate's, in code the default build leaves out. Full CI showed that two research front ends, `mtf-fold` in `src/open.rs` and `split-flatq` in `src/runs/split16.rs`, would open a sparse block without its step budget. They now refuse such blocks. The rest of the difference is tests and comments. Built at the same path in the default layout, the two sources give `ab` binaries with identical `.text` and `.rodata`, so the registration keeps `477c99dea`. The binaries differ only in recorded line numbers and debug data.
- The head also carries `master` up to 0.5.43, which the i9 run did not time together with this candidate. Two changes to shipped source come with it. #4248 (`src/rle.rs`) changes how an output buffer grows, and its function is called from the sequential reader and from `src/parallel.rs`. #4258 (`src/pooled/par_fused.rs`, `src/open.rs`) gives the in-memory reader the joined front end at low thread counts. The merge conflicted in `src/open.rs` only where each side had added a function at the same place (`run_ranks_release` here, `run_ranks_with_words` there); both are kept whole. A sparse block read by #4258's front end is declined by `takes` in `src/joined/dense.rs` and reaches the sparse route through `decode_owned`. Section 7 of `RESULTS.md` has the checks of the combined source.
- No wake-up is needed for progress. The caller decodes an unclaimed head block itself, a claimed one belongs to a running thread, which wakes the caller when it publishes, and `halt` wakes every thread to exit.
- The route adds no unsafe code. Against 0.5.42 the reader moves one existing unsafe call in `src/joined/front.rs` (`self.dense.beside`) into a branch, with the same obligations. The open kernel's own unsafe code now runs on blocks it used to refuse, so its preconditions on those blocks belong in the B5 review.
- Two behaviours come from #4233's reader, not from the route. When the source itself fails, the bytes delivered before the error, and sometimes which error comes first, differ from 0.5.42. The reader asks its source for 512 KiB before its first byte, where 0.5.42 asks for 128 KiB.

## Files

- `paired.py`, `vm/`, `vm-2/`: the paired runner and every sample behind `RESULTS.md` sections 1 and 5, by code layout and thread count.
- `shapes_differential.py`: constructed repeats, whole and damaged, read by both builds.
- `vm-3/`: the combined source against 0.5.43. `readback/`: the i9 verdict.
- `slow-consumer/`: peak memory on long inputs and with a slow caller.
- `i9-long/`, `FORECAST-LONG.md`: a second registration, for time, CPU and memory on long files. Prepared, not queued: whether to run it is Louis's decision.
- `i9/`: arms, scorer and dry validation, from #4233's with its limits unchanged.
