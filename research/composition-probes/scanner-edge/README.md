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

## i9 readback · 13 December 2026

**VALID. The primary supports a material endpoint cost.** One run. Same decoder arithmetic in two placements. Lab revisions remain unmerged. No retry or production decision.

- [Registration #3142](https://github.com/lmmx/mibz2/pull/3142), [admission #3148](https://github.com/lmmx/mibz2/pull/3148), [ready signal](https://github.com/lmmx/mibz2/actions/runs/49043645805) and [row #3150](https://github.com/lmmx/mibz2/pull/3150).
- [Start, evidence, end](https://github.com/lmmx/mibz2/tree/2a47a3b25369f3a65ca4c40230c759acd1a54004/receipts/bench-release-scaling/20261213T000815Z-97c58e60f937). i9-10900K, 00:08:15–00:19:14 UTC, exit 0. Correct branch, NEW then OLD pins above, 659 s under the 1,500 s cap.
- [Bundle](https://github.com/lmmx/mibz2/blob/05c912eb9e83040c7ecc51dd179fe25059d7c381/release-scaling/run-20261213T000822Z.tar.gz) on `origin/evidence` at `05c912eb9e83040c7ecc51dd179fe25059d7c381`, 33,654 bytes. Archive, receipt and sidecar SHA-256 agree at `49665b6862c10f833323a0253d2a14b1a80eb92427970299a1232ce273348f9d`.
- Paid Wikidata ×1 with lbzip2 2.5. 431 blocks, 0 windows failed. 240 distinct successful rows, each with 209,700,196 bytes and hash `a8830caee5c511a6`. Both decoder pins, thread sets, topology, held spinner and roles verified. Reproduced the complete instrument summary byte for byte with Inner's `ab`. [Readback output](paid.txt), all widths. To check, run `python3 -B readback.py DIR AB` here with the extracted directory and the absolute path of that executable.

| Requested | Numbered workers | Inner wall ms | End wall ms | End / Inner wall, paired 95% | End / Inner CPU, paired 95% |
|---|---:|---:|---:|---|---|
| 10 | 7 | 48.30 | 61.40 | 1.268 [1.262, 1.273] | 1.027 [1.021, 1.033] |
| 8 | 6 | 53.50 | 53.15 | .994 [.984, 1.004] | 1.000 [.997, 1.002] |

The primary lower endpoint exceeds 1.050. The control is wholly inside [.950, 1.050]. Ten of ten primary pairs put End later, five of each order. The ranges do not overlap, 47.9–48.7 and 60.7–61.8 ms. Median CPU 356.65 and 365.45 core-ms. Peak RSS 46,240 and 40,800 KiB. All primary End scanner readings are four ticks, all Inner readings three. None at eight reaches four. Exposure time varies with outcome. A reading of four remains a sampled count.

**The ranking by width reverses with placement.** Raising the request from eight to ten goes with a 5.20 ms decrease at Inner and an 8.25 ms increase at End, comparing marginal medians. Those are descriptive across-width comparisons. Both arms now have a seventh worker. Only at ten does the spinner on logical CPU 19 share the physical core of End (CPU 9). Inner uses CPU 8. Identity of the core, displacement of other threads and service elsewhere are also free to matter. No independent residency record. This result cannot identify a cause in #3139 or price SMT alone.

### What can one thread explain?

The primary difference averages 12.94 ms. Splitting changes in C × (1/U) symmetrically with C the CPU charge and U = C / wall gives 1.456 ms from C and 11.484 ms from 1/U. This is an accounting identity. The gap is about 62% of the 20.970 ms available for this output at 10 GB/s.

**After the return**, put a bound on how much of the U gap can be charged to the scanner itself. A single scanner lives inside [the timed decode](../../../examples/ab.rs), [joined on drop](../../../src/parallel.rs). Let s be its core time, W the wall span and C the instrument's total CPU charge. Under ordinary one-thread accounting 0 ≤ s ≤ W. Regardless of the two unknown s values,

```text
(C_inner − s_inner)/W_inner − (C_end − s_end)/W_end
    ≥ C_inner/W_inner − C_end/W_end − 1.
```

[Exact fractions](density.py) on [every pair](density.txt), allowing 0.05 ms rounding in the adverse direction on each of the four printed inputs. Run `python3 density.py DIR` after readback. At ten the right side remains at least **.235** in every pair, median .396. If changing only Inner's CPU charge, even the smallest decrease needed to make this bound zero exceeds 11.28 core-ms. At eight the bound is uninformative.

The measured remainder has lower average CPU per second at End. It includes caller and setup costs. The instrument reads process usage outside the wall timer with explicit deductions. The bound accounts for decimal rounding. Other clock or boundary errors remain possible. It does not identify a particular idle worker, distinguish unavailable work from interference, or establish a change in bytes fetched. What a new theory has to explain is how a placement choice with all seven worker positions still available can change the rate at which the rest of the process spends its CPU budget.

### Time to the machine

This was a second use of [the existing method](../../../docs/journal/2026-12-12-physical-admission.md#measured-overlap-on-two-fixed-sources). The ordinary C5 standing template covers the selected pair, with independent review of a new harness still required. A comparison does not need its own scheduler.

| UTC from repository records | Milestone |
|---|---|
| 12 Dec 23:22:17 | Frozen question merged |
| 23:23:45, 23:24:04 | End and Inner validation drafts opened |
| 23:45:19, 23:55:11 | Respective last successful source checks |
| 23:47:10, 23:57:04 | Cleanup complete after separate closures |
| 13 Dec 00:03:22 | #3148 replaces the build with the same test on one run card |
| 00:04:44–00:06:26 | Ready workflow |
| 00:07:36 | #3150 merges, queue reservation then released |
| 00:08:15 | Start receipt |

**45 min 58 s** from the question on master to the physical start. The last 39 s followed row integration. The two source checks overlapped for 21 min 15 s measured from the later opening to the earlier last check. That measures concurrent validation. It cannot establish how long two sequential validations would have taken. No trial spent under either draft. No change in requirements for an independent scientific review.
