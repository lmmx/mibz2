# Protocol: Open First-Pass Construction, Interval Layout & Output-Buffer Lifetimes

- **Investigation:** `decoder-composition--open-first-pass-construction`
- **Programme:** `decoder-composition`
- **Mechanisms:** `l1-staged-non-aliasing-flat-outq`, `zero-zerofill-out-lifetime`
- **Base commit (`origin/master`):** `4d9f74d8508caa282f78a20bf35868e036936a99`
- **Draws on (provenance):**
  - `c4c9d7e69441f0af8e40f92f492a43cf1074b561:research/inverse-floor/dec15/README.md` (Persistent III fast-pool profile: Open first pass 433 ms, induced 205 ms, spelling 192 ms, chase 109 ms, wire 79 ms)
  - `f6c71f8d17e2b7fbe02fc374eeb78326b32c07b6:research/foundations/checkpoint-20261215/record/249-budget.md` (Persistent II stage budget: spelling 18.9%, first pass/other inversion 13.3%, endpoint 15.1%, tour 8.8%, wire 5.0%)
- **Safety:** `#![forbid(unsafe_code)]` across all new/modified research code. Zero edits to repository `src/`, `Cargo.*`, or workstation queue files. All arms are built as isolated overlaid trees under `target/`.

## 1. Question

