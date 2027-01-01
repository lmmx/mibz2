# 0.5.43 §5c worker-count sweep, registered before data

Claim `release-0-5-43`. Candidate: the merge of #4233 (the chunk-indexed streaming reader) to master, whose `src/` is that of `3eaa17ed17aa89d7811fdbe40ef11064ca636e23`. Base v0.5.42 (`139e39d32f452fc86df4fcc0b93f2b9b2301da32`). If #4233 does not merge from its i9 result, this sweep does not run. The same recipe was first written for StreamPool v2 (#4228, closed unmerged when that candidate lost) and has never run. This registration is reviewed and checked before that result is known, and merges only if #4233 passes.

`bench/release_inputs.py` classes `src/` as worker-cost inputs and #4233 changes it, so 0.5.42's sweep at `159cae38` does not carry over.

## Run

`bench-recalibrate-0543`: `bench-recalibrate-0537-r3` with one arm changed and one recorded comparison added. Its design, references, families, rounds, settle, input check and rule are those of `2026-12-25-recalibration-0537-r3-registration.md` and `2026-12-27-recalibration-0539-registration.md`. #4233 leaves every trim in `src/parallel.rs` as it was, so the references are still the shipped trims (`tests/recalibrate_arms.rs`).

**The change: the dispatch family's forced stream path.** That family times the in-memory reader's shipped dispatch (`mibz2-inmem`) against its forced stream path, which was `mibz2-mem`, `BzReader::parallel` over the same bytes. After #4233 `BzReader::parallel` takes the chunk-indexed reader there, so `mibz2-mem` no longer times the stream decoder whose trims this sweep re-measures. The candidate is now `mibz2-mem-stream`: `BzReader::parallel_with` at `parallel`'s own window, which is the body `parallel` had before #4233. Its cells (10, 12, 16 and 20 unpinned threads), reference, corpora, rounds, Holm family and guards are unchanged.

**The addition: the in-memory reader's choice.** Where the pool is not chosen, `parallel_in_memory` calls `BzReader::parallel`, so after #4233 the pool's alternative is the chunk-indexed reader and not the stream decoder. RELEASING section 5c.2 asks for that alternative in this sweep. `mibz2-mem` is therefore timed against `mibz2-inmem` as well, at the same four counts, with the same files, rounds, settle and scorer, in a run of its own after the dispatch family, which stays as its parent's. Its reading is `reader-choice.txt`.

**What a win there does, fixed before the data.** If the scorer adopts `mibz2-mem` at any count, or the comparison is VOID, the release continues. The reading is recorded in the release's delta, and an adoption opens the investigation `decoder-composition--in-memory-reader-choice`, to move that count's dispatch under its own review and i9 run. It does not stop the release because:

- section 3.4 stops a release from shipping a changed kernel on worker counts that could make it slower than the last one. 0.5.43 leaves the pool's dispatch, worker count and `src/pooled` as they are in 0.5.42, so a win for the chunk-indexed reader is a gain not yet taken by in-memory callers and not a loss to them;
- changing the dispatch is an adoption in its own right, and its code would need the qualification this candidate has already had;
- what would be a loss to in-memory callers, the pool becoming slower than the stream decoder they could be given instead, is still judged by the dispatch family, and an adoption there still stops the release.

An explicit `mibz2-occ-N-S` arm was refused for this. Those arms do not read the file into memory first, which took about a tenth of `mibz2-mem`'s wall time in 0.5.42's sweep, so they would favour the stream path.

The signal names a master commit that carries this registration and whose `src/`, `Cargo.toml` and `Cargo.lock` are the candidate's; the holder checks that before signalling. That commit must contain #4233: the recipe builds its own HEAD, and an earlier one would spend the attempt on 0.5.42's decoder. One attempt. An adoption or a VOID in the pinned, unpinned or dispatch family stops the release; it is recorded, not re-run.

The recipe keeps its parent's DRAM diagnostic, which decides nothing. It is not expected to produce a reading: `bench/counters.py` has no `imc` event set.

## What it does and does not cover

- **It covers the stream decoder's trims.** On the i9, from 4 threads, `BzReader::parallel` no longer uses them. They serve `StreamDecoder::new` and `BzReader::parallel_with`, which are public, and `BzReader::parallel` wherever the chunk-indexed reader is not admitted.
- **It does not sweep the chunk-indexed reader's worker count,** which is the smaller of the threads asked and the physical cores, less the caller, and has no trim.
- **It records, and does not act on, the in-memory reader's choice** between the pool and the chunk-indexed reader, at 10 to 20 unpinned threads only. The pool's other cells (pinned one thread a core, and 2, 3, 8 and 9 unpinned threads) are not compared.
- **It does not time the pool against 0.5.42's pool.** #4233 reshapes `joined::Front::read`, which the pool calls. Its whole-output control on a 4-CPU VM read 0.98 to 1.00.
- **It does not compare the chunk-indexed reader with the stream decoder it replaces.** The §3.5 preflight does, at every count, since 0.5.42's `BzReader::parallel` is that decoder at these trims. #4233's own i9 run does at 10 threads.

## Prediction, recorded before the data

A judgement from the earlier sweeps, not the contention model's output.

- Nothing adopts, and every count keeps its reference.
- 4/16 at 6 pinned threads stays 4% to 7% faster on Wikidata x4 and is refused on text. It adopted in one earlier sweep, so this is the likeliest stop.
- In the dispatch family the stream path stays 8% to 18% slower on Wikidata x4 and faster on text.
- In the reader choice the chunk-indexed reader is 10% to 20% faster than the pool on Wikidata x4 at 10 threads, from #4233's forecast and 0.5.42's sweep (the reviewer's estimate), so a win is likely.
