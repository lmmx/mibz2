# Single-thread decode: the fused settle, and what was hiding it

Account: [journal entry](../../../docs/journal/2026-12-22-output-memory-is-the-lever.md).
[PLAN.md](PLAN.md) holds the first frozen rule and four addenda, each written before its timing.
VM results only (4-vCPU Xeon, one pinned core). The repository's `src/` is not edited.

| file | what it is |
|---|---|
| `build.sh OUT`, `overlay.py` | build the shipped crate plus a run-time switch for the fused path |
| `probe.rs`, `reader.rs` | exactness, mutants and timing for `decode`; the same for `BzReader` |
| `diag/` | the instrumented overlay (`lib.patch` applies to the built overlay's `src/lib.rs`) that adds the memory arms |
| `factorial.py` | rotated one-process-an-arm runner |
| `results/time.txt` | registered result: STOP |
| `results/diagnosis.txt`, `provisioning.txt`, `factorial.txt` | exploratory: where the time is, and the arms combined |
| `results/reader.txt`, `reader-swap.txt` | the sequential reader, copying and swapping |
| `results/exact.txt`, `mutants*.txt`, `lib-tests.txt` | checks |

`lib.patch` was taken before the swap was added to `overlay.py`; apply it to the overlay from commit
`a6bff4288b`. The `reuse` arm sets `MALLOC_MMAP_MAX_=0` and `MALLOC_TRIM_THRESHOLD_=4294967296`, so
glibc keeps freed memory. It stands in for a caller-owned buffer; it is not one.
