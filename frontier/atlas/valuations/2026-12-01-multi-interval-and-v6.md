# Multi-interval obstruction imported; sampled constructor gains remain unpriced

- **Claim:** `permutation-atlas-valuation`.
- **Default baseline:** `58a83dd64018ed762a4a40aac0e25a55d16a2457`; performance-input fingerprint `fd39ab7da67d46c7d0e8889b3429b237caa6ce5f0f50e3729a6abbd6fbdc0f37`.
- **Trigger:** two new, previously undispositioned receipts, not another unchanged attempt to price the old witnesses.
- **Catalogue change:** one family scope, `labelled-return-bands-multi-interval`. No target, price, online record or untried lever added. Existing family entries and all historical witnesses remain unchanged.
- **Audit boundary:** independent proof reading, one cold finite-check reproduction, archived census arithmetic and continuity checks, and archived constructor-table readback. No new timings, real-block census regeneration, or independent rerun of the constructor's exactness suite. Reproduction scripts and outputs are under `research/permutation-valuation-probes/2026-12-01-multi-interval/`.

## Multi-interval receipt: imported as a scoped structural obstruction

Source: `ac5d17e670a47a369873876588f346bc207898a9:frontier/atlas/products/2026-11-30-return-band-multi-interval.md`.

The pre-data commit `58582fa2a398ed63deb3e058002fd9b53975de75` adds only the registration. Its bytes match the merged registration exactly (SHA-256 `f0d0e635cd96bcadc38aaefff56d046209138310361d555e51bb6f89ac4e3942`). Its five criteria and transfer threshold were not changed after data.

The mathematical distinction is sound. A prefix-free antichain partitions the selected cyclic-rotation prefixes into disjoint intervals; adding the marked row adds at most one connected component. Adding a one-byte interval splits every occurrence of a return word at the same internal character positions. Each distinct old word therefore contributes at most its own length to the new dictionary, and a repeated word cannot yield a singleton subword. A longer prefix can read across the old return-word boundary, so identical words can split differently. The explicit length-five and length-seven witnesses establish the two non-monotonicity claims. The minimal-witness search visits every marked row through length seven; its larger-length counts should not be read as every possible marked-row choice.

The finite script reproduces the archived output byte for byte, SHA-256 `f70a80b94a225ef0b1ea053ae82b8187994b132ba3898ea2ba3ce6f9d6a42718`: 31,660 component/boundary cases, 34,282 one-gram monotonicity cases, 1,427 observed singleton-byte increases and 378 simultaneous dictionary increases. This is finite evidence supporting the proofs, not a consumer benchmark.

`audit.py` independently reads the immutable census (SHA-256 `c91be84c0c93ac2d8178d1424fb96261d94bf22d1f4118c71eb8d3b4d2f02d68`). All 5,172 rows pass their stored integer decomposition, balancing, dictionary and visit invariants; all 862 control rows agree with the earlier sparse-limits census on the checked fields. Each family has 233 primary and 116 held-out rows. Recomputing the frozen criteria gives:

| Registered question | Independent result |
|---|---|
| Eight per-block greedy cells, both populations | All fail the singleton-tail criterion; the two mixed length-16 penalty cells also fail total bytes. **OBSTRUCTION** remains binding. |
| Train-frozen vocabulary, held-out | The eight- and sixteen-interval arms retain 42.016542% and 44.040369% of the matched per-block singleton-byte reduction, below 80%. **FAIL** remains binding. |
| One-gram monotonicity steps | 1,121 pure-one-gram steps plus 55 mixed-family one-gram steps: **1,176**, correcting the receipt's 1,158 (which used 37 mixed steps). No increase occurs in the pure-one-gram families; the probe asserts monotonicity for every individual one-gram step. |
| Observed non-monotonicity | One increase row, primary train block 35 in `t3_mix_l16_k32`, agrees with the receipt. |

