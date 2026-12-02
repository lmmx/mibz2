# Pre-Data Registration: Selective Partial Contraction with Open Run-Skipping Fallback (`decoder-composition--selective-open-contraction`)

- **Investigation ID:** `decoder-composition--selective-open-contraction`
- **Programme:** `decoder-composition` (non-exclusive entry point; `frontier/claims/decoder-composition.toml`)
- **Mechanism:** `selective-top3gram-open-fallback`
- **Owned path:** `research/composition-probes/selective-open-contraction/`
- **Drawn-on provenance:**
  - `frontier/atlas/products/2026-12-02-selective-partial-contraction.md@4506ffb56623d8329729e1c764a0b01cf3031473`
  - `frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md@4506ffb56623d8329729e1c764a0b01cf3031473`
- **Base commit:** `4506ffb56623d8329729e1c764a0b01cf3031473` (`origin/master`)
- **Date:** 2026-12-02
- **Effort & compute budget:** <= 2.0 active work hours (local 2-vCPU VM only, target clean departure before 16:20Z custody margin), <= 4 distinct constructor/consumer variants (`V0` prebuilt + `V1`–`V3` paid online variants), zero workstation queue runs, zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`.

## 1. Question & Exact Algebraic Contract

Prior evidence (`2026-12-02-selective-partial-contraction.md`, Q1) showed that reuse-gated backward-$LF$ trie pruning ($\tau \ge 2$) cuts `top_3gram` constructor steps by `-80.5%` ($\tau = 2$) to `-96.7%` ($\tau = 16$) with `U_1 = 0%`, while retaining `65.7%–83.0%` byte coverage on held-out Wikidata. However, Q1 was obstructed (`2.18x–2.22x` slower than shipped 4-lane `OpenCells`) because skipped singleton rows fell back to 1-byte-per-step `MoveD2Fl`/`DenseFl` (`17.72 M` single-byte visits). Meanwhile, direct endpoint induction (`2026-12-02-top3gram-v4-endpoint-induction.md`, `v4d_endpoint_direct7`) cut complete `top_3gram` ($\tau = 1$) construction by `-32%..-34%`, yet stayed `2.07x–2.12x` of `ctrl_open_4lane` because eliminating all `65k` runs (including `U_1` singletons) spilled L2 cache.

**Theorem 1 (Shortcut-Overlaid `OpenCells` First-Return Composition):**
For any valid BWT column $L[0..n)$ ($0 < n \le 900,000$) with primary index $p \in [0, n)$, let $A = I(\text{top\_3gram}) \cup \{p\} = [l_3, r_3) \cup \{p\}$ and $R = R_{\text{open}}(\text{LIMIT}) \cup A$, where $R_{\text{open}}(\text{LIMIT})$ is the union of all maximal $L$-runs of width $\le \text{LIMIT}$ ($\text{LIMIT} = 16$).
1. Eliminating all maximal $L$-runs outside $R$ (splitting any thick strip crossing $l_3$, $r_3$, or $p$) yields an exact first-return permutation $(P_R, \lambda_R)$ on `m = |R|` retained rows (`rank: R -> [0, m)`). Because $A \subseteq R$, no step of $P_R$ skips over any row of $A$ (including $p$).
2. Let $S_\tau \subseteq A$ be the exact reuse-gated first-return shortcuts (width $\ge \tau$, `U_1 = 0%`, every word reused $\ge \tau$ times) where each $x \in S_\tau$ maps to $\tau_{\text{next}}(x) = \text{FL}^{|\omega(x)|}(x) \in A \subseteq R$ at first return to $A$ (never skipping $p$).
3. Overwriting `edges[rank(x)]` with `(rank(tau_next(x)), word_id(omega(x)))` for every $x \in S_\tau$ yields a **zero-branch unified walk** over `0..m`:
   - Every $x \in S_\tau$ emits its multi-byte reused shortcut (`~30–35 B`) directly to `rank(tau_next(x)) ∈ A`.
   - Every $x \in R \setminus S_\tau$ executes its exact `OpenCells` run-skipping edge (skipping all thick strips $w > \text{LIMIT}$) until returning to $A$.
   - Starting from `rank(p)`, the overlaid walk visits **every row of $A$** in the exact same cyclic order as $\text{FL}$, emits exact bytes, handles periodic/multi-cycle blocks identically to `OpenCells`, and supports **4-lane parallel forward emission (`lanes4`)** by sampling 16 tagged anchors uniformly inside `I(top_3gram) ⊆ A` (guaranteed to lie on the overlaid cycle whenever the block is single-cycle, with exact step/byte verification and 1-lane fallback on multi-cycle/corrupted inputs).

**Questions to settle:**
1. **Q1 (Prebuilt Rescue of `#2257` Q1):** Does `Shortcut-Overlaid OpenCells` (`overlay_lanes4` / `overlay_1lane`, $\tau \in \{2, 4, 8, 16, 32\}$) eliminate the 1-byte fallback obstruction and beat shipped `mibz2::bwt::OpenCells` (`ctrl_open_4lane`) on prebuilt emission `E` with `U_1 = 0%`?
2. **Q2 (Paid Online Decoder Composition):** Can paid online construction + consumption + real `mibz2` RLE1 + CRC32 beat shipped `mibz2::bwt::OpenCells` on held-out Wikidata (`116` blocks) via:
   - `V1`: shared single `Pass 1` (`records` -> `OpenCells` + maximal runs) + pruned backward-$LF$ trie (`tau`) + `overlay_lanes4` + real RLE1+CRC32;
   - `V2`: optimised run-indexed / L2-compact pruned trie + skip-covered `OpenCells` wiring / reduced-copy emission (informed by V1's measured phase ledger);
   - `V3`: single-stage selective `OpenCells` (no double build: retaining `A` + selective thin-run elimination or width-gated single-pass induction), if V1/V2 show double-build overhead dominates;
   without regressing guard corpora or peak memory?

## 2. Controls, Corpora, Builds & Measurement Contract

- **Safety:** `#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release`.
- **Matched production controls (same binary, alternating interleaved rounds):**
  - `ctrl_open_4lane`: real shipped `mibz2::bwt::OpenCells` (`LIMIT = 16`, 4-lane forward walk) + `mibz2::rle::unrle` + `mibz2::crc::crc32` (plus full `mibz2::decode_block::<OpenCells>` E2E parity).
  - `ctrl_segmented`: real shipped `mibz2::bwt::Segmented` + `mibz2::rle::unrle` + `mibz2::crc::crc32`.
- **Corpora:**
  - Primary real corpus: canonical `wikidata.bz2` (built from `origin/bench-data` `a0692452`, verified SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `233` Open blocks):
    - Train split: `wikidata[0..117]` (used for exploration, census, and `V1`–`V3` tuning).
    - Held-out split: `wikidata[117..233]` (`116` blocks, `104,398,845` B — frozen before Stage 3 confirmation).
  - Guard panel: deterministic real dense text (`src_rs`, `docs_md`), synthetic `guard_runs` (`8 x 200k`), `guard_random` (`8 x 100k`), `guard_onebyte`, and malformed/adversarial `.bz2` streams (`orig_ptr >= n`, truncated, bad CRC, periodic/multi-cycle).
- **Build & cache controls (per `frontier/DECODER.md`):**
  - Three codegen builds: `base` (default x86-64), `jcc32` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), and `native` (`-C target-cpu=native`).
  - Two cache regimes: `WARM` and `EVICT64` (`64 MiB` cache flush before each arm's sweep).
  - Single-thread pinned CPU 0 (`taskset -c 0`).
- **Timing, memory & validity:**
  - Record BOTH thread CPU time (`/proc/thread-self/schedstat` field 0, verified resolution) AND monotonic wall time side-by-side, plus tracked peak scratch bytes and process `VmHWM` (`ru_maxrss`).
  - `VALID` cell: `ctrl_open_4lane` thread-CPU spread `max/min <= 1.25` over `n = 7` alternating interleaved rounds (at most 1 retry if `VOID`; all raw outputs retained append-only).
  - Local VM timings are diagnostic only, never i9-10900K adoption claims.

## 3. Frozen Decision Rules (Strict C2)

- **Rule 0 (Exactness & Error Parity — mandatory):** `0` mismatches on:
  1. All `5,039` exhaustive permutations ($n = 1..=6$) and `642` binary BWT columns ($n = 1..=6$) across `tau ∈ {2, 4, 8}` and both 1-lane and 4-lane walks;
  2. Adversarial synthetic suite (multi-cycle, periodic, `orig_ptr` inside/on-boundary/outside `top_3gram`, 1-byte, run-only, malformed `orig_ptr >= n` rejected cleanly);
  3. All `233/233` canonical Wikidata Open blocks + all guard blocks + malformed `.bz2` stream error parity against shipped `mibz2::bwt::OpenCells`.
- **Rule 1 (Q1 — Prebuilt Open-Fallback Rescue):** On held-out Wikidata (`116` blocks), in all `VALID` `{base, jcc32, native} × {WARM, EVICT64}` cells, the selected `tau` `overlay_lanes4` prebuilt consumer achieves `E <= 0.70x ctrl_open_4lane` with zero repeat overlap and `U_1 = 0%`.
- **Rule 2 (Q2 — Paid Online Decoder Composition):** On held-out Wikidata (`116` blocks), in all `VALID` `{base, jcc32, native} × {WARM, EVICT64}` cells, the selected paid online candidate achieves:
  - Full paid `C + E <= 0.95x ctrl_open_4lane` AND `C + E + RLE1 + CRC32 <= 0.96x ctrl_open_4lane` with zero repeat overlap;
  - Peak tracked scratch `<= 1.50x` (or process `VmHWM <= 1.15x`) vs `ctrl_open_4lane`;
  - Guard panel: `<= 1.05x ctrl_open_4lane` on declined `guard_runs` and `guard_random`, and `<= 1.05x ctrl_segmented` on dense text blocks (`src_rs`, `docs_md`).
- **Scoped Obstruction Rule:** If Rule 1 passes and Rule 2 fails (or passes only partially), record `PASS` for Rule 1 and `SCOPED OBSTRUCTION` / `FAIL` for Rule 2 with the exact per-phase cost ledger (`pass1`, `open_endpoint`, `open_wire`, `sel_trie`, `overlay`, `emit`, `rle_crc`) and exact break-even gap, without relaxing any threshold.
