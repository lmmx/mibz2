# Investigation record: `wavefront-rank-popcnt-dispatch`

Append-only. Claim `permutation-constructor-golf--wavefront-rank-popcnt-dispatch` (mechanism
`wavefront-rank-popcnt-dispatch`), acquired 8 December 2026 10:32Z. Registration:
[`registration.md`](registration.md), frozen at commit `7b9619475d` before any build or timing.

## 1. Setup (8 December, 10:33–10:40Z)

- Crate copied from `wavefront-factored-column-constructor/` at `bdd9a455`; only the crate name
  changed, plus the `bytecum` feature and a unit test in `src/wavefront.rs`. `Cargo.lock`'s path
  dependency `mibz2` moved from `0.5.23` to `0.5.24` (`cargo generate-lockfile --offline`; no
  registry crate changed); the copied lock was stale against master's library version.
- `cargo test --release --locked` passes with and without `bytecum` (4/4 each, including
  `rank_tests::idx_matches_naive_count`, which checks `idx` and `is_start` on every row of six
  random start sets, 1 to 4,099 rows).
- Corpus `wikidata-base.bz2` built through `bench/text_knee.py::materialize_wikidata`, SHA-256
  `82f65ace…c29915` (matches the prior registration).
- Five binaries built by [`build.sh`](build.sh); SHA-256 in `data/vm/binaries.sha256`.

## 2. Exactness gate: PASS on all five binaries

`exactwf` on A, B, C, D, E: routing synthetic 15/15, crate synthetic suite 14/14, guard decisions
identical (runs 0/8 exact 8 declined, text 8/8, random 0/8 exact 8 declined), Wikidata primary
233/233 exact for `wf0`, `wf1`, `wf1b` against `walk` and `v4e`, 1,489,653 bands. Raw:
`data/vm/exact-*.txt`.

## 3. Attempt 1, timing ([`bench.sh`](bench.sh)): INVALID, 0/2 cells valid

`benchwf`, 7 repeats, `taskset -c 2`, binaries in order A–E (10:38–10:42Z, about 45 s each).
Control spread (`ctrl_open_fwd_4lane` max/min over repeats) was 1.44–1.62 in every binary and
regime against the frozen bound 1.25, so neither regime is a valid cell and the registration yields
**no R1 or R2 verdict**. Medians are reported for the record only (`data/vm/score-attempt1.txt`):

| regime | `wf1` A / B / C / D / E ms | ctrl spread range |
|---|---|---|
| WARM | 568.6 / 513.3 / 409.6 / 529.7 / 384.6 | 1.37–1.59 |
| EVICT64 | 498.8 / 417.3 / 401.2 / 477.7 / 387.2 | 1.44–1.62 |

Individual `wf1` repeats ranged ±25–35% within one binary (for example C_native EVICT64
329–610 ms), so the medians' ordering is not evidence. This VM cannot deliver this registration's
timing cells; an unchanged rerun would not change that.

## 4. Amendment before any further data (8 December, 10:47Z): attempt 2 counts instructions

Timing on this VM is not a usable instrument (§3). The registration's question has a part that does
not need wall time: whether the baseline build executes extra instructions in `wf1` because of the
software popcount, and whether `bytecum` removes them. Instruction counts are deterministic.

- **Instrument.** A new probe command `irwf PATH` loads the blocks and calls an `#[inline(never)]`
  function `wf1_heldout_pass` once: `wf1_wavefront_fused` construction plus `consume_rle_u8` over
  the 116 held-out blocks, guard off, exactly as the `phasewf` command's `wf1` loop. Run under
  `valgrind --tool=callgrind --toggle-collect='*wf1_heldout_pass*'`; the statistic is the collected
  `Ir` (instructions executed) per binary. Same five binaries, rebuilt from the same sources plus
  this command (new SHA-256 recorded). No constructor code changes.
- **R1′ (attribution, instructions).** `ΔI = Ir(A) − Ir(C)`. Software popcount accounts for the
  instruction excess if `Ir(A) − Ir(B) ≥ 0.5 ΔI` and `ΔI > 0`.
- **R2′ (candidate, instructions).** `bytecum` removes the excess if `Ir(D) ≤ Ir(B) + 0.25 (Ir(A) −
  Ir(B))` (at least three quarters of the popcount excess gone) and `Ir(E) ≤ 1.02 Ir(C)`.
- **Standing.** Instructions are not time: `wf1` is latency-bound, so R1′/R2′ cannot pass or fail
  the timing registration. A pass says the mechanism is real and that an i9 timing row is worth a
  separately acquired queue action; a fail closes the popcount reading of the build gap. Gap moved:
  0 ms of decoder-composition lead 0.
- **Budget.** One callgrind run per binary (about 50–100× native, a few minutes each). No rerun.

## 5. Attempt 2 results so far, and a frozen second amendment (8 December, 10:52Z)

Instruction counts, collected inside `wf1_heldout_pass` only (raw: `data/ir/`; binaries rebuilt
with `irwf`, SHA-256 in `data/ir/binaries-attempt2.sha256`; output 104,398,845 bytes on 116 blocks
in every run):

| binary | collected `Ir` | `construct_wf` self | `Rank::finish` self |
|---|---:|---:|---:|
| A_base | 4,660,217,170 | 3,780,393,254 | inlined |
| B_popcnt | 3,944,311,246 | 3,064,487,330 | inlined |
| D_bytecum | 4,693,113,984 | 3,480,405,277 | 306,716,052 |
| C_native, E_bytecum_native | not collected: `SIGILL` under valgrind (this VM's `native` emits AVX-512, which valgrind cannot execute) | | |

- Hardware popcount alone removes 715,905,924 instructions (15.4%) from the pass, all of it inside
  `construct_wf`; discovery, consumer and `write_rle` are identical across builds.
- **R2′ fails for `bytecum` as implemented:** `Ir(D)` exceeds even `Ir(A)` (+0.7%) against the
  frozen bar `Ir(B) + 0.25 (Ir(A) − Ir(B)) = 4,123,287,727`. The per-byte table rank saves about
  300M instructions in `construct_wf`, but its `finish` builds the cumulative bytes with eight
  software popcounts per word (307M, no longer inlined) and the extra array adds 26M of `memset`.

Second amendment, frozen before any further data:

- **Forced deviation for R1′.** C and E cannot run under the instrument. They are replaced by
  `C_skl` and `E_skl`, built with `-C target-cpu=skylake` (the i9-10900K's microarchitecture family:
  `POPCNT`, BMI1/2, AVX2, no AVX-512). R1′ is read with `C_skl` in place of C. This is closer to the
  i9 native build than this VM's `native`, but it is not the registered build.
- **One repair, `F_swarcum` (feature `swarcum`, implies `bytecum`).** `finish` computes each word's
  per-byte counts with the SWAR byte-count reduction and its exclusive prefix with one multiply by
  `0x0101010101010101` (and the word total from the top byte), with no popcount; `idx` is unchanged
  from `bytecum`. Unit test as before. **R2″:** `Ir(F) ≤ Ir(B) + 0.25 (Ir(A) − Ir(B))`; otherwise
  popcount-free rank is STOP on this route and runtime-dispatched `POPCNT` (B5) is the only
  instruction-level remedy left. One callgrind run each for `C_skl`, `E_skl`, `F_swarcum`; no rerun.
