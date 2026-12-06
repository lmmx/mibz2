# Results: physical i9 wall-time transfer screen of #2391 and #2392

Registration: [registration.md](registration.md), frozen before the data.

**The run.**
- Pin: `e62385d9fad31e92b713fea80b89ea12656dbe40` (#2408).
- Machine: i9-10900K, 10 cores × 2 threads, governor `powersave`.
- Timing: started 01:07:38Z and ended 01:17:59Z on 3 December 2026.
- Bundle: `composition-transfer/run-20261203T010743Z.tar.gz` on `evidence` (evidence commit `1d0747fb`), SHA-256 `44439333aad1ee58ca96ee2da9a28dbb1e38250b0d28ed3df15a4d4e2df9e185`, verified on readback.
- Validity: every cell exited cleanly with full-output parity against libbzip2. The checkout was clean at the pin, and no deciding cell is INVALID.

## Verdicts (registration §5)

| composition | verdict | registered next step |
|---|---|---|
| #2391 dense-anchor slab + overlapping pool | **TRANSFERS** | may be proposed for a production port; owes §1–2 and its own §2c pre-merge screen |
| #2392 direct MTF → OpenLF | **REGRESSES** | port blocked pending a scoped repair (Wikidata ×4 at 1T and 4T) |

## Primary cells, Wikidata ×4

Each cell gives the paired median ratio of candidate to baseline elapsed wall time, with the
bootstrap 95% CI and the number of rounds the candidate won (out of 10).

| contrast | 1T | 4T | 8T | 10T | 12T |
|---|---|---|---|---|---|
| `2391-kernel` (V2 dual2inl vs C2, same engine) | **0.928** [0.927, 0.928] 10/10 | 0.946 | **0.962** | **0.969** | 0.971 |
| `2391-composition` (overlap pool + V2 vs barrier C2) | — | 0.692 | **0.713** [0.711, 0.715] | **0.848** [0.845, 0.852] | 0.900 |
| `2392-openlf-1t` (V1 vs C3) | **1.065** [1.064, 1.066] 0/10 HARM | — | — | — | — |
| `2392-composition` (V4 vs C3) | 1.043 HARM | 1.042 HARM | 1.007 | 0.990 | 0.968 |

**Text** (scale 4, the v0.5.24 failure corpus):
- No primary HARM.
- `2391-kernel` is neutral (0.982–1.007).
- `2391-composition` wins from 4T to 12T (0.896–0.934).
- `2392-composition` wins at 1, 4 and 8T and is neutral at 10 and 12T.

## What it shows

1. **#2391's gain is real physical wall time, and most of it is the pool.**
   - The overlapping zero-handover pool alone (`2391-pool-only`, `da:ov:C2` vs `da:bar:C2`) gives 0.741 at 4T, 0.725 at 8T, 0.851 at 10T and 0.904 at 12T.
   - The kernel adds 3–4% at 8–12T and 7.2% at 1T.
   - The advantage narrows past the physical-core count (0.71 → 0.85 → 0.90 from 8 to 12T).
2. **The research pools trail production at high concurrency.**
   - The full #2391 composition beats shipped `BzReader` at 1T (0.821, i.e. 1,059 ms against 1,289 ms) and at 4T (0.931).
   - It is slower at 8T (1.079), 10T (1.180) and 12T (1.227).
   - The research barrier baselines are much weaker than production's scanner/worker pipeline. These ratios measure transfer of the architecture against its matched baseline, not a delivered speedup over master.
   - The lead that most clearly earns a port is the 1T kernel and the overlap principle. A port is judged only by its own screen.
3. **#2392's OpenLF stage loses on real data.**
   - The VM 1T win (0.94–0.97 against C3) came from synthetic Open-regime corpora. On the i9, those same corpora are neutral (`open_low_rn` 1.008, `open_mid_rn` 1.009), and Wikidata regresses 6.5% at 1T and 8.6–22.5% above it (`2392-openlf`).
   - The V4 composition recovers only at 10–12T.
4. **The direct AVX2 MTF component of #2392 does transfer.**
   - `2392-dmtf-control` (C3 vs C1, Forward with direct MTF) wins on Wikidata at every count: 0.972, 0.949, 0.900, 0.857 and 0.872.
   - It carries its known guard regressions: `records` 1.10–1.11, `random` 1.14–1.16, `runs` 1.10 at 1T, `pattern` 1.07–1.26.
   - It is the positive lead from #2392, separable from OpenLF.

## Guards and probe-regime corpora (reported, not deciding)

- **#2391 composition:**
  - Scoped HARM at 8T on `pattern` (1.025) and `runs` (1.061).
  - Wins on `records`, `random` and every probe-regime corpus (0.737–0.891).
  - The `onebyte` cells are INVALID (noisy, about 1 ms decodes).
- **#2392 composition:**
  - No guard HARM.
  - `V1` is HARM on `pattern` at 1T (1.062).
  - `keyed_r13` wins (0.891).

## Next

- **#2391.** A production port proposal is eligible, starting from the V2 dense-anchor kernel and the overlapping handover. The 8–12T narrowing and the shipped-pipeline gap mean the port must be screened at 4/8/10/12T against master.
- **#2392.**
  - OpenLF port blocked: any rescue must remove the 1T/4T Wikidata regression first.
  - Direct AVX2 MTF into the Forward path is a separate, evidenced lead (−3% to −14% wall on Wikidata). Its known guard regressions need repair under §2's trade-off rules.
