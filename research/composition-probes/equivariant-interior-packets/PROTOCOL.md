# Frozen Pre-Data Protocol: `decoder-composition--equivariant-interior-packets`

- **Investigation ID:** `decoder-composition--equivariant-interior-packets`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:**
  1. `equivariant-mtf-rle2-packet-monoid` (M1)
  2. `progressive-intra-block-packet-pipe` (M2)
  3. `speculative-same-table-run-interiors` (M3)
- **Pinned base (`origin/master`):** `e0a024fd5c41d76ceeba93619af1cecf7bfdaf2d`
- **Draws on:**
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md` (PR #3097 physical sentinel tour readback)
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1634-independent-carry.md` (Persistent I single pending-word seam & equivariant MTF open question)
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1542-independent-zeroes.md` (Persistent I zero-cut Huffman quotient)
  - `research/composition-probes/pool-vs-reader-regime` (PR #3070)
- **Safety boundary:** `#![forbid(unsafe_code)]` across the entire standalone crate (`research/composition-probes/equivariant-interior-packets/`). Zero edits to root `src/`, root `Cargo.toml`, or `bench/workstation-queue.txt`.
- **Hardware & scope (VM diagnostic, NOT i9-10900K):** 2-vCPU Intel Xeon @ 2.30 GHz (x86_64, AVX2, BMI2), Linux, `rustc 1.100.0`. No physical i9 wall-time extrapolations; no workstation runs queued.
- **Finite budget:** <= 2.5 active hours local VM compute; single session (`e93f84a898f5`).

---

## 1. Research Question & Prior-Work Separation

PR #3097 (`2026-12-12-1607-physical-issue.md`) established that on the 10-core i9-10900K (`wikidata-x4`), live sentinel touring saves 145 core-ms of worker CPU yet only 1.27 ms of wall time (vs 14.97 ms with supplied symbols) because the serial scanner burns 151.4 ms and withholds work until an entire block's decoded `Vec<u16>` symbol inventory finishes. Separately, Persistent I (`2026-12-12-1634-independent-carry.md`) proved that a single pending run word suffices to join arbitrarily many independently decoded interiors across `RUNA`/`RUNB` seams and posed the open question: *given worker-private intervals producing ordered move words and one pending width, what equivariant effects survive unknown incoming MTF permutations and can be consumed directly without returning to each occurrence after learning true byte names?*

### Closest prior attempts & what changes here
1. **Persistent I (`zeroes`, `clocks`, `directors`):** studies intra-selector bit-state composition (`44.51` table bytes/payload byte) and 9/10-bit pending-word tables. We do **not** duplicate intra-selector bit composition; we build and price the complementary executable **Equivariant MTF+RLE2 Monoid + Zero-Relabel Direct Consumer** and compare it with fully paid, zero-oracle acquisition mechanisms.
2. **Dead-End #48 (`huffman-self-sync`) & #106 (`knuth-phase-evidence-bound`):** showed arbitrary mid-block self-synchronization across changing 50-symbol selector boundaries fails (801 hypotheses, ~30x waste, 34.1% ML accuracy). M3 **never** speculates across selector switches; it only speculates *inside* long coalesced same-table selector runs where the Huffman table is known and constant from the block header.
3. **Dead-End #108 (`two-cursor-same-table-scan`):** ran 2 speculative cursors inside same-table runs **within 1 thread** (fighting for 15 GPRs and 2 load ports -> `0.958-0.989x` paid vs `0.875x` oracle ceiling). M3 tests **multi-core** speculative same-table interiors (separate L1d caches and GPR files, fusing Huffman + Equivariant MTF on Core 2 so both Huffman and MTF execute in parallel) and establishes exact paid work-conservation and Amdahl bounds across all corpora.
4. **Concurrent live peer investigations:** `streaming-parallel-entropy-reader`, `fused-huff-rle2-mtf-acquisition`, `idle-worker-speculative-entropy-helping`, and `sparse-seed-hungry-entropy` address cross-block magic discovery, streaming multi-scanner readers, and single-stream L1d Huffman+MTF fusion. This investigation is orthogonal: **intra-block equivariant packetisation, progressive pre-EOB packet publication, and multi-core speculative same-table interiors**.

---

## 2. Exact Mathematical & Systems Constructions

