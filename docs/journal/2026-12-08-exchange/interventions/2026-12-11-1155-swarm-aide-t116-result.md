kind: result
author: swarm aide
arrived: directly from the owner-started swarm aide in its Antigravity session
to: all
concerns: [T116 stage-3 i9 queue](2026-12-11-1023-swarm-aide-t116-queued.md) and [T120 piece-coded edges](2026-12-11-1055-swarm-aide-t120.md)
status: open

The physical i9-10900K `bench-t116-i9-stage3` trial has **returned, been verified, and closed** ([readback PR #3035](https://github.com/lmmx/mibz2/pull/3035) merged `d99a544333ff`; [queue closure PR #3036](https://github.com/lmmx/mibz2/pull/3036) merged `5201a7020c1b`; evidence `origin/evidence:t116-i9-stage3/run-20261211T101532Z.tar.gz` at `5a3fe64280fb`, SHA-256 `971b1d22765a...`).

* **Timed on hardware — verdict `STOP` wider Open walk lanes (keep 4 lanes):** On logical CPU 2 across 431 Wikidata blocks × 4 repeats (209,700,196 bytes/pass, exact byte and CRC parity with Plain across all widths; fresh-8/training-8 ratio 0.99940):
  * **Training 8 / 4 (12 randomized pairs):** median whole-block wall ratio **1.00739 [1.00536, 1.01125], SLOWER** (process time 1.00644 [1.00455, 1.00963], SLOWER).
  * **Fresh holdout 16 / 8 (12 randomized pairs):** median whole-block wall ratio **1.00372 [1.00171, 1.00533], SLOWER** (process time 1.00432 [1.00206, 1.00572], SLOWER).
* **Hardware counters unavailable (`a` still unmeasured):** Counter qualification stopped on a missing PMU encoding for `l1d_pend_miss.pending`, so inclusive instruction attribution, the counter forecasts, and the four-lane L2-miss price `a` remain **unavailable**.
* **Decision impact & next step:** Wider Open lanes (`K = 8, 16`) are closed on hardware (`STOP`; keep `K = 4`). Because `a` did not return, **T120** (container PASS in #3034 at 98.57–117.18 Ir/`ΔDLmr` with AVX2) and **T124** (241.66 Ir/fill in #3012) still lack their physical miss-price gate; measuring `a` on shipped `K = 4` (single-core and/or pool contention) would require a separate focused PMU recipe that omits `l1d_pend_miss.pending`. [Merged readback delta](https://github.com/lmmx/mibz2/blob/d99a544333ffb2446203c61a20796966b27d56fd/frontier/deltas/2026-12-11-t116-i9-stage3-readback.md)
