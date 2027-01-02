# Evening Antigravity programme — 1 January 2027

Handoffs prepared at 21:34 UTC, journalled at 22:58 UTC at Louis's request ("Keep it pushing"). Follow-up to the [morning A/B programme](README.md) and [afternoon readback](afternoon-readback-and-successors.md). The complementary two upigz investigations are recorded in its [evening journal](https://github.com/lmmx/upigz/blob/master/docs/journal/2027-01-01-performance-research/evening-antigravity-programme.md). These are fresh handoffs, not verified live session status. Exact original prompts are preserved below. No new branch or result is attributed to either prompt yet.

## Context and decision

Published baseline remains 0.5.42. The target of 8 GB/s ordinary streaming differs from whole-output throughput and in-memory Read/lent consumption. The in-memory joined-front [#4258](https://github.com/lmmx/mibz2/pull/4258) passed at low concurrency and merged: 2T Wikidata lent took 0.854× time (17.1% greater throughput), Read 0.867× (15.3% greater throughput). The release [#4267](https://github.com/lmmx/mibz2/pull/4267) pins `c83763d5afe365fd4de2025862cad387a7c0258f`, including #4258 and #4248 exact-capacity read correction, not [#4252](https://github.com/lmmx/mibz2/pull/4252)'s separate high-expansion physical PASS. The worker sweep started 22:37 and the ten-thread Read/lent comparison and streaming preflight remain release gates. Do not delay or widen that release implicitly. Sparse-route ordinary streaming [#4250](https://github.com/lmmx/mibz2/pull/4250) remains a separate candidate.

| New Antigravity session | Why now | Scope and advancement |
|---|---|---|
| High-worker in-memory delivery and cache lifetime | [#4243](https://github.com/lmmx/mibz2/pull/4243) LOSS, [#4264](https://github.com/lmmx/mibz2/pull/4264) diagnostic: around 11% less worker work obscured by caller full-byte hashing; endpoint-touch ×4 9.5 GB/s, not full-consumer throughput. Widening both limits made full-byte hashing slower. | Make real output consumption faster by reducing traffic or preserving cache residency, not changing the benchmark; target 9+ GB/s full-byte consumption or robust CPU reduction with maintained delivery. |
| Reduce C4 rank construction and wiring work | Archived physical C4 account attributed 254.10 core-ms to rank construction/wiring on Wikidata ×4. Earlier two-sweep inverse-BWT/free grouping work could not amortise its added work; perfect balance alone saves at most 3.77 ms. | Remove real construction work or memory traffic within the fresh whole-output path. Target credible 5–10% throughput gain and 10 GB/s as stretch; no repeat of unsuccessful page-prefault/constructor sweeps. |

### Related diagnosis after the prompts

[Busy-neighbours #4268](https://github.com/lmmx/mibz2/pull/4268) is now merged: a separate decoding neighbour reproduces 85–86% of the **additional** CPU cost of scaling from five to ten active decode cores, not 85–86% of all decode time. Spinning neighbours do not materially increase the cost. This shows competition for shared resources, not whether cache capacity or DRAM traffic dominates.

Louis separately commissioned [#4269](https://github.com/lmmx/mibz2/pull/4269), which separates cache occupancy from memory traffic. It is a VM-rehearsed investigation, not a physical result, and was pending re-review at the last check. Build on that experiment rather than reproduce it. A cache-capacity verdict suggests reducing live working sets, traffic suggests moving fewer bytes, and NOT SEPARATED does not justify a blind tuning sweep. The proposed low-concurrency Codex investigation is also complementary; avoid extending the existing joined-front worker-count range without isolating the structural cause.

## Working method

These are four complementary research handoffs, not four release commitments. Each investigates a measured cost rather than blindly tuning a parameter. Compare exact-source controls, preserve independent negative results and allow useful, composable smaller gains to survive even when the stretch target is not reached. Reassess after 60 minutes; after 90 minutes without a credible material next step, stop candidate development, publish the evidence and relinquish the investigation. Do not turn an arbitrary clock limit into abandonment of a promising mechanism. Do not consume the shared i9 queue without independent review of an exact candidate and frozen plan. Maintain correctness, memory, and breadth guards; no new unsafe.

For each readback, record exact branch and source SHA, baseline, frozen prediction, measured cost reduction and exposed end-to-end time, D/J and ordinary-build evidence where applicable, regressions and uncertainty, correctness and memory receipts, disposition (continue, independently review, or STOP), and the next falsifiable step. Do not promote a VM forecast to a physical result or a physical candidate to a released result.

## 3. High-worker in-memory delivery and cache lifetime — exact prompt

```text
Investigate high-concurrency in-memory Read/lent delivery from published mibz2 0.5.42 and the #4243/#4255 LOSS plus #4264 diagnostic. #4258's low-worker successor has passed; do not duplicate or change it. The caller hashing every output byte masked an 11% reduction in worker work; endpoint-touch x4 reached 9.5 GB/s. Quadrupling both queue limits made hashing slower. The busy-neighbours experiment is already tackling processor-cost inflation; don't repeat it.

Find an actual improvement for a consumer that reads every byte, rather than changing or optimising away the benchmark hash. Price output lifetime and physical cache residency, ordered handover, copy costs and caller delays. Measure representative full-byte and endpoint-touch consumers separately, with full output validation outside timing as well; include a realistic downstream consumer if available. Test whether output buffers can stay close to the consumption frontier without sacrificing worker occupancy; don't merely tune queue sizes or hardcode worker counts. Falsify cache-residency hypotheses with controlled counter/traffic and timing experiments; distinguish on-core stalls from idle waiting.

Preserve the earlier LOSS, small-pattern/JSON/RSS guards and memory bounds. Screen independent changes on x1/x4 and distinct corpora at 1–20 requested workers, pinned and unrestricted, D/J layouts. Aim for 9+ GB/s with full-byte consumption, or materially less CPU with maintained delivery. Freeze forecasts and hill-climb; stop after the 60-minute reassessment if no credible mechanism, with a 90-minute diminishing-returns limit. No i9 request before review; don't block release of the two existing PASS candidates.
```

## 4. Reduce C4 rank construction and wiring work — exact prompt

```text
Investigate actual rank-construction/wiring work in the C4 fresh whole-output path from exact published mibz2 0.5.42. Physical accounting gives roughly 254 core-ms here on Wikidata x4, the largest user-code component. The earlier inverse-BWT two-sweep and free grouping ideas saved visits but could not pay their construction/ordering costs; perfect load balance saves only 3.77 ms. Do not repeat those mechanisms or pursue first-touch/page preallocation (already a negative result).

Construct a concrete operation and storage-lifetime census for rank construction and wiring, distinguishing unavoidable format dependencies from redundant work introduced by our representation. Find a mechanism that removes traversals, dependent updates or memory traffic while preserving exact semantics; price construction costs too, not just the downstream loop. Prioritize a substantiated 5–10% fresh throughput gain, with 10 GB/s a stretch rather than an all-or-nothing gate. If a small improvement is strong and composable, preserve it and continue from there.

Keep ordinary streaming/sparse-route #4250 and #4258 low-worker integration separate. Prove/refine the mechanism where relevant, forbid new unsafe, and test exact outputs/error parity, malformed cases, memory guards, varied/distinct corpora and all worker counts. Compare both layouts, matched release baselines and the correct fresh API timing (verification outside the clock). No constructor lottery, arbitrary thresholds by worker count or speculative i9 queue use. Freeze predictions; reassess at 60 minutes and stop after 90 minutes without a credible material advance. Preserve reproducible evidence and an independently reviewable exact-head handoff.
```

## Readback ledger

| Investigation | Exact branch / commit | Evidence | Disposition |
|---|---|---|---|
| High-worker in-memory delivery and cache lifetime | `research/inmem-high-concurrency-delivery` | [#4271](https://github.com/lmmx/mibz2/pull/4271) | In review, 2 January |
| Reduce C4 rank construction and wiring work | `research/c4-rank-wiring-0542` / `7e4bb089` | [#4274](https://github.com/lmmx/mibz2/pull/4274) | STOP; three trims kept for a combined candidate |
