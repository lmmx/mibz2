# Can the scanner finish its own blocked issue?

Seat D — Physical Glider. [Historical replay](../permission-and-servers/README.md) and [physical question frozen in #3132](https://github.com/lmmx/mibz2/blob/b39814378079a873e1017ae15cf0fdd4173117e5/frontier/claims/scanner-local-finish.toml). A separate test from [notification alone](../scanner-permission-wake/README.md). The earlier verdict is unresolved.

## Contract

A short job still needs a worker if sent away, even when the scanner has just produced everything needed to finish it. At seven servers and eight permissions the simulation predicts roughly **1.045 Send / Here**. With eight servers the same operation no longer bypasses a queue in the model. The seven-worker placement experiment was selected before its data. Its control **Send** corresponds to Wake in that replay, **Here** to Both. Holding worker notification fixed isolates the choice of execution site including the costs that choice induces. Neither arm is the shipped decoder.

| Role | Exact commit |
|---|---|
| Baseline, before registration | `4a70787f8f479cb373a66b625b34d76399106121` |
| Registration, same decoder | `b39814378079a873e1017ae15cf0fdd4173117e5` |
| OLD Send [#3133](https://github.com/lmmx/mibz2/pull/3133) | `cc69c4afac663bc5ae96c1f4bb55b7b54c76d2cf` |
| NEW Here [#3134](https://github.com/lmmx/mibz2/pull/3134) | `02bce1e975a90faf16a4a0c005bfd12471731169` |

The [two sources differ only in the initial value of one Boolean](https://github.com/lmmx/mibz2/compare/cc69c4afac663bc5ae96c1f4bb55b7b54c76d2cf...02bce1e975a90faf16a4a0c005bfd12471731169). They are unmerged lab revisions, for a single C5 `bench-release-scaling` comparison. No new measurement code at either pin. One copy, normal spread and held spinner, ten paired rounds. Only the original printed paired 95% wall ratio at **10 requested threads** decides. Lower bound above 1.025 supports a material use of the site. Upper bound below 1.025 rejects a material benefit here. Otherwise unresolved. Other widths, CPU and RSS descriptive. No repeated attempt or production recommendation.

## Operation and limits

The ordinary six, seven and eight worker windows with four slots per worker and the default cap have the [same two additional constraints](../scan-reservations/WAKE.md). At check time h is issued less taken. The scanner waits at h ≥ 16 or h − ready.len + floor(ready.bytes / 897025) ≥ 8. A worker can wake it on a usable return under the same state lock. Every decode retains the original cap and slot tests.

1. The scanner takes a real reservation. While incrementing issued under the lock, check whether the next issue would block. In Here only, if so and this list has at most 1,024 symbols, the scanner completes that job **after dropping the lock**. Every other job goes through the usual FIFO.
2. All jobs call the same extracted worker body, with identical kernel, handling of panic and cancellation, scratch recycling, cap checks and ordered insertion. No new unsafe code. A local job uses private scanner scratch, initialized at first use. This can require up to another worker's scratch and can change buffer reuse, allocation and cache placement. Re-entering the issue loop waits for that job to finish. A racing return can therefore make the scanner late.
3. A short list can expand to a large output. Actual ready lengths determine the charge. Earlier handed-off jobs were queued before the scanner began the local one. Earlier local jobs already finished. The earliest untaken job can always pass the worker cap. No state lock is held during its work. A failure is still inserted at the reserved index for the ordered reader. The cap and permission ceiling are scheduling tests, not hard bounds on resident bytes.

## Local checks

Run `bash research/composition-probes/scanner-local-finish/validate.sh` at the repository root with the corpus and all four git objects available. Requires Rust 1.99.1, Python 3.11 or newer, GNU tools and temporary space. [Validation](validate.sh) checks the pins, only the intended source change, and source digests. [Reader](reader.rs) forces the three ordinary lazy widths on a VM. The [same fixtures](../scanner-permission-wake/fixtures.py) supply 15 valid cases including the pin and a 14 MiB expansion, plus 146 damaged streams. Stock's successful 234,344,877 bytes agree with Python bz2. Both actual branches give the identical framed [responses](parity.txt) for all three widths, including the reported errors and bytes delivered before a failure. Also checked early drop at six output positions.

[Private builds](route.py) separately record the actual issuer and finisher. They check the issue predicate, 431 unique positions, site attribution and exact output, with the scanner doing real work only in Here. [One observation](witness.txt) shows the variation in local counts. These counts include logging and VM scheduling effects. The uninstrumented machine comparison cannot tell how many jobs moved.

Two synthetic cases delay processing of the first seven jobs until the eighth is reserved. Issue eight has a short list but expands to **14 MiB**. In Here this really runs at the scanner at each width. Once with valid CRC, once with damaged block CRC. Both match the unmodified decoder including all seven earlier deliveries on error. These are explicit forced interleavings in a private copy. Neither this perturbation nor the trace is in a lab head.

The [readback](readback.py) takes the verified extracted directory and the unchanged `ab` executable built at Here. It checks the grid and route and recomputes the archived summary byte for byte before decoding the frozen verdict. Its parser was exercised against the earlier #3131 archive at that archive's own pins. The result for this experiment requires a new receipt.

Both pins also passed `cargo fmt --all --check`, `cargo clippy --offline --all-targets --all-features -- -D warnings` and `taskset -c 0-3 cargo test --offline --lib` (226 passed, two ignored each). Affinity matches this VM's four-CPU quota. This is local correctness work only.

## Handoff

The drafts were checked separately at their two source hashes. Both closed unmerged with their remote branches retained. A second check of the same pins including post-close preview cleanup passed. [Measured overlap](../../../docs/journal/2026-12-12-physical-admission.md) concerns CI only. One [run card](../../../frontier/claims/scanner-local-finish-queue.toml) inherits the unchanged stop test. It requires fresh queue ownership and eligibility before any signal. Nothing in this record predicts an i9 result.