### M1: `EquivPacket` (Exact Associative Equivariant MTF+RLE2 Monoid + Zero-Relabel Direct Consumption)
Partition any block's symbol stream (excluding EOB) into $K$ arbitrary contiguous packets $S_0, \dots, S_{K-1}$. Each packet $S_k$ is processed **independently** starting from the identity MTF state $\text{id} = [0, 1, \dots, 255]$ without knowing either the incoming permutation $\pi_{k-1}$ or the incoming pending `RUNA`/`RUNB` state:
- `lead_digits: u8, lead_val: u32`: leading `RUNA`/`RUNB` digits before the first non-run symbol in $S_k$ (exact base-2 bijective value).
- `all_runs: bool`: true iff $S_k$ contains only `RUNA`/`RUNB` symbols (`exit_perm = id`, `runs` empty, `slot_counts = 0`).
- `trail_digits: u8, trail_val: u32`: trailing `RUNA`/`RUNB` digits after the last non-run symbol in $S_k$.
- `runs: Vec<u32>`: interior runs in **local slot coordinates**, packed as `(slot << 24) | width` (maximal runs, zero `CAP=127` splitting during MTF), covering every interior run after the first non-run symbol up to the last non-run symbol (the last non-run symbol opens a run of length 1 + `trail_val` once reconciled).
- `slot_counts: [u32; 256]`: exact total BWT rows per local slot $p \in [0, \text{max\_touched})$ inside `runs` (excluding `lead_val` and `trail_val`).
- `exit_perm: [u8; 256]` and `max_touched: usize`: exact exit MTF permutation $\sigma_k \in S_{256}$ where $\sigma_k[r] = r$ for all $r \ge \text{max\_touched}$.

**Prefix seam reconciliation (`reconcile_packets`):**
Initialize $\pi_0 = \text{seq\_to\_unseq}[0..256]$ (folding `seq_to_unseq` into $\pi$ at zero cost), `pending_digits = 0`, `pending_val = 0`, `global_counts = [0; 256]`. For $k = 0 \dots K-1$:
1. Check `pending_digits + lead_digits >= 22` -> `Err(ErrorKind::RunTooLong)` (exact `MAX_RUN_WEIGHT = 2^21` parity with `libbzip2`).
2. `seam_val = pending_val + (lead_val << pending_digits)`.
3. If `all_runs`: update `pending = (pending_digits + lead_digits, seam_val)` and advance with $\pi$ unchanged.
4. Else: attach `seam_val` to the previous open run (or open byte $\pi_k[0]$ if $k=0$ and `seam_val > 0`), add `seam_val` to `global_counts[pi_k[0]]`, accumulate `global_counts[pi_k[s]] += slot_counts[s]` for $s < \text{max\_touched}_k$, record `packet_pi[k] = pi_k`, and compose $\pi_{k+1}[r] = \pi_k[\sigma_k[r]]$ for $r < \text{max\_touched}_k$.
5. After packet $K-1$: flush final `pending_val` to `global_counts[pi_K[0]]` and check total length `<= max_len` (`ErrorKind::BlockTooLong`).

**Zero-relabel direct consumption (`DirectRelabel`):**
Compute `packet_bucket_base[k][s]` in one $O(\sum_k \text{max\_touched}_k)$ pass from `global_counts`. Each packet $k$ then directly populates either:
- **Direct parallel `LF` table (`P[i] = L[i] | LF(i) << 8`)**: each thread writes strictly disjoint row ranges `[row_start[k], row_end[k])` of `P` using local `slot -> (pi[k][s], bucket_base[k][s])` with zero atomics and zero relabelling pass; OR
- **Direct `Runs` (`u16` `CAP=127` records) / `ll` column**: materialized in parallel into disjoint slices or consumed on the fly via `pi[k][slot]`.

### M2: `EarlyPacketPipe` (Progressive Pre-EOB Intra-Block Packet Publication)
Instead of buffering an entire block into `Vec<u16>` (`2 B/sym`) and waiting for EOB before waking any worker, the Huffman scanner flushes compact `u8 + pos256` packets of $P$ symbols directly from its L1d staging chunk onto a bounded packet channel **while scanning continues**. A worker immediately executes `EquivPacket` on packets $0, 1, \dots, K-2$ concurrently with the scanner; upon EOB, only the tail packet `<= P` symbols plus ~1 us seam reconciliation remains before BWT inversion begins.

