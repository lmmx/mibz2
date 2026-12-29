claim: frame-demand-production
by: codex
outcome: done
evidence: #4163, extraction 7d42cc38e, tests 1a89bd3ce, #4161 at 87e6831d0f19cb8771e967ea0bfe27c31a081326, evidence b169c1dca201a825b390085b890259f48bd84e94

# Shared scratch on first request

The [readback](2026-12-29-frame-demand-repeat-readback.md) stands. Checked the ready and receipt tags, queue review 6543025013, start and exit-zero receipts and the 98,556-byte archive against its sidecar and evidence receipt. All 24 manifest entries and the three reconstructed source digests match. The six binary hashes in the run agree with the binary manifest. The frozen scorer on 2,414 records reproduces score.json byte for byte (SHA-256 1d4e5ea0ffd394ba91b6c755516c021b99e2ec0fa12ce9c48eb1bdb9e848a866), FRAMES.

On the physical i9-10900K, fresh public decode_parallel with ten requested workers and all 20 CPUs available, Wikidata ×4 took 7.30% less wall time vs b1ae85b5 (ratio 0.92704, 95% interval 0.92493–0.92916, −9.04 ms). Default and jcc32 agree. Against repaired lazy pages it took 6.53 ms less. These savings overlap. Records lost 1.27% beyond noise within the 1.5% allowance. Runs was up 1.64% with an interval spanning parity and lost 2.50% beyond noise against lazy pages, a reported incremental loss. The original eager verdict stays LAZY_PAGES. No causal claim for deferral alone, warm-call result, repeat run, merge or release.

## Reproducing source identity
- Master 1c559f697 and the runner base b1ae85b5 share src tree d5dde8bbe19f628e9aa7d9756bcc86975d3fe31b. Only the package version differs in Cargo.toml and Cargo.lock. Apply research/composition-probes/frame-demand-i9/frames.patch from 87e6831d (SHA-256 4ae19c92404f8d9482bccdd4dfe3ec8951e728dab002517f3fca83657ec06fbe). The result and 7d42cc38e:src are tree 992267ef28bf29c6313849a1f13cfbd0fb9990b0, run.sh digest ede5835386240eae2fac2e760a6f406c48bc29f83829e8804be06252717fc19b.
- Two test modules changed between 7d42cc38e and f22bca485. The rank tests guard direct SIMD calls and reach the fifteenth epoch crossing with excess seats. The pooled budget tests prove actual queue and code lending, force refusal and simulate slab arithmetic failure. See the [independent resolution](../flags/2026-12-29-frame-test-features.md).
- The other difference is three lines in src/open.rs. Without out-scratch-flat, out is already a shared slice and Clippy rejected reborrowing it. Pass that slice directly only in that configuration. The measured default retains the original expression. Production src is tree cd7bfeb6304e174f2834decc936b35537a42d001, digest 18d3adf35049a9878e4baa3fe8e738fb087896d5edf207c18a1b7a8a0f97e554. Restoring the tests and selecting the default argument recovers the full measured digest. Non-test expansion of both default trees matched byte for byte (nightly 543beefeb, SHA-256 cf53af6cf34b163003593536316631615042b3ac2158284fd6da82f6e01cce69).
- In local parity binaries built with rustc 1.99.1, default features and opt-level 1, .text and .rodata matched exactly. After stripping symbols and the build ID, every difference was a src/open.rs location shifted by three lines (57 entries). The archived release measurements stand on their original pins.

## Safety and fallback scope
- Slab outlives the scoped workers and pending plans, including across destination growth. Stock takes the owner once under the mutex. Checked allocation failure leaves no chunks. A zero request does not start storage. Alignment can yield one extra chunk within the byte bound. Chunks are disjoint mutable borrows. Lost loans on cancellation or panic cannot be issued again.
- Each raw seat is exclusive for the rank pass. CPU admission, bitmap padding, chunk and epoch checks precede their respective accesses. A 16-rank store at the 1,008-rank boundary fits 1,024 slots. A vector load can include initialized stale lanes inside a frame, but only live ranks contribute to wiring.
- The same link bounds apply to queues in frames. The ordered edits preserve the low rank bits, anchors stay in range, and the chase writes only checked pages. Program::edit and tape_in or tape_back supply the code and width preconditions of spell_program_page. The program carries its dictionary and only the ordered live page prefixes to finish. This is the scope of the capture and wiring safety comments for both storage forms.
- Queue shortage takes the ordinary front. On a declined capture after returning symbols, the decoder reads the same block again. Code shortage uses the existing scratch path. Full chain, length and CRC checks still decide publication. Failed placement discards speculative output and replays the ordinary decoder.

Untimed VM parity matched libbz2 on all nine pinned inputs through direct and public decoding and matched master on 36 damaged cases including error positions. Storage and concurrency tests detected six frame-pool mutations. Dropped queue frames escaped the standalone subset and were caught by independent stress. The rank test now asserts reuse during exchange.

## Memory outside the fresh guard
The i9 median peak ratios (×4 0.978, maximum 1.027) cover one fresh output. Untimed Linux VM checks on 29 December forced the direct path in the local parity builds at 1c559f697 and f22bca485.

- With the six-block frame_input fixture, returning null for the slab preserved results in 45 checks across 1, 2, 3, 6 and 10 requested workers. They covered growth, late CRC damage, exact errors, caller-owned output and failed placement. The pinned onebyte input issued no slab request.
- Under an 11 MiB process address-space limit, one worker on this fixture succeeded on master and aborted on the candidate in three of three trials. The failed 524,320-byte request matches Shelf::spell’s word buffer. A successful slab reservation can leave too little space for later infallible allocations. Both builds succeeded at 9, 10 and 12 MiB.
- Four successive decode_direct_within calls, full reserve and limit, output dropped between calls, exact bytes vs libbz2. One process per build and cell on the six small inputs at ten requested workers, plus text at four. Fourth-call VmHWM rose over 10% in three cells (KiB).
  - text, 10 requested, 78,660 to 90,912 (+15.58%, +11.96 MiB)
  - text, 4 requested, 53,360 to 63,732 (+19.44%, +10.13 MiB)
  - random, 10 requested, 24,448 to 27,236 (+11.40%, +2.72 MiB)

The call-local slab takes at most 48,560,128 bytes, 696 frames per worker plus 335 per block up to five blocks per worker, and one for alignment. Stage buffers follow the worker and pending-plan bounds. The largest observed extra peak was under 12 MiB, a modest cost on the target for the measured fresh gain. These single-process peaks cannot establish a leak or allocator cause. Constrained users still face the abort risk.

Independent B5 review passed at f22bca485 after the test correction and covered the pressure findings. Exact-head CI and validation belong with #4163. The owner requested an unmerged PR. No workstation or release action.

incidents: none