On the current fastest OSF whole-output pool (`src/open.rs`, `src/open/outq.rs`, `src/open/endpoint/out_scratch_flat.rs`, `src/open/out_tail_tour.rs`, `src/pooled.rs`), Open's first pass (`construct_first_slot8` plus `records_injective` and `out.resize(n + INLINE, 0)`) accounts for ~41% of Open's inverse span (433 ms vs 109 ms tour chase and 79 ms forward wiring in Persistent III's 4-worker pool profile).

Why is Open's first pass 4× slower than the pointer-chasing tour and 5.5× slower than forward wiring, and can a materially different queue/interval representation and output-buffer lifetime — avoiding 256-way power-of-2-aliasing 2 KiB scatter (`STRIDE = 1024`, `2048 B`), redundant 32-byte `write_iota16` partial-line traffic, wasted 2 KiB chunks for rare bytes, redundant `records_injective` scans, and repeated `out` zero-fill — substantially cut paid Pass 1 + Wire and whole-reader wall/CPU time without regressing SIMD forward wiring (`fill_fwd_overlap`) or adding per-worker RSS?

## 2. Distinction from Prior Dead Ends & Active Holds

- **Escapes `#1059` (`run-encoded OutQ32 ((m<<4)|(w-1))` STOP):** `#1059` cut Pass 1 by −20.7% but destroyed SIMD `vpmovzxwd` sequential wiring in `Reader::wire` (+94..+118 ms). Every queue arm here preserves contiguous `u16` rank slices for SIMD `fill_fwd_overlap`, or tests explicit vectorized/iota-register wiring on interval streams rather than scalar unpacking.
- **Escapes `OutQ16` chunk shrinking (`496/512`, `240/256` STOP):** Shrinking chunks alone kept 256-way power-of-2 scatter while quadrupling `push_slow` calls. Here we test (a) coprime cache-line stride (`gcd(stride_lines, 64) == 1`) breaking L1d set-0/set-32 & 4K aliasing at zero extra `push_slow` frequency, (b) L1-resident write-combining staging (`8–16 KiB` stack/dead-`edges` working set, flushing aligned 32 B / 64 B lines to `out` and keeping rare bytes out of `out` completely), and (c) exact contiguous-bucket flat `OutQ` (zero chunks, zero `Spill::next`, zero `cursor_refill`, +200 KiB more dead tail for OSF `FlatSlice`).
- **Distinct from active holds:** Peer 1 (`bwt-interval-rle1-tilecrc-spell`) owns BWT-interval RLE1 discovery and tile-CRC spelling; Codex (`whole-spare-prefix`) owns caller-returned whole-`Vec` prefix initialization; Persistent II (`paired-gap-endpoint`) owns endpoint matching; Persistent III (`osf-page-settlement`, `whole-pool-parallel-copy`) owns page-level RLE1 settlement and parallel copier assembly.

## 3. Experimental Stages & Candidate Arms

### Stage 0 — Structural Census & Causal Micro-Attribution (Pinned `wikidata.bz2`, 233 Open blocks)
Before choosing implementation refinements, measure exact structural distributions and fine-grained CPU (`CLOCK_THREAD_CPUTIME_ID`) + wall splits across all 233 Open blocks of canonical `wikidata.bz2`:
- Thin-run width histogram `w = 1..=16`, total runs, total retained `m`, thick strips `ns`, active bytes per block, bytes with `thin[a] < 16` / `< 32`, `OutQ16` chunk count vs `2 * m` ideal bytes (wasted chunk slack), `push_slow` frequency, `FlatSlice` fallback rate, and `evacuate_to_edges` frequency/bytes.
- Fine-grained timing attribution inside Open: `out.resize`, `records_injective`, `construct_first_slot8`, `induced_out_scratch_flat` (formation / elimination / seal), `wire_fwd_edges`, `run_out_u16_v2`, `spell_out_u16_v2` (incl. `evacuate`), and `unrle_in_place`.

### Stage 1 — Isolated & Paid-Decoder Screen (Wikidata ×1 and ×4)
Compare against **C0 (unmodified shipped OSF baseline)**:
- **A1 (Coprime Anti-Aliased Stride `OutQ16`):** Change `STRIDE` from `1024` (`2048 B`, 2-set L1d aliasing + 4K aliasing) to `1056` (`2112 B = 33 × 64 B`, `gcd(33, 64) == 1`) with identical `CHUNK = 1008` and identical SIMD `fill_fwd_overlap`.
- **A2 (L1-Resident Write-Combining `OutQ16` + Rare-Byte Zero-Chunk Residency):** Stage per-byte thin ranks in an L1-hot buffer (`256 × 16` or `256 × 32` `u16`s, `0 B` permanent extra RSS), flushing aligned 32 B / 64 B lines to skewed `out` chunks only on fill; rare bytes (`thin[a] < 16/32`) stay in L1 and allocate zero chunks in `out`.
- **A3 (Exact Contiguous-Bucket Flat `OutQ` — Zero Chunks, Zero `Spill::next`, Zero `OutQMeta`):** Pre-count `thin[256]` (in a fast linear scan of `records` or fused with `runs::front_compact`), compute exact contiguous bucket offsets `start[a]` in `out[0..2*m]`, populate via L1 write-combining or 2-level 16-bucket coarse radix, and wire directly from single contiguous `&[u8]` slices per byte with SIMD `fill_fwd_overlap`.
- **A4 (Zero-Zero-Fill Monotonic `out` Lifetime + O(256) Injectivity Check):** Eliminate repeated `out.resize(n + INLINE, 0)` zero-filling on recycled buffers and replace the `O(records.len())` `records_injective` pass with an `O(256)` check on `seq_to_unseq` (when routed through `Runs`).
- **A5 (Interval-Direct / Composed Rescue):** Based on Stage 0–1 physical attribution, compose winning mechanisms and evaluate whether an interval-level or coarse-bucket direct representation (or discharging freed dead-tail / literal-only obligations) delivers additional paid speedup.

## 4. Exactness, Safety & Confirmation Contract

- **Corpora:**
  - Canonical `wikidata.bz2` (`431` blocks, `11,854,933 B`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; decoded `209,700,196 B`, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
  - `wikidata_x4.bz2` (`1,724` blocks, `838,800,784 B`).
  - Synthetic guards: non-injective `seq_to_unseq`, multi-epoch (`m > 65536`), `m = 900,000` overflow/dense cap fallback, single-byte runs, text/random/pattern streams, and malformed inputs (`BadOrigPtr`, `RunUnfinished`, `BlockCrc`, `Truncated`).
- **Exactness Gates (before any timed score):**
  1. Edge-for-edge `edges[0..m]` equality on all 233 Wikidata Open blocks vs unmodified shipped OSF.
  2. Full byte-for-byte SHA-256 parity on `wikidata.bz2` and `wikidata_x4.bz2` through the full `decode_pooled` and `BzReader` consumers.
  3. Full `cargo test --lib open::` pass on the overlaid winning candidate.
  4. Malformed-input parity on all error kinds.
- **Measurement & Dual-Build Discipline:**
  - Paired alternating randomized rounds (`n >= 9` screen, `n >= 16` confirmation) on matched `--release` (`opt-level = 3, codegen-units = 1, lto = "fat"`), plus `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch-fused+jcc+jmp`) confirmation of the winner.
  - Record absolute ms, geometric mean ratio with 95% paired t-interval, win/loss count, per-stage CPU/wall, minor faults, and peak RSS (`VmHWM`).
  - Explicitly distinguish VM 2-vCPU evidence from physical i9-10900K claims; no i9 speedup is claimed from VM timings.

## 5. Frozen Decision Rule & Budget

- **VM PAID WIN:** Paired whole-reader geometric mean wall AND CPU ratio `<= 0.960` vs unmodified shipped OSF baseline (`95%` paired interval wholly `< 0.990`) in both default and `JCC-32B` builds, peak RSS `<= 1.02×`, `100%` exactness & malformed parity, `0` new `unsafe`.
- **STAGE WIN / PARTIAL:** Resolved stage speedup (`<= 0.80×` on Open Pass 1 + Wire, interval wholly `< 0.95`) with smaller or noise-bounded whole-reader gain (`< 1.00`) — preserve exact measurements, causal explanation, and next action honestly.
- **STOP / SCOPED OBSTRUCTION:** No candidate improves paid Pass 1 + Wire or whole-reader wall/CPU without regressing RSS — record the exact measured obstruction and stop.
- **Finite Budget:** `<= 60 min` elapsed wall, `<= 25 min` VM compute, `0` workstation queue spend.