The small space improvement survives. Held-out `t2_mix_l32_k16` has median `tot4 = 255.234 KiB/block` but primary median `256.779 KiB/block`; neither establishes an L2 speedup. Its held-out singleton payload is still 13.271% of output and singleton visits 7.387%, above both frozen limits. For `t3_mix_l32_k16`, direct-edge bytes fall to 35,818,148 held-out bytes. The receipt's 1.92 MB saving is the **primary-population** difference (72.80 to 70.88 MB); the parenthetical held-out pair (36.82 to 35.82 MB) saves about 1.00 MB, not 1.92 MB.

The imported obstruction is confined to these eight greedy selection cells and two frozen vocabularies, with their specified penalties, initial anchors and corpus. It is not an impossibility theorem for every union of at most 32 intervals. Prebuilt consumer time and paid selection/construction cost remain unknown. The next distinct product question is the already identified matched consumer comparison, including the direct-edge alternative; another unchanged structural census is not indicated.

## Constructor v6: raw-log verified, unpriced, with a frozen-verdict correction

Source: `9551bcd92777e3b8b3fb687ba439eb8de982a8cc:frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v6-sampled-cut-direct-elim.md`.

The preserved branch `research/constructor-golf-v6-pins` retains protocol commit `966e9dbaba33a91b180464e289627cf1b487c148` followed by implementation `f290c6b162e7e59069fdab72c98b306b0f0c4bcc`. The protocol matches the merged bytes and the implementation source tree matches the merged source tree. `audit-v6.py` reads both archived timing logs against that protocol. It does not remeasure the contended native cell or certify the original exactness suite independently.

| Frozen rule | Disposition from archived tables |
|---|---|
| Rule 1: all census, wiring and scratch thresholds in both builds | **REFUTED**, using the rule's explicit “Otherwise the v6 lever is refuted.” Native COLD B4 wiring improves only 4.749%, below 15%. The other three cell conjunctions pass; partial component gains are valid observations, but “PARTIAL” is not this rule's frozen verdict. |
| Rule 2: cross-build constructor record | **NOT ESTABLISHED.** Baseline B4/B2 C medians 313.41/331.72 ms beat all comparators without range overlap. Both native ranges overlap; native B4's 405.40 ms median also exceeds v5's 402.42 ms. v5 remains the established cross-build record. |
| Rule 3: guard preservation | Archived tables pass runs/random fallback, singleton and applicable runs-time limits for both products/builds; held-out fallback and singleton counts are zero. |
| Rule 5: marginal-value stop | One held-out run per build; **no unchanged rerun to turn an overlap or miss into a pass**. The receipt's proposed quiet-native verification cannot supersede this condition. A distinct justified implementation can be registered prospectively while preserving v6's verdict. |

Baseline scratch reductions of 682.4/987.1 KiB and census reductions of 69.125%/72.566% remain useful evidence. They do not make the sampled product identical to RePair F1a or v5: retained visits increase by the disclosed 1.38%/5.55%. Baseline C+E still loses against the matched four-lane control. The native VM contention limits interpretation of those timing differences; it does not erase a frozen failure. The original logs and receipt remain untouched.

## Current price and next trigger

The fingerprint has changed since the previous sparse-limits valuation (`68d94c6f...`). A current price still lacks matched production C0/E0 and target E with the actual consumer contract. At readback, PR #1943 (`860844053657d2dd8d2f91803e76a060f41d067a`) for `construction-oracle-lanes-replay` and PR #1903 (`df852fd7fd649616d0c2f5d884225e2cf40c2aa3`) for `ideal-parts-model-renewal` are open. Use those existing acquisitions, not another instrumentation claim. No price can be inferred from their pending implementations.

After faithful phase measurement lands, freeze one matched price cell and measure C0, E0, target E and required g at one default fingerprint. Preserve the distinction in `2026-11-30-f4a-consumer-contract.md`: historical F4a carries offline-discovered direct-write lane offsets; production uses sampled anchors and slabs. Transferring its graph does not transfer its 25.88 ms consumer time. Revisit this valuation only after that dependency changes or a genuinely new receipt arrives. The recurring valuation claim remains open.
