# Branchless balanced move structure on the derived run-coded column

**Target / lever:** a Nishimoto–Tabei move structure over the bands of the derived column on
`A = I(top_3gram) ∪ {orig_ptr}` (the bands of the [derived-column routing receipt](2026-12-06-derived-column-routing.md)),
whose `d = 1`-balanced per-band record carries its destination band and both fast-forward
bounds, so the next band is `dest + [r' ≥ b1] + [r' ≥ b2]`: one dependent load per anchor,
no rank, no branch.

**Verdict (frozen [registration](../../../research/permutation-product-probes/derived-move-branchless/registration.md), 116 held-out Wikidata blocks, all four cells VALID):**
- **G2 PASS — the byte-passing variant beats the incumbent.** `move_d1_p64` (one packed
  `u64` per band, `7,937,304 B` = `0.701×` packed edges) runs warm at `0.910×`/`0.854×`
  (baseline/native) and cold at `0.955×`/`0.930×` of `derived_select_rle_u8`.
- **G1 FAIL — the gap to packed edges is narrowed, not closed.** Same runs: `p64` warm
  `1.365×`/`1.215×` packed edges against the incumbent's `1.500×`/`1.422×` (this 4-vCPU
  container shows a larger incumbent gap than the `1.17–1.21×` of the 2-vCPU receipt; only
  same-run ratios are used). Cold `1.150×`/`0.998×`.
- **Byte cost of balancing.** `d = 1` needs `B = 1.328 r_D` bands (`984,452` vs `741,399`);
  the 10-byte unpacked layout therefore fails the `≤ 0.75×` gate (`0.870×`) although it is
  marginally faster warm. Packing into 64 bits (15-bit rows, 14-bit codes, 5-bit second bound
  offset with extra splits; `B = 1.337 r_D`) passes. The incumbent remains smaller (`0.516×`).
- **Mechanism separation at identical bytes.** On the actual walk 35.5% of steps fast-forward
  (`0/1/2` = 64.5% / 31.4% / 4.1%); the same record with branches is `1.77×`/`1.60×` the
  branchless one, and the classical unbalanced looping move structure (`ff_max = 838`) is
  `6.3–6.7×` packed edges. Branchless selection is what makes a move structure competitive here;
  it explains why the earlier looping `d = 2` witness on this anchor set was `1.76–1.93×`.
- **Stage 2 (frozen addendum): INCONCLUSIVE.** Storing the bounds in source coordinates so the
  compares read the old row in parallel with the add gives paired `0.947`/`0.951` against
  `p64` warm (threshold `0.95` in both), i.e. about 5% directionally; cold cells VOID.

Representation-only prebuilt consumer witness. No constructor cost is charged (the bands come
free from `v4d`, PR #2519; balancing is an offline worklist pass, untimed), no decoder,
`src/`, bench or catalogue change.

## Pins

- Registration `6d1905af` (frozen before code); Stage 1 code `f9badf24`; Stage 1 results and
  Stage 2 addendum frozen `eb92ee17`; Stage 2 code `8ba4fb7b`; receipt base `8ba4fb7b`.
- Crate: [`research/permutation-product-probes/derived-move-branchless/`](../../../research/permutation-product-probes/derived-move-branchless/)
  (`#![forbid(unsafe_code)]`, clippy `-D warnings` clean); raw per-repeat TSVs, logs, census,
  `env.txt` and `data/SHA256SUMS`; append-only record `INVESTIGATION.md` (includes the
  pre-timing balancer deviation: batch passes → worklist).
- Corpus `wikidata.bz2` SHA-256 `82f65ace…c29915` (rebuilt from `origin/bench-data`; the
  build's lbzip2 cross-check was shimmed by `bzip2 -dc`, the libbzip2 oracle and corpus hash
  bind). 4-vCPU Xeon @ 2.30 GHz container, `taskset -c 0`, 7 interleaved order-reversed repeats.
  Baseline run 1 cold cell VOID (`1.283`), retained; registered retry VALID.
- Exactness: 225/225 synthetic (periodic, multi-cycle, all primary-row cases, poison prefill),
  928/928 held-out decodes, exhaustive per-row `FL_D`/band check for every arm and block.

## Smallest distinct next questions

- The remaining warm gap is ALU on the critical path after one load, not memory: can a coarser
  balancing (`ff ≤ 1`, one compare) be made to terminate with bounded growth, and does its
  band inflation stay inside the byte gate?
- Pricing `d = 1` balancing inside the paid constructor (`v4e`), since the bands are already a
  by-product; the worklist touches `~0.33 r_D` splits.
