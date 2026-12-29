# Correctness and retained storage after a refusal

These are untimed checks after the paid and streaming panels. None of the observations was used to revise them. See [the permutation argument](EXACT.md) and [reproduction commands](REPLAY.md#additional-correctness-checks).

## A real fallback followed by reuse

A capacity refusal in a synthetic column does not check that the full reader correctly re-enters the ordinary walk. [reuse.py](reuse.py) generates two valid level-nine streams from uniformly distributed bytes with a fixed seed. A repeats 179,990 bytes five times. B repeats 128,564 bytes seven times. The fivefold stream fits. The sevenfold stream reaches the same trusted Runs front and fails the compact geometry check. Repetitions of 11, 13, 16 and 31 in the initial search did not reach the eligible call. C consists of 99,992 alternating bytes below the minimum.

Use A B A C B A B A in a single decoder. The reader must deliver all 6,399,636 bytes. A exercises a successful construction and B the ordinary walk after refusal. There must be exactly four successes and three refusals. Check the ordered calls in the serial case, and the multiset with six and ten explicit workers. Each comparison runs stock, uninstrumented strip and the differential version. The reference is the original data independently checked by lbzip2. The [logged sizes and hashes](results/reuse.txt) cover all of these.

Corrupt the first block CRC of each stream while retaining later streams in turn, then truncate each stream in turn five bytes short of its end after valid predecessors. The 16 cases compare every public read, partial output, exact error including formatting, and retry or EOF through the serial and four-thread readers. Both uninstrumented processes wrote the same 100,810,136 bytes. The two streams are small enough for the original error harness's 30 MB guard. The earlier [150 damaged inputs](results/unclocked-checks.txt) exercise additional header, data, checksum, randomisation, truncation and trailing-input cases.

## Original test observations

A plain library test on the **unmodified** strip timing tree gave [328 passes, two failures and seven ignored](results/unadjusted-ledger.txt). Both failures were trace assertions. The release observer charges every non-Cells block as a backward table request. A successful compact run has zero ordinary link capacity and zero backward anchor capacity on a fresh worker. The old checker demanded at least 2,400,000 and 4,088 bytes respectively. The observed zeroes are correct. This prototype cannot be applied unmodified as a production change.

[tracing.py](tracing.py) builds a separate disposable test copy. It observes the actual successful route, includes the forward vectors in buffer observations, bounds their capacity, rejects a forged capacity, and retains previous table needs across route changes. It verifies a first forward hit does not allocate an ordinary table. The same histories run through scalar and detected kernels. The 600,000 to 800,000 case requires the exact 800,000-byte reservation on the forward route. The old greater-than-900,000 growth witness remains on the cooperative path. The 99,992 to 100,000 SIMD ordinary table growth assertion remains unchanged. The test observer is a diagnostic. A port must also update any reporting and modelling consumers and pass the ordinary production checks without such an overlay.

The observer copy passed [all five focused checks and all 330 active library tests](results/ledger.txt), with seven ignored by default. The ignored Wikidata ×4 route witness then passed separately with the actual corpus. It exercises an existing public planner and the deferred-tour bypass. It is separate from the raw timing-tree failure record.

## Public callers and mutation tests

The original strip overlay, **without any test observer changes**, passed [30 integration tests](results/public.txt). These exercise decode (14), in-place reuse (7), lazy workers (1), public reads (7) and a panicking input source (1). They include crafted permutations with valid CRCs, truncated, corrupted and randomised streams, sticky error handling, prepopulated buffers, arbitrary chunking and early termination. The release build produces an unused-method warning on the capacity accessor, which only instrumented variants need.

The existing [fuzzer](results/fuzz.txt) found zero unexpected failures in 18,014 classic, 481 read-API and 249 pipeline cases. A single classic case was decoded by libbzip2 and refused as Randomised, the library's documented exclusion. Counts are the work completed within each 90-second window. These tests provide broad coverage of the decoder and do not imply that every generated case exercised this path.

## Storage counterexample

The [instrumented single worker](retained.rs) checks the same eight blocks with a fresh Segmented instance, real scanner and detected kernels. It validates the allocation history and exact output after each block. [Vector capacities](results/retained.txt) are in bytes. Before any refusal, the first A needs 2,380,158 bytes for the forward workspace, zero for TT and 915,310 for segment data. B leaves the entire forward allocation in place and retains 3,599,824 bytes of TT. That makes **5,979,982 bytes of link storage on this one worker**, plus 3,041,236 for segment data and 899,950 for the intermediate column. Both link allocations and those segment capacities remain through the last successful A.

The inclusive workspace reduction claimed for the original inputs counts the TT those inputs actually retained. This mixed example demonstrates why the percentage cannot be applied to other streams by multiplying by the hit rate. The 2,380,158 bytes here are an additional 2.27 MiB per affected worker alongside the ordinary allocation. Ten workers with this same history could keep 22.70 MiB of extra forward buffers alone. This is a capacity extrapolation, not measured process RSS. The production comparison must include a heterogeneous stream, output against the same references and absolute memory costs. Do not assume that freeing and rebuilding an arena on every switch would be free.
