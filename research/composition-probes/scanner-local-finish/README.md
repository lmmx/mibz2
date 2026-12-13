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

## i9 readback, 12 December 2026

**VALID, unresolved.** Registration [#3132](https://github.com/lmmx/mibz2/pull/3132), one-for-one admission [#3136](https://github.com/lmmx/mibz2/pull/3136), exact [ready signal](https://github.com/lmmx/mibz2/actions/runs/49035759823), queue [#3138](https://github.com/lmmx/mibz2/pull/3138). [Receipts](https://github.com/lmmx/mibz2/tree/b1b74260b8a3616e52beeabc1030e292d2c087f3/receipts/bench-release-scaling/20261212T224544Z-02bce1e975a9), 22:45:44–22:56:44 UTC on i9-10900K, exit 0. [Bundle](https://github.com/lmmx/mibz2/blob/b3184f8333a788312954e7a4cc94ac23bd771365/release-scaling/run-20261212T224551Z.tar.gz) `origin/evidence` b3184f8333a788312954e7a4cc94ac23bd771365, 34,086 bytes. Receipt, sidecar and actual SHA-256 all `3a843590135270b98ce20f987d94465fe2a408edd725305ec8e9d2ff24ad0dac`.

Exact Here and Send revisions above, lbzip2 2.5, 431 blocks, Wikidata ×1. All 240 distinct observations succeeded with 209,700,196 bytes and hash `a8830caee5c511a6`. Same results in the recorded copy. All 20 primary decoder children observed seven workers, the scanner and reader on the standard spread allocation. The unchanged `ab` built at Here reproduced the complete archived summary byte for byte. No exclusions.

[All eight widths](paid.txt). The only decision, printed Send / Here wall at 10 requested threads, was **1.040 [0.973, 1.111]**. This spans 1.025. Although the point estimate is close to the fixed-price replay, the data allow both loss and substantial gain. No retry or production inference. Paid elapsed medians 58.05 and 55.25 ms respectively. The target for this much output at 10 GB/s is 20.97 ms.

### Where the pairs went

Descriptive only. Put A = reported CPU / wall. For a pair, Send / Here wall equals Send / Here CPU times Here / Send A. For an additive description in ms, write wall = CPU × (1/A). Split the difference into the change in each factor times the mean of the other. The two terms add exactly. CPU includes costs outside the decoder clock and subtracts sampler CPU per [ab](../../../examples/ab.rs). A is an indicator of concurrency and can include unproductive CPU use.

| Requested | Observed workers | Pairs | Wall ratio | CPU ratio | A ratio | Earlier Here | Mean ms saved, CPU term + A term |
|---|---:|---:|---:|---:|---:|---:|---:|
| 8 spread | 6 | 10 | 1.0322 | 1.0000 | 1.0322 | 10 | 0.00 + 1.85 |
| 10 spread | 7 | 10 | 1.0397 | 0.9971 | 1.0427 | 7 | −0.19 + 2.43 |
| 12, 16, 20 unpinned | 8 | 30 | 1.0055 | 0.9873 | 1.0184 | 14 | −0.99 + 1.32 |

Geometric ratios. The unpinned row describes one observed route, with separate decisions prohibited. At six workers every pair saved 1.0–3.0 ms in elapsed time. Both orders favoured Here (1.0351 when Send ran first, 1.0293 otherwise). The reported 8-thread interval was [1.025, 1.039]. It is a different cell, and even its printed lower limit equals the threshold. This is a useful contrast with the [tour](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md), which saved work without comparably advancing delivery.

### The scanner moves between two observed ranges

After seeing the primary pairs, inspect the standard sampled thread field. At ten, the following partition emerged. **No sample has been removed or used to rescore.**

| Arm | Scanner ticks | Children | Wall ms | Total CPU ms |
|---|---:|---:|---:|---:|
| Send | 3 | 7 | 57.0–58.2 | 343.4–354.7 |
| Send | 5 | 3 | 63.9–64.0 | 362.4–363.1 |
| Here | 3 | 7 | 54.5–55.9 | 344.8–354.2 |
| Here | 4 | 3 | 62.2–62.9 | 362.2–363.8 |

The six high-count children landed in **six different pairs**. A high Send accompanied the three largest gains and a high Here every loss. In four pairs both scanners registered three ticks. The gains there were 1.8, 2.7, 3.3 and 3.4 ms. The primary geometric ratio was 1.0698 with Send first and 1.0105 with Here first, five each. These exploratory contrasts are exposed to order and sampling effects.

A tick here is 10 ms of *sampled* user plus system CPU at the driver's conversion. The last sample can miss work. Longer children allow later observations. The summed sampled runnable wait never exceeded 0.1 ms at ten. This does not exclude sleeping, resource contention, migration or slower service. The held spinner used CPU 19 throughout. Its sibling belongs to the ten-CPU decoder set and lies outside the eight-CPU set. This records potential overlap only. No field identifies the role on that sibling. Width, worker count and exposure changed together. Nor do the receipts count the jobs completed on the scanner. The intervention tests a policy, not per-job causation.

How should a mathematical release be priced if the issuer's own service can change by more than the slack it was supposed to buy? Can an existing independent archive distinguish a longer sampled scanner from a longer sampling window? The original rule survives either answer.

Reproduce after verifying and extracting the bundle, with the unchanged `cargo build --release --example ab` executable built at Here. Run `python3 readback.py DIR /path/to/ab` and `python3 split.py DIR` from this directory. [Descriptive calculation](split.py) and [per-pair results](split.txt).
