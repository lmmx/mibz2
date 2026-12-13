# Protocol: Sparse-Checkpoint Regenerable Collective Tour & DAG-Preserving Short-Word Deduplication Bypass

**Investigation:** `decoder-composition--checkpoint-regenerable-tour-short-dict`
**Mechanisms:** `sparse-checkpoint-regenerable-collective-tour`, `dag-preserving-short-dedup-bypass`
**Base commit:** `e0a024fd5c41d76ceeba93619af1cecf7bfdaf2d` (`origin/master`)
**Draws on:**
- `e0a024fd5c41d76ceeba93619af1cecf7bfdaf2d:research/composition-probes/flat-spelling-tour-factorial` (PR #3072)
- `e0a024fd5c41d76ceeba93619af1cecf7bfdaf2d:research/composition-probes/pool-vs-reader-regime` (PR #3070)
- `e0a024fd5c41d76ceeba93619af1cecf7bfdaf2d:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md` (Seat D)

## 1. Bounded Question

Can a **zero-tape (`~4–16 KiB` L1d-resident) sparse-checkpoint regenerable collective tour** (high-MLP branch-free pure-chase Pass A recording only one `u32` edge checkpoint per `Q`-step quantum + cycle-ordered fixed-quantum 8-lane collective Pass B spelling sequentially via one monotonic cursor directly into `out` with zero 4 KiB slabs, zero chunk permutation, and zero backward tail shift) composed with **DAG-preserving short-word deduplication bypass** (preserving Open's `43.5 KiB` L2-resident lazy `LONG` DAG and `39.2%` `LONG` `Dictionary::contents` deduplication while eliminating expensive `spelling_hash` + `contents` probing on short `<= 16 B` bands) preserve `Flat × Tour`'s CPU synergy while eliminating both `Tour`'s `2.22 MB/worker` tour tape and `Flat`'s `512 KiB/worker` spelling bloat inside the actual public decoder (`seq`, `BzReader`, and `decode_pooled`)?

## 2. Safety & Exactness Contract (Hard Pre-Timing Gate)

1. **`#![forbid(unsafe_code)]`** in all overlay modules and drivers; **zero edits to repository `src/`**. All builds compile in an isolated scratch directory `target/cp-tour/build/` with `-Copt-level=3 -Ccodegen-units=1 -Clto=fat`.
2. **Edge & Malformed-Input Suite (`test_edge`):** Every arm must match stock `mibz2` byte-for-byte on 11 valid edge/stress streams (empty, 1-byte, single-run, alternating, Fibonacci 500k, periodic mixed levels 1 & 9, doubling 880k, random 300k, all-256-byte, multi-stream) and match Ok/Err identically on 45 truncated/corrupted/bit-flipped streams across `seq`, `bz_w2`, and `pool_w2`.
3. **Full Pinned Wikidata Exactness:** Every arm must decode pinned `wikidata.bz2` (`SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196 B`; `×4` = 1,724 blocks, `838,800,784 B`, fold `2207528678264994632`) byte-for-byte identical to `wikidata.raw` (`SHA-256 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`) across every tested route before any timed comparison is scored.
4. **Engagement Invariants:** Exact Open admission parity (`233` blocks on `×1`, `932` blocks on `×4`), `0` silent pool fallbacks, `0` uncounted fallback walks unless explicitly recorded.

## 3. Experimental Stages & Frozen Decision Rules

### Stage 0 — Structural Census & Parameter Screen (`seq` ×4, 5 balanced rounds + quiet stage dissection)
Screen `CpTour` geometry (`Q ∈ {32, 64, 128}`, `KA ∈ {8, 12}`, `N ∈ {64, 96}`) and short-word dictionary bypass (`SD0` no short dedup, `SD1` `pairs`-only short) alongside unmodified `U`, same-binary control `C`, reference `T` (96-anchor `2.22 MB` tape), and reference `FT` (`Flat + Tour`). Measure exact stage timings (`Pass1`, `Induce`, `Wire`, `Walk = PassA + PassB`), peak per-worker retained capacities (`tour/cp`, `spelling`, `inline16`, `edges`), `schedstat` CPU ns, process CPU ticks, `VmHWM`, and `minflt`.

### Stage 1 — Matched Multi-Route Public Decoder Factorial (`seq`, `bz_w1`, `bz_w2`, `bz_w3`, `pool_w1`, `pool_w2`, `pool_w3`, 7 balanced randomized rounds)
Compare selected best `CpTour` (`CP`), `ShortDict` (`SD`), their composition (`CP_SD`), `CP_F` (`CpTour + Flat`), and `T_SD` (`Tour + ShortDict`) directly against unpatched `U`, same-binary control `C`, and reference `T` / `FT`.

### Stage 2 — Bounded Rescue (if Stage 0/1 exposes a clear physical bottleneck)
If `CP`'s second `edges` pass (`Pass A + Pass B`) costs more CPU than it saves vs `C` or `T`, test a materially different bounded rescue (e.g., adaptive L2-budgeted zero-fragmentation flat-cache hybrid or 2-step/super-step Pass A / Pass B refinement) under the same exactness and memory gates before final verdict.

### Frozen Decision Rules
- **R1 (Zero-Tape `CpTour` Viability):** `CP` beats unpatched stock `U` and control `C` on paired process CPU (`CP/U <= 0.97` and `CP/C <= 0.96` on `seq` and `bz_w2/w3` or `pool_w2/w3`, winning >= 5/7 rounds) while keeping per-worker tour memory `<= 32 KiB` (`<= 1.005×` `VmHWM` vs `C`, vs `T`'s `2,168 KiB`).
- **R2 (DAG-Preserving `ShortDict` Rescue of `Flat`):** `SD` beats `C` on `Open Induce` without regressing `lanes::walk` (`SD/U <= 0.985` CPU on `seq`, `spelling <= 96 KiB` = stock, `0` overflows) and retains/compounds gain under `Tour`/`CpTour` (`T_SD` vs `T`, `CP_SD` vs `CP`) without `Flat`'s `+416 KiB` spelling bloat.
- **R3 (Hardware Escalation Gate):** Queue an i9 physical run ONLY if a zero/low-RSS (`<= 1.02×` `VmHWM` vs `C` at `w3`) composed arm clearly beats unpatched stock `U` (`<= 0.95×` process CPU on `seq` and parallel routes) with clean exactness; otherwise record an honest `SCOPED STOP` or `PARTIAL` with exact mechanism attribution and zero production `src/` edits.

## 4. Budget
- Wall-clock budget: <= 60 minutes total for Stage 0 + Stage 1 + any justified Stage 2 rescue and full verification.
- Zero physical i9 runs queued during exploratory screening.
