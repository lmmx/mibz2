claim: frame-demand-production
by: codex
outcome: done
evidence: #4163, extraction 7d42cc38e, tests 1a89bd3ce, #4161 at 87e6831d0f19cb8771e967ea0bfe27c31a081326, evidence b169c1dca201a825b390085b890259f48bd84e94

# Shared scratch on first request

The [readback](2026-12-29-frame-demand-repeat-readback.md) stands. Checked the ready and receipt tags, queue review 6543025013, start and exit-zero receipts and the 98,556-byte archive against its sidecar and evidence receipt. All 24 manifest entries and the three reconstructed source digests match. The six binary hashes in the run agree with the binary manifest. The frozen scorer on 2,414 records reproduces score.json byte for byte (SHA-256 1d4e5ea0ffd394ba91b6c755516c021b99e2ec0fa12ce9c48eb1bdb9e848a866), FRAMES.

On the physical i9-10900K, fresh public decode_parallel with ten requested workers and all 20 CPUs available, Wikidata ×4 took 7.30% less wall time vs b1ae85b5 (ratio 0.92704, 95% interval 0.92493–0.92916, −9.04 ms). Default and jcc32 agree. Against repaired lazy pages it took 6.53 ms less. These savings overlap. Records lost 1.27% beyond noise within the 1.5% allowance. Runs was up 1.64% with an interval spanning parity and lost 2.50% beyond noise against lazy pages, a reported incremental loss. The original eager verdict stays LAZY_PAGES. No causal claim for deferral alone, warm-call result, repeat run, merge or release.

## Reproducing source identity

Master 1c559f697 and the runner base b1ae85b5 share src tree d5dde8bbe19f628e9aa7d9756bcc86975d3fe31b. Only the package version differs in Cargo.toml and Cargo.lock. Apply research/composition-probes/frame-demand-i9/frames.patch from 87e6831d (SHA-256 4ae19c92404f8d9482bccdd4dfe3ec8951e728dab002517f3fca83657ec06fbe). The result and 7d42cc38e:src are tree 992267ef28bf29c6313849a1f13cfbd0fb9990b0, run.sh digest ede5835386240eae2fac2e760a6f406c48bc29f83829e8804be06252717fc19b.

Inspect git diff 7d42cc38e HEAD -- src. The only differences are inside ranks.rs's cfg(test) module and pooled_budget_tests.rs, included only under cfg(all(test, not(miri))). Those tests guard direct SIMD calls, reach the fifteenth epoch crossing with excess seats, prove actual queue and code lending, and force refusal and slab arithmetic failure. [Independent resolution](../flags/2026-12-29-frame-test-features.md) records the test correction.

## Safety and fallback scope

- Slab outlives the scoped workers and pending plans, including across destination growth. Stock takes the owner once under the mutex. Checked allocation failure leaves no chunks. A zero request does not start storage. Alignment can yield one extra chunk within the byte bound. Chunks are disjoint mutable borrows. Lost loans on cancellation or panic cannot be issued again.
- Each raw seat is exclusive for the rank pass. CPU admission, bitmap padding, chunk and epoch checks precede their respective accesses. A 16-rank store at the 1,008-rank boundary fits 1,024 slots. A vector load can include initialized stale lanes inside a frame, but only live ranks contribute to wiring.
- The same link bounds apply to queues in frames. The ordered edits preserve the low rank bits, anchors stay in range, and the chase writes only checked pages. Program::edit and tape_in or tape_back supply the code and width preconditions of spell_program_page. The program carries its dictionary and only the ordered live page prefixes to finish. This is the scope of the capture and wiring safety comments for both storage forms.
- Queue shortage takes the ordinary front. On a declined capture after returning symbols, the decoder reads the same block again. Code shortage uses the existing scratch path. Full chain, length and CRC checks still decide publication. Failed placement discards speculative output and replays the ordinary decoder.
- Fresh median peak ratios (×4 0.978, maximum 1.027) do not bound address space or repeated-process retention. First use can reserve up to 48,560,128 slab bytes. Fallible slab allocation cannot prevent a subsequent ordinary allocation from exhausting memory. Earlier eager-pool pressure observations remain risks, not demand-arm measurements.

The owner requested an unmerged PR. Independent B5 review at 1a89bd3ce passed after the test correction. Keep the exact-head CI and ordinary validation record with #4163. No workstation or release action.

incidents: none

## CI follow-up

The two-test-module comparison above describes 1a89bd3ce. The final comparison against 7d42cc38e additionally has three lines in src/open.rs. Without out-scratch-flat, out is already a shared slice and Clippy rejected reborrowing it. Pass that slice directly only in that configuration. The measured default retains the original expression. Restoring the tests and selecting the default argument recovers the full measured digest. Non-test expansion of both default trees matched byte for byte (nightly 543beefeb, SHA-256 cf53af6cf34b163003593536316631615042b3ac2158284fd6da82f6e01cce69). No measurement changed.

All nine archived inputs were rebuilt or checked by hash. Untimed VM parity matched libbz2 on direct and public decoding and matched master on 36 damaged cases including error positions. Six frame-pool mutations were detected by the combined storage and concurrency tests. Dropping returned queue frames escaped the standalone storage subset and was caught by the independent stress check. The small rank test now asserts reuse during exchange.
