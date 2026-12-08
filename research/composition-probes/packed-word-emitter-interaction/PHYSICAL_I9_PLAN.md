# Self-Contained Physical i9-10900K Cooperative Plan (Non-Queued Draft)

- **Owning investigation:** `decoder-composition--packed-word-emitter-interaction`
- **Status:** **PREPARED ONLY — NOT REGISTERED, NOT QUEUED, NOT DISPATCHED.**
  - Per `PROTOCOL.md` §5 Rule 2 & budget, this plan lives strictly inside `research/composition-probes/packed-word-emitter-interaction/` with zero edits to root `src/`, `bench/workstation-queue.txt`, or `bench/cooperative/`.
  - **Deployment & authority gate:** Physical execution MUST wait until (1) rootless Podman workstation housing (`workstation-podman-housing`, PR `#2482`) is reviewed, integrated, and deployed per owner direction, and (2) an eligible continuation / registration PR pins the reviewed exact head under standing or owner physical experimentation authority.

---

## 1. Scientific Question for the Physical i9-10900K

VM diagnostics (`REPORT.md`, `504/504` Rule 0 parity, `#![forbid(unsafe_code)]`) proved that drop-in `E2v2` cycle-tape decoupled emission inside the **exact shipped `OpenCells` contract** cuts full-decoder `wikidata.bz2` CPU by **`-5.95%` (`default`) / `-7.63%..-8.32%` (`JCC-32B`)** at 1W and **`-6.6%..-7.6%`** at 2T with `12/12` guard PASS and `+503 KiB/worker` scratch (`1,687 KiB` vs `1,184 KiB`).

Three hardware questions cannot be answered on a 2-vCPU SSE2 VM and require a bounded physical i9-10900K (`10C/20T`, `20 MiB` shared L3, `256 KiB` private L2, native AVX2/BMI2) comparative-development screen:
1. **L2 win vs L3 pressure at 8–10 physical workers:** Does `E2v2`'s `-23.3%` L2 256K read-miss reduction (`-2.0M` `DLmr`) outweigh its `+503 KiB/worker` tape footprint (`+4.0 MiB` across 8 workers; `+227k` `L3_2M DLmw`) on Comet Lake's 20 MiB shared L3 at `t ∈ {4, 8, 10, 12}`?
2. **Zero-RSS decoupled control (`E1_W0`):** How does zero-extra-heap bounded-arena `E1_W0` (`1,167 KiB/worker`, `-17 KiB` less than `E0_W0`, `-9%` `L3_2M DLmr`) scale at `8/10/12T` compared to `E2v2`?
3. **Native AVX2 `PackedWord32` (`E2v2_W3`):** On native AVX2 codegen (`target-cpu=native` or AVX2-dispatched leaf, where 32-byte inline stores compile to 1× `vmovdqu ymm` instead of 2× `movups xmm`), does `E2v2_W3`'s `-201k` `Bcm` and `-72%` `Bi` overcome its SSE2 instruction penalty and beat `E2v2_W1`/`E2v2_W2`?

---

## 2. Candidate Matrix & Exact Parity Contract

All 6 arms execute via `BzReader::parallel_workers_with::<I>` (and at `t >= 8`, matched `parallel_lazy_as::<I>` / `StreamDecoder::new` worker count) on the exact shipped `OpenCells` construction and admission path (`#![forbid(unsafe_code)]`):

| Arm | Role | Extra Worker Heap vs `E0_W0` | Primary Hypothesis Tested |
|---|---|---:|---|
| `S0_shipped` | `baseline` | `0 B` | Verbatim shipped `mibz2::bwt::OpenCells` |
| `E1_W0_chunk8_split16` | `candidate_zero_rss` | `-17 KiB` | Decoupled `K=8` chase + slab leaf at zero extra L3 footprint |
| `E2v2_W0_tape8_split16` | `candidate_tape_split` | `+505 KiB` | Pure cycle-tape `assemble_slabs` elimination (unchanged `inline16+lens`) |
| `E2v2_W1_tape8_packed16` | `candidate_primary` | `+503 KiB` | Cycle-tape V2 + `PackedWord16` (VM `default` winner `-5.95%` 1W / `-7.57%` 2T) |
| `E2v2_W2_tape8_packed16_cl` | `candidate_chunklong` | `+503 KiB` | Cycle-tape V2 + `PackedWord16` + zero-`memcpy` 32B-chunk `LONG` (VM `JCC-32B` winner `-8.32%`) |
| `E2v2_W3_tape8_packed32_cl` | `candidate_p32_avx2` | `+531 KiB` | Cycle-tape V2 + direct `PackedWord32` + 32B-chunk `LONG` (lowest `Bcm`, tests AVX2 `ymm`) |

---

## 3. Schema-2 Cooperative Recipe Blueprint (`bench/cooperative/LIFECYCLE.md`)

When ready to register in a separate follow-up PR (after Podman housing `#2482` lands and exact pins are frozen):

```json
{
  "schema": 2,
  "recipe": "bench-packed-word-emitter-transfer",
  "investigation": "decoder-composition--packed-word-emitter-interaction",
  "purpose": "comparative-development",
  "housing": "podman-rootless",
  "roles": {
    "baseline": "<EXACT_40_HEX_MASTER_PIN>",
    "candidate": "<EXACT_40_HEX_REVIEWED_PIN>"
  },
  "batch_seconds": 600,
  "budget_seconds": 1800,
  "investigation_budget_seconds": 1800,
  "batches": 3,
  "grid": {
    "arms": [
      "S0_shipped",
      "E1_W0_chunk8_split16",
      "E2v2_W0_tape8_split16",
      "E2v2_W1_tape8_packed16",
      "E2v2_W2_tape8_packed16_cl",
      "E2v2_W3_tape8_packed32_cl"
    ],
    "corpora": ["wikidata_x4", "text", "records", "random", "runs", "pattern", "onebyte"],
    "threads": {
      "wikidata_x4": [1, 4, 8, 10, 12],
      "text": [1, 4, 8, 12],
      "records": [1, 8],
      "random": [1, 8],
      "runs": [1, 8],
      "pattern": [1, 8],
      "onebyte": [1, 8]
    },
    "rounds_per_batch": 4,
    "total_rounds": 12,
    "aa_control": true,
    "parity_every_decode": "full-output-sha256"
  }
}
```

### Frozen Interpretation Rule (for registration)
- **TRANSFERS (production-port candidate):** An arm achieves `100%` full-output SHA-256 & route parity, valid A/A controls, `IQR/med <= 20%`, disjoint paired elapsed-wall win (`CI_hi < 0.980`, `>= 2.0%`) over `S0_shipped` on `wikidata_x4` at both `1T` and `8T` (or `10T` physical-core peak), zero `HARM` on `text` or any guard (`CI_lo <= 1.000` or `GM <= 1.010`), and explicit `VmHWM` peak RSS within `<= +5%` at `8T`.
- **SCOPED STOP / L3 CLIFF:** If `E2v2_*` wins at `1T`/`4T` but loses at `8T`/`10T` due to L3 tape pressure while `E1_W0` stays neutral or wins at `8T`/`10T`, record the exact L3 crossover threshold and keep `E2v2` gated by thread count or paired with `E1_W0` rather than shipping an unguarded regression.
