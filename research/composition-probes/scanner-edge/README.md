# Scanner endpoints

[Question, controls and frozen verdict](PLAN.md) in [#3142](https://github.com/lmmx/mibz2/pull/3142). One standing C5 diagnostic. All real entropy and output work present. Two deliberately unmerged research branches.

| Role | Exact revision |
|---|---|
| Baseline before registration | `b435dc1318b85dd73c918449de6e5ad2bd604175` |
| Registration, same decoder | `d05799cdabbe76dd675bf5ad83ecab412894e569` |
| OLD End [#3143](https://github.com/lmmx/mibz2/pull/3143) | `cc9e9a9817d6ba4f26a9e2b1df105acff6182a8b` |
| NEW Inner [#3144](https://github.com/lmmx/mibz2/pull/3144) | `97c58e60f937e3482dc850f24a7a1c2a7d9f3674` |

The [only change between policies](https://github.com/lmmx/mibz2/compare/cc9e9a9817d6ba4f26a9e2b1df105acff6182a8b...97c58e60f937e3482dc850f24a7a1c2a7d9f3674) is one Boolean. Each research manifest enables `scan-oracle`. With no external caller of the optional controls and the unchanged release driver, mode is Scan. No records, replay, measurement code or special benchmark switches. Both have the same feature dispatch, one count per block, a synchronized selector on entry, read of the current thread's mask, pin and readback. Every cost is paid. Neither the extra hooks nor the restrictions are on master.

Only Linux on the real OS uses the new selection. The scanner runs in its own thread, issues no child threads and releases its selector lock before issuing any work. Select within the inherited list, call the [existing safe placement interface](../../../src/scan_oracle.rs), then clear the process-wide choice for the next scanner. The kernel affinity remains on this thread until exit. Unable to select or verify a CPU, it reports an ordered internal error at the first issue. No worker, sampler, reader or spinner is pinned by a lab change. No edits to the unsafe implementation. Unrelated callers mutating the research controls concurrently are outside this experiment.

## Check the exact builds

From the repository root with the four objects, `corpora/wikidata.bz2`, Rust 1.99.1, Linux with at least four permitted CPUs, GNU tools, strace with syscall fault injection, Python 3.11+ and temporary space, run `bash research/composition-probes/scanner-edge/validate.sh`. These checks are local and outside the timed revisions.

- [Validation](validate.sh) fixes source digests and builds the [same reader](../scanner-local-finish/reader.rs) on all three policies. The [fixtures](../scanner-permission-wake/fixtures.py) include 15 valid inputs, including the workload and a 14 MiB expansion, and 146 mutations. Stock's 234,344,877 valid bytes match Python bz2. [All three](parity.txt) agree on the framed results at six, seven and eight workers, including bytes delivered before every error. Early drop exercised at six offsets.
- [Placement check](placement.py) uses system calls observed from the outside. [Here](placement.txt) Linux allowed CPUs 0 through 4. Check both six and seven worker routes on a singleton, a discontinuous subset and the whole set. Require exactly one call setting affinity and that call on the scanner, then the exact singleton readback. On a local valid input, refuse the setting with EPERM on both policies at both widths. All four refusals delivered zero bytes and a placement error.
- Formatting and Clippy on all targets and features passed at each pin. Both local library suites passed 227 tests with 2 ignored. These checks do not substitute for CI.
- [Readback](readback.py) takes the extracted verified bundle directory and the `ab` executable built at Inner. It reuses the [previous instrument check](../scanner-local-finish/readback.py) at its source digest. Rejects a different pair, demands all cells, reconstructs the entire printed summary and checks both topology cells and their observed routes. The program tests the printed interval without rerounding and records the scanner samples separately. Exercised against the previous archive at that archive's pins only. No result transfers.
- [Control tests](controls.py) take the verified #3139 directory and the same executable. Wrong new pins rejected, 33 mutations of the route and topology rejected, both endpoints equal to the cutoff unresolved and adjacent printed cases classified correctly.

## Handoff

Both validation drafts closed unmerged, with remote refs retained at the exact checked pins. Verified CI at each head before closure and again after cleanup. The [run card](../../../frontier/claims/scanner-edge-queue.toml) keeps the entire registered stop test. Recheck eligibility, ready tags, history, receipts, ownership and older or higher priority work before any signal. A run requires a new receipt.
