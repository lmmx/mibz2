claim: t116-k4-l2-miss-price-queue
by: antigravity
outcome: done
evidence: origin/evidence:t116-k4-l2-miss-price/run-20261212T000003Z.tar.gz (0733b0d1de521b37a214abb67dec4f6fad42ada6, SHA-256 19e3eabf79cab4fd53426d325424548ee71374d3e72092ff858acfc0fff3e374), receipts/bench-t116-k4-l2-miss-price/20261211T235958Z-ec7d6e8b7e1b/
verdict: WITHHELD (core PMU qualification failed; T120 WITHHELD, T124 WITHHELD); K4 wall/pass 246.59 ms

Verified exact-pin physical i9-10900K evidence for `bench-t116-k4-l2-miss-price` (`ec7d6e8b7e1b0d8f591cd1e3486df61acfebb29f`, PR #3039 review `6308515203`, merged `6e2b54eda706`; queue PR #3045 merged `033845f7f2d1`; runner attempt `2026-12-11T23:59:58Z` to `2026-12-12T00:02:29Z`, exit 0).

**Verification and offline reproduction.**
- Tarball SHA-256 matches receipt `19e3eabf79cab4fd53426d325424548ee71374d3e72092ff858acfc0fff3e374`; `commit.txt` matches `ec7d6e8b7e1b0d8f591cd1e3486df61acfebb29f`; `rounds.json` SHA-256 matches `ad69dc9e9d9b5110174e3c59d0c6c9c514d938071503fabf43fe84e1b2cbc4b8`.
- Re-running `research/composition-probes/t116-k4-l2-miss-price-recipe/score.py` offline on the extracted directory reproduced both `score.json` and `outcome.txt` byte-for-byte (`diff -u` zero differences).

**Frozen decision and qualification diagnosis.**
- **T120 (`piece_ip_avx2` / `piece_h7_avx2`):** `WITHHELD`. **T124 (`fill`):** `WITHHELD`.
- **Qualification failure (`disabled-events.json`):** Round-0 `perf record` sampling failed on all six sampled events: `cycles` and `l3_miss` recorded 0 matched walk samples (`< 5000` / `< 1000`, with `8,680,373,451` unresolved cycle weights), while `instructions`, `l2_miss`, `stalls_l2`, and `stalls_l3` hit `PERF_RECORD_THROTTLE`/`UNTHROTTLE` (25–233 throttle events per recording) and were disabled. No walk-isolated inclusive or flat L2-miss price `a` is available; per the frozen stop test, the pin is not retried.
- **Whole-process `perf stat` diagnostics (12/12 rounds, non-attributed across all decode stages, not walk-isolated):** K4 median wall/pass `246.59 ms` `[246.24, 246.99]` (`process_wall_ms` `2031.48 ms` for 8 passes), `2.893B` instructions/pass, `1.330B` cycles/pass (IPC `2.176`, non-stall IPC `2.402`), `15.16M` L2 misses/pass (`1.213x` Callgrind), `125.30M` L2 stall cycles/pass (`9.37%` of cycles, `8.27` cycles/L2 miss, whole-process `a = 19.86` Ir/miss `[19.82, 19.88]`), and L3 hit rate `99.95%` of L2 misses (`l3_miss/l2_miss = 0.00251`, `stalls_l3/stalls_l2 = 0.0491`).

Retired the completed `bench-t116-k4-l2-miss-price` row from `bench/workstation-queue.txt` and closed `t116-k4-l2-miss-price-queue` (`status = "done"`), returning the bounded `WITHHELD` result to `decoder-composition--t116-k4-l2-miss-price-recipe`.

Utility: 2 | Completes exact-pin SHA-256 and offline-reducer readback of returned i9 evidence (0733b0d1), records the PMU throttling/symbol-resolution cause of WITHHELD, retires the completed queue row, and frees an open-claim slot.
