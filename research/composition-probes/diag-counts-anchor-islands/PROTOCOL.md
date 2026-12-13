# Protocol: Diagonal-Run Sparse-Count Acquisition and Anchor-Rooted Literal-Island Contraction

**Investigation:** `decoder-composition--diag-counts-anchor-islands`
**Mechanisms:** `diagonal-run-quartet-count-acquisition`, `anchor-rooted-island-contraction`
**Base pin:** `origin/master` `ece864ec2f2e1cb136b04d94f495bb9ad0d90455`
**Safety constraint:** `#![forbid(unsafe_code)]` on all new probe modules; zero modifications to repository `src/`, public APIs, or defaults. All builds compile into an isolated scratch copy under `target/diag-counts-anchor-islands/` (`-Copt-level=3 -Ccodegen-units=1`).

## Questions

1. **Q1 (Diagonal-run sparse-count and extent acquisition from already-paid `Runs`):**
   Every step of $I(aa), I(aaa), I(aaaa)$ and $\Psi^1, \Psi^2, \Psi^3$ from $I(aaaa)$ stays strictly inside the diagonal runs $L[r] = F[r]$.
   - Can a single sequential scan over already-paid MTF `Runs` (`records: &[u16]`, `counts: [u32; 256]`) recording *only* diagonal runs $L = F$, followed by active-alphabet targeted scans only on blocks where $I(aaaa) \neq \emptyset$, certify exact output extent (PR #3101) and acquire all exact accepted RLE1 count rows `(r_5, count_val)` before BWT inversion—without dense `L`, without a 15M-run index, and without a dense $\Psi$ table?
   - What is its exact cost against:
     (a) full run-index acquisition (PR #3101 / T7 `count-candidate-route` `Index`),
     (b) shipped `rle::unrle` (AVX2), and
     (c) full-block decode time across all 431 Wikidata blocks (233 Open + 198 non-Open)?

2. **Q2 (Anchor-rooted multi-lane literal-island contraction & reduced-cycle direct emission):**
   By pinning the ~28 accepted count rows `r_5` per block as retained singletons in `Open`'s first pass (using the same `split()` mechanism already used for `orig_ptr`), every accepted count byte lands as the final byte of an edge entering a count-tagged retained row, with zero thick strips spanning a count byte.
   - Selecting anchor set $S = \{\text{mark}\} \cup \{\text{count singletons}\} \cup \{u : |\text{word}(u)| \ge L_{\min}\}$ (plus bounded chain-cap continuations), can unordered $K$-lane parallel contraction ($K \in \{1, 4, 8\}$) of short non-anchor chains construct L2-hot literal islands and a ~10× smaller reduced cycle $\pi_S$ directly from Open's retained graph—without enumerating the full inverse geometry (`Lap`), without `HashMap` interning, and without a 301 MB intermediate programme?
   - Does joint reduced-cycle direct post-RLE1 emission + inline CRC dominate:
     (i) shipped `OpenCells` (`lanes::walk` + dense `rle::unrle` + CRC),
     (ii) uncontracted count-pinned direct 1-pass emission (`Open + DiagCounts + DirectEmit`), and
     (iii) materialising the `#3053` `Tape + Cursor` programme from our contracted islands (`AnchorTape + Cursor::direct_into`) or from the reference `#3053` dense-LF builder (`RefTape + Cursor::direct_into`)?

3. **Q3 (Complete acquisition-to-delivery cost ledger & obligation accounting):**
   Across all 431 Wikidata blocks (209,706,557 pre-RLE1 bytes; 209,700,196 decoded bytes; 233 Open-admitted + 198 non-Open fallback blocks), what is the complete stage-by-stage cost ledger (Huffman/scan, MTF `runs::front`, diagonal-run count/extent acquisition, Open Pass 1 + `endpoint.rs` + wiring, anchor contraction, emission + RLE1 + CRC), what peak working set does each stage require, and which computational obligations actually disappear versus merely move?

## Frozen Exactness & Safety Gates (Must Pass 100% Before Any Timing)

1. **Exhaustive small-word & adversarial count-acquisition suite (`test_exact`):**
   - Every word on binary alphabet `{0, 1}` through length 13 (`16,382` words) and ternary `{0, 1, 2}` through length 8 (`9,840` words), plus 1,000 seeded long-run/overlapping words (`aaaaa`, `aaaabbbb`, `a^260`, zero counts, 255 counts, seam-straddling quartets, malformed truncated `aaaa` at EOF):
     - `diag_counts` matches brute-force text-order RLE1 parse (exact count rows `r_5`, exact count values, exact output length, exact malformed-EOF detection) on 100% of cases.
   - Synthetic & periodic Open blocks (including periodic `abababab`, `aaaaaaaa`, `aaaa\x00` ending at `orig_ptr`, count inside thick strip `extra_gaps > 0`, `wide` blocks, `m < 256` blocks, and malformed streams):
     - Count-pinned Open + Anchor Contraction + Reduced-Cycle Direct Emission + Tape Export all match `mibz2::decode` byte-for-byte on valid blocks and reject malformed blocks cleanly (zero panics, zero infinite loops).
2. **Full pinned Wikidata corpus parity (431 blocks, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`):**
   - Every arm (`Stock`, `DirectOpen`, `AnchorDirect`, `AnchorTape`, `RefTape`) reproduces exact decoded bytes (209,700,196 B, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`), exact per-block CRC-32, and exact per-block length on all 431 blocks.
   - `diag_counts` reproduces the exact 12,030 cyclic quartets, 12,029 accepted count edges, 5,668 count sum, and 209,700,196 exact output extent across all 431 blocks.

## Arms & Measurement Contract (VM Diagnostic — No i9 Extrapolation)

- **Host:** 2-vCPU Intel Xeon @ 2.30 GHz VM (AVX2, PCLMULQDQ), `rustc 1.100.0`, single pinned thread (`taskset -c 0`), `CLOCK_THREAD_CPUTIME_ID` (eliminating hypervisor wall-time descheduling noise) alongside wall ms and peak RSS/scratch bytes.
- **Stage 1 — Structural Census (1 deterministic pass, untimed):**
  Record across all 431 blocks: diagonal runs vs total runs, quartet-bearing blocks, active quartet alphabet sizes, anchor counts and literal-island bytes for `LIMIT ∈ {8, 16}` and `L_min ∈ {4, 8, 16}`, reduced-cycle reduction ratio, and peak per-block scratch memory.
- **Stage 2 — Frozen Paired Timing Grid (7 balanced shuffled rounds, seed `2026121205`, thread CPU time + wall time):**
  - **Q1 count/extent acquisition arms (all 431 blocks, from already-paid `Runs`):**
    - `unrle_shipped`: shipped `rle::unrle` (AVX2) over decoded pre-RLE1 bytes
    - `full_run_index`: full 256-letter run-index build + acquire (T7/#3101 baseline from `Runs`)
    - `diag_extent`: Pass A (diag runs) + Pass B (`I(aaaa)`) + Pass C1 (`r_4`, exact extent & overlap check)
    - `diag_full`: `diag_extent` + Pass C2 (`r_5` exact count rows for Open pinning)
  - **Q2/Q3 end-to-end acquisition-to-delivery arms (all 233 Open blocks + full 431-block hybrid ledger, starting from already-paid `Runs` -> byte-exact post-RLE1 output + CRC-32):**
    - `Stock`: shipped `Open` (`LIMIT=16`, `lanes::walk`) -> pre-RLE1 buffer -> `rle::unrle` -> `crc32`
    - `A_direct`: `diag_full` + count-pinned `Open` (`LIMIT=16`) + uncontracted direct 1-pass post-RLE1 emit + `crc32`
    - `B_anchor_k8`: `diag_full` + count-pinned `Open` (`LIMIT=16`) + 8-lane anchor-rooted literal-island contraction (`L_min=8`) + reduced-cycle direct post-RLE1 emit + `crc32`
    - `B_anchor_l8`: same as `B_anchor_k8` at `LIMIT=8` (matching `#3053`'s thick threshold)
    - `C_anchor_tape`: `diag_full` + count-pinned `Open` (`LIMIT=8`) + anchor contraction -> materialised `#3053` `Tape+Cursor` + `Cursor::direct_into` + `crc32` (measuring acquisition and evaluation separately!)
    - `R_ref_tape`: `#3053` reference dense-LF + HashMap + `Cursor::classify` builder -> `Tape+Cursor` + `Cursor::direct_into` + `crc32` (1 warm pass on 233 Open blocks or full 431 blocks for reference acquisition vs evaluation scale, since dense builder takes several seconds per pass)

## Decision Rules

- **Q1 (Diagonal-run sparse-count acquisition):**
  - Compare `diag_extent / unrle_shipped` and `diag_full / unrle_shipped`, and speedup vs `full_run_index`.
  - `< 0.50` of `rle::unrle` and `>= 5x` faster than `full_run_index`: **PASS — economical pre-inversion count & extent origin without dense Ψ**.
  - `0.50..1.00`: **MIXED — cheaper than `unrle` alone, check total ledger**.
  - `>= 1.00`: **NEGATIVE — acquisition costs at least as much as dense `rle::unrle`**.
- **Q2 (Anchor-rooted contraction vs Stock / Direct / Tape):**
  - Compare total paid CPU (`Acquire + Emit + CRC`) of `B_anchor_*` and `A_direct` against `Stock` (median paired ratio across 7 rounds, `[2nd, 6th]` order statistics) and compare `C_anchor_tape` acquisition cost against `R_ref_tape`.
  - Report separately: (1) how much faster our constructive origin builds the `#3053` `Tape+Cursor` vs `R_ref_tape`, (2) whether joint reduced-cycle direct emission (`B_anchor_*`) beats materialising the tape (`C_anchor_tape`), and (3) whether `B_anchor_*` or `A_direct` beats `Stock` end-to-end on thread CPU and working-set bytes—or if contraction's pointer-chasing cost does not disappear, name the exact irreducible obligation honestly.
- **No i9 claim or workstation queue entry from this VM diagnostic alone.**

## Prospective Rescue Amendment (Frozen After Stage 2 Dissection, Before Rescue Timing)

Stage 2 dissection identified two specific, measurable costs in the initial arms (which remain recorded intact as failed total-CPU challengers against `Stock`):
1. Standalone `diag_full` (94.65 ms CPU) paid a separate Pass A scanning all 15.15M records with `seen[256]` RMWs before `Open` Pass 1 scanned the exact same records with `Slot8` + `thick_rows`.
2. Initial `contract_anchors::<8>` (1,522 ms wall vs `Stock`'s ~570 ms `lanes::walk`) read *two* random-access `m`-element arrays per step (`edges[cur]` and `anchor_id[nxt]`, doubling working set from 905 KiB to 1.81 MiB) and copied 16 B from `inline16` even on 1-byte thin literals (`code < 256`).

**Rescue arms (7 shuffled rounds, seed `2026121299`, same exactness gate & 233 Open blocks):**
- **`R1_fused_direct`**: `construct_fused_pinned` (diagonal runs captured inside `Open` Pass 1 via `Slot8` + `thick_rows`, zero separate Pass A; retained ranks derived via `r5 - thick_before` over thick strips with rare fallback if any count falls in a thick strip) + `emit_direct_rle1` + `crc32`.
- **`R2_tagged_k4` / `R2_tagged_k8` / `R2_tagged_k12`**: `construct_fused_pinned` + `contract_anchors_tagged::<K>` (`ANCHOR_BIT = 1 << 31` packed directly in `edges[u]`, single `edges[nxt]` load per step, zero `anchor_id[nxt]` inner-loop lookups, fast 1-byte `code < 256` literal path) + `emit_contracted_direct` + `crc32`.
- **`R2_tagged_tape`**: `construct_fused_pinned` + `contract_anchors_tagged::<8>` + `export_island_tape` + `eval_into` + `crc32` (pricing our fastest `#3053` tape origin vs `R_ref_tape`).

**Rescue decision rule:** Report exact paired CPU ratios vs `Stock` and vs initial `B_anchor_k8`/`C_anchor_tape`. If `R2_tagged_*` still trails `Stock` on total paid CPU, record the exact irreducible obligation (chasing 26.57M edges to build islands + 2.49M reduced-cycle steps vs `lanes::walk` chasing 26.57M edges directly into output) as a clean negative result on total 1T CPU while quantifying the exact speedup over `#3053`'s dense tape origin.

