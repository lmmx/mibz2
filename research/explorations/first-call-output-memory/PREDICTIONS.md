# Frozen Predictions & Decision Rules (`explore--first-call-output-memory`)

**Frozen BEFORE compiling or running any `K1`/`K2` kernel timing.**
Pin for staged source: `4d84d9448edd36b86dda62a448cad677af9017c6` (`src/` untouched in repository).
Host: 4-vCPU Intel Xeon KVM VM (`Linux 6.18.65`, 2 MiB L2/core, 38.5 MiB L3, `thp=[madvise]`, `defrag=[madvise]`).
Note: VM results are exploratory screens, NOT i9-10900K measurements.

## Experimental Protocol

- Single staged binary per build: `default` and `jcc32` (`RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'`), verified to have distinct SHA-256 hashes.
- Control: `K0_stock` (unmodified direct route, forced `workers = 4`).
- One fresh subprocess per `(arm, corpus, round)`, rotated arm order per round.
- Rounds: `n = 7` on `wikidata-x4` and `wikidata-distinct-1200`; `n = 5` on `text-x8`, `text`, `random`, `records`.
- **First-call** and **reusable-buffer (pass 1)** suites are run and reported strictly separately.
  - Reusable-buffer suite initializes pass 0 via `try_zeroed` (never `Vec::resize(cap, 0)`) and runs pass 1 over the already-populated buffer without `shrink_to_fit`, `n = 7` on `wikidata-x4` and `wikidata-distinct-1200`, `n = 5` on `text-x8`.
- Statistics: geometric mean of round-paired ratios with 95% Student-t CI.

---

## Kernel 1: `K1_chunked_mpw_128k`

Mechanism: page-aligned 128 KiB `madvise(MADV_POPULATE_WRITE)` issued just ahead of writes inside `Program::emit` and `Buffer::finish` (`RlePlan` / `LiteralCopy` / `SettledCopy`), gated on `shape.capacity >= 16 MiB`.

### Predictions (First-Call, `K1 / K0`)
- `wikidata-x4`: **[0.85, 0.96]** (point **0.91**); peak RSS within ±1.0%; `mpw_fails == 0`.
- `wikidata-distinct-1200`: **[0.89, 0.97]** (point **0.93**); peak RSS within ±1.0%; `mpw_fails == 0`.
- `text-x8` (≥16 MiB gate, 100% `RlePlan`): **[0.90, 1.01]** (point **0.96**).
- Small guards (`text`, `random`, `records`; `<16 MiB` gate, `mpw_calls == 0`): **[0.97, 1.03]**.

### Predictions (Reusable-Buffer Pass 1, Strictly Separate, `K1_reuse_p1 / K0_reuse_p1`)
- `wikidata-x4`, `wikidata-distinct-1200`, `text-x8`: neutral **[0.98, 1.02]** (pages already populated; `MADV_POPULATE_WRITE` is a fast VMA walk no-op, slight syscall overhead).

### Frozen Decision Rule (`K1_chunked_mpw_128k`)
**KEEP** (eligible to nominate as a future i9 test alongside/after `#3871`) iff ALL hold:
1. 100% byte-exact on all 8 corpora (`runs`/`pattern` refuse direct identically and match fallback), 1,000/1,000 seeded malformed mutants match `mibz2::decode` on `Ok(hash)` or `Err(kind, block, bit)`, simulated `madvise` refusal yields `mpw_fails > 0`, `mpw_bytes == 0` and 100% exact output, and `RLIMIT_AS` parity holds.
2. `K1 / K0` 95% CI upper bound `< 0.985` on `wikidata-x4` in **both** `default` and `jcc32`.
3. `K1 / K0` median ratio `<= 0.98` on `wikidata-distinct-1200` in **both** `default` and `jcc32`.
4. No breadth guard (`text-x8`, `text`, `random`, `records`) has 95% CI lower bound `> 1.03`.
5. Peak RSS `<= 1.01 × K0`.

Otherwise: scoped **STOP**.

---

## Kernel 2: `K2_tile_nt_stream`

Mechanism: keep `spell_program_page` unmodified writing into a recycled 64 KiB per-worker L1/L2-hot tile → `crc::update_with` on the hot tile → aligned AVX2 `_mm256_stream_si256` into `dst` (ordinary copy for unaligned `<32 B` head/tail) + single `_mm_sfence()` per block.

### Predictions (First-Call, `K2 / K0`)
- `wikidata-x4`: **[1.03, 1.18]** (point **1.09**, SLOWER — NT stores on unmapped fresh pages pay `#PF` + WC stall + extra tile copy).
- `wikidata-distinct-1200`: **[1.02, 1.14]** (point **1.07**, SLOWER).
- Non-Program guards (`text-x8`, `text`, `random`, `records`): **[0.97, 1.03]** (untouched by `Program::emit` tile path).

### Predictions (Reusable-Buffer Pass 1, Strictly Separate, `K2_reuse_p1 / K0_reuse_p1`)
- `wikidata-x4`: **[0.92, 1.01]** (point **0.96–0.98** on VM — saves DRAM RFO on already-present pages, offset by extra hot-tile copy).
- `wikidata-distinct-1200`: **[0.94, 1.02]** (point **0.98**).
- `text-x8`: neutral **[0.97, 1.03]**.

### Frozen Decision Rule (`K2_tile_nt_stream`)
- **First-call:** **KEEP** only if `K2 / K0` 95% CI upper bound `< 0.98` on `wikidata-x4` in both builds without guard regression; otherwise scoped **STOP for first-call fresh output**.
- **Reusable-buffer (strictly separate):** record as an evidenced reusable-buffer opening iff `K2_reuse_p1 / K0_reuse_p1` median `<= 0.99` in **both** `default` and `jcc32` on `wikidata-x4`; otherwise scoped **STOP on VM too**.
