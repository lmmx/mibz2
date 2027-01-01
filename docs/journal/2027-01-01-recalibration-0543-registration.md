# 0.5.43 §5c worker-count sweep, registered before data

Claim `release-0-5-43`. Candidate: the merge of #4233 (the chunk-indexed streaming reader) to master, whose `src/` is that of `3eaa17ed17aa89d7811fdbe40ef11064ca636e23`. Base v0.5.42 (`139e39d32f452fc86df4fcc0b93f2b9b2301da32`). If #4233 does not merge from its i9 result, this sweep does not run. The same recipe was first written for StreamPool v2 (#4228, closed unmerged when that candidate lost) and has never run. This registration merges first, so that it is reviewed and checked before the candidate exists.

`bench/release_inputs.py` classes `src/` as worker-cost inputs and #4233 changes it, so 0.5.42's sweep at `159cae38` does not carry over.

## Run

`bench-recalibrate-0543`: `bench-recalibrate-0537-r3` with one change. Its design, references, families, rounds, settle, input check and rule are those of `2026-12-25-recalibration-0537-r3-registration.md` and `2026-12-27-recalibration-0539-registration.md`. #4233 leaves every trim in `src/parallel.rs` as it was, so the references are still the shipped trims (`tests/recalibrate_arms.rs`).

**The change: the dispatch family's forced stream path.** That family times the in-memory reader's shipped dispatch (`mibz2-inmem`) against its forced stream path, which was `mibz2-mem`, `BzReader::parallel` over the same bytes. After #4233 `BzReader::parallel` takes the chunk-indexed reader there, so `mibz2-mem` would compare the pool with that reader, and a faster reader would be reported as a worker-count adoption. The candidate is now `mibz2-mem-stream`: `BzReader::parallel_with` at `parallel`'s own window, which is the body `parallel` had before #4233. Its cells (10, 12, 16 and 20 unpinned threads), reference, corpora, rounds, Holm family and guards are unchanged.

An explicit `mibz2-occ-N-S` arm was refused for this. Those arms do not read the file into memory first, which took about a tenth of `mibz2-mem`'s wall time in 0.5.42's sweep, so they would favour the stream path.

The signal names a master commit that carries this registration and whose `src/`, `Cargo.toml` and `Cargo.lock` are the candidate's; the holder checks that before signalling. One attempt. An adoption or a VOID family stops the release; it is recorded, not re-run.

## What it does and does not cover

- **It covers the stream decoder's trims.** On the i9, from 4 threads, `BzReader::parallel` no longer uses them. They serve `StreamDecoder::new` and `BzReader::parallel_with`, which are public, and `BzReader::parallel` wherever the chunk-indexed reader is not admitted.
- **It does not sweep the chunk-indexed reader's worker count,** which is the smaller of the threads asked and the physical cores, less the caller, and has no trim.
- **It does not compare the chunk-indexed reader with the stream decoder it replaces.** The §3.5 preflight does, at every count, since 0.5.42's `BzReader::parallel` is that decoder at these trims. #4233's own i9 run does at 10 threads.

## Prediction, recorded before the data

A judgement from the earlier sweeps, not the contention model's output.

- Nothing adopts, and every count keeps its reference.
- 4/16 at 6 pinned threads stays 4% to 7% faster on Wikidata x4 and is refused on text. It adopted in one earlier sweep, so this is the likeliest stop.
- In the dispatch family the stream path stays 8% to 18% slower on Wikidata x4 and faster on text.