### M3: `SpecInteriorRun` (Multi-Core Bounded Speculative Same-Table Selector-Run Interiors)
Inside any coalesced same-table selector run of length $N = 50 \cdot m \ge N_{\min}$ symbols (known from the header's `runs: [(group, count)]`):
- **Core 1 (authoritative)** decodes from exact `run_start_bit`, storing `(bit_pos, sym_idx)` or probing Core 2's checkpoint map every 64 symbols (and checking exact rendezvous).
- **Core 2 (speculative, zero oracle)** computes the exact Kraft-weighted expected bits per symbol $\bar{\ell}_g = \sum_{s} 2^{-\ell_g(s)} \ell_g(s)$ (or empirical prefix rate) directly from table $T_g$'s code lengths, jumps to `b_mid = run_start_bit + round(alpha * N * avg_len)`, and decodes forward into an `EquivPacket` (fusing Huffman + EquivMtf!) while recording `(bit_pos -> local_sym_idx)` checkpoints in a small fixed open-addressed table. Bounded safety cap aborts cleanly on `EOB`, `BadHuffmanCode`, buffer end, or symbol cap.
- **Exact reconciliation:** The moment Core 1 reaches any `bit_pos` present in Core 2's synced suffix (after a short sync margin or verified by exact 2-checkpoint / next-step confirmation), Core 1 stops at exact symbol index `i_meet` and slices Core 2's `EquivPacket` from `local_sym_idx` for exact `N - i_meet` symbols — OR if Core 2 missed/overshot/diverged, Core 1 finishes normally with zero correctness risk.

---

## 3. Corpora, Split, Controls & Exactness Contract

- **Primary corpus:** Pinned `wikidata.bz2` (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `431` blocks, `209,700,196` decoded bytes):
  - **Dev split:** `blocks[0..215]` (Stage 0 census, parameter selection, rescue design).
  - **Held-out split:** `blocks[215..431]` (reserved strictly for Stage 4 confirmation).
- **Guard corpora (`ab gen --scale 4`):** `text`, `runs`, `records`, `random`, `pattern`, `onebyte`.
- **Adversarial & malformed suite:** all-run packets (1/2/5 consecutive), seam `RunTooLong` (21 valid vs 22 error across 2 and 3 seams), seam `BlockTooLong`, `alpha == 258` `SYM256` at seams, packet cuts `P in {1, 2, 3, 7, 17, 50, 64, 1024, 4096, 16384}`, plus malformed `BadHuffmanCode`, `Truncated`, `SelectorOverrun`, `BadSelector`, `CrcMismatch`.
- **Unmodified Controls (from root `mibz2` crate):**
  - `C_prod_avx2`: `mibz2::block::read_item_with_scratch` + `mibz2::runs::front` (`Kernels::detect()` AVX2) / `mibz2::mtf::mtf` + `mibz2::bwt::build_lf` / `decode_block::<OpenCells>`.
  - `C_prod_scalar`: `mibz2::block::read_item_with_scratch` + `mibz2::runs::front_scalar` / `mibz2::mtf::mtf_scalar`.
- **Builds:** Both `BASE` (`-C target-feature=+bmi2`) and `JCC32` (`-C target-feature=+bmi2 -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), `n = 11` paired interleaved rounds with rotating arm order, reporting paired median ratio, 95% percentile bootstrap CI (2,000 resamples), win count, wall time, process CPU (`CLOCK_PROCESS_CPUTIME_ID`), per-thread CPU (`CLOCK_THREAD_CPUTIME_ID`), handover bytes, and peak scratch bytes.

---

## 4. Frozen Decision Rules (Recorded Before Data)

- **Rule 0 (Exactness, mandatory):** 0 mismatches across all 431 Wikidata blocks, all 6 guards, all adversarial seam fixtures, and all malformed `ErrorKind` tests. Any mismatch invalidates all timing claims.
- **Rule 1 (M1 — Equivariant MTF+RLE2 Monoid + DirectRelabel):**
  - **PASS:** 1T paid `EquivPacket + reconcile + DirectRelabel` <= `1.15x` matched scalar (`<= 1.40x` AVX2) AND 2T parallel intra-block wall <= `0.75x` matched 1T control on `runs`-admitted blocks, with seam reconciliation <= `1.0%` of MTF CPU and zero relabelling pass.
  - **SCOPED / STOP:** otherwise report exact operation breakdown and crossover packet size $P^*$.
- **Rule 2 (M2 — Progressive Early-Packet Pipe):**
  - **PASS:** cuts post-EOB MTF wait by `>= 70%`, beats whole-block 2-thread pipelining on single-block / low-block latency (`<= 0.85x` wall), cuts handover bytes by `>= 1.8x` vs `Vec<u16>`, and keeps total process CPU `<= 1.15x` serial control.
  - **SCOPED / STOP:** otherwise quantify the exact single-block latency vs multi-block throughput trade-off and handover traffic delta.
- **Rule 3 (M3 — Multi-Core Speculative Same-Table Selector-Run Interiors):**
  - **PASS:** Stage 0 dev census shows `>= 25%` of Wikidata symbols in eligible long runs (`>= 500` syms) AND paid 2-core `SpecInteriorRun` achieves `<= 0.85x` wall on eligible runs (`<= 0.92x` corpus-wide on held-out Wikidata) with total CPU `<= 1.35x`.
  - **SCOPED OBSTRUCTION:** if dev census or paid Stage 3 fails Rule 3, record the exact quantitative Amdahl ceiling, empirical sync distance, waste fraction, and paid 2-core wall/CPU breakdown across all 7 corpora.
