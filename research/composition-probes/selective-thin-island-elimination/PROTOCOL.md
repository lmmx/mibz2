# Frozen Protocol: Topology-Selective Thin-Strip Elimination for Direct Island Construction

**Investigation:** `decoder-composition--selective-thin-island-elimination`
**Mechanisms:** `zero-split-thin-strip-elimination`, `budgeted-thin-promotion-island-ledger`
**Base pin:** `origin/master` `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`
**Draws on:**
- `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/island-loans-i9` (PR #3053 / #3090)
- `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/loan-residency` (PR #3101)
- `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/deferred-placement` (PR #3102)

## 1. Question

Can topology-selective (zero-split, doubly-isolated, width-gated non-splitting, or split-budgeted)
thin-strip elimination inside `OpenCells`'s interval exchange directly construct literal islands
and longer return words at construction time—without enumerating the full inverse cycle, dense LF,
`HashMap` interning, or the 301 MB supplied island programme—and what exact conservation law
governs retained-row elimination (`m`), interval-exchange construction cost (`steps`, `rules`,
`bands`, `words`, `unit_work`, `spelling_bytes`), and complete acquisition-to-delivery cost across
all 431 pinned Wikidata blocks?

## 2. Exactness & Safety Contract (Gate 0 — before any measured comparison)

- `#![forbid(unsafe_code)]`; standalone research crate only (no edits to root `src/` or `Cargo.toml`).
- **Exhaustive finite-column verification (`tests/small.rs`):**
  - Every binary column `n = 1..=8` across every primary `p in 0..n` (3,586 cases);
  - Every ternary column `n = 1..=5` across every primary `p in 0..n` (1,623 cases);
  - 1,000 seeded randomized multi-cycle, periodic (including `0x00^5`), and long-run columns;
  - Checked across all uniform and topology-selective policies for byte-exact pre-RLE1 output against
    dense LF inversion, closed eliminated cycle safety (`x == y`), and Theorem 1's zero-thick-split
    topological invariant on `S_iso` and `S_fthin`.
- **Full 431-block pinned Wikidata corpus (`corpora/wikidata.bz2`):**
  - Input SHA-256 verified before running: `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`;
  - Exact decoded length `209,700,196` bytes across 431 blocks (233 Open-admitted large blocks + 198
    hybrid-fallback runt/non-Open blocks);
  - Every arm verified byte-for-byte against `mibz2::decode`, per-block real `mibz2::crc::crc32`,
    stream combined CRC, and exact `u64` wrapping little-endian fold (identical to `island-loans-i9`).

## 3. Stage 1 Policies & Baselines (Frozen Pre-Data)

Base thick threshold `L_base = 16` (shipped `OpenCells`), plus `L_base = 8` (`island-loans-i9`
excursion threshold) structural census:

- **Uniform controls:** `U16` (baseline), `U8`, `U4`, `U2`, `U1`.
- **Topology-selective policies over `L_base = 16`:**
  - `S_iso`: doubly-isolated thin runs (`I_L(R) ⊆ H_0` and `I_F(R) ⊆ G_0`, zero thick contact on either side);
  - `S_fthin`: F-side zero-split (`I_F(R) ⊆ G_0`, zero F-side cuts into any base thick strip);
  - `S_lthin`: L-side zero-split (`I_L(R) ⊆ H_0`, zero incoming base thick strips);
  - `S_fthin_w2`: width-gated F-side zero-split (`w >= 2` and `I_F(R) ⊆ G_0`);
  - `S_fthin_w4`: width-gated F-side zero-split (`w >= 4` and `I_F(R) ⊆ G_0`);
  - `S_fthin_w8`: width-gated F-side zero-split (`w >= 8` and `I_F(R) ⊆ G_0`);
  - `S_nonshat_w2`: width-gated non-shattering (`w >= 2` and `I_F(R)` crosses 0 thick boundaries and, if inside a thick strip, that strip has width `<= 64`);
  - `S_w2_b1`: split-budgeted (`w >= 2` and `I_F(R)` crosses at most 1 thick boundary);
  - `S_fthin_L8`: F-side zero-split over `L_base = 8`.
- **Reference baselines on the exact same host & ledger:**
  - `Ref-Supplied-Island-C`: faithful port of `island-loans-i9` Arm C (dense `Lap::new` + `Tape::from` + `Cursor::classify` + `Cursor::attach` priced separately as Acquisition; `Cursor::direct` + `crc32` + `fold` priced as Evaluation);
  - `Ref-Shipped-mibz2`: actual root crate `mibz2::decode` + `fold` on the same 431-block stream.

## 4. Measurement & Decision Rule

- Host: 2-vCPU Xeon VM (AVX2, BMI2), `rustc 1.100.0`, release profile (`lto = "fat"`, `codegen-units = 1`), pinned CPU 0 (`taskset -c 0`).
- Clock: nanosecond thread CPU time (`/proc/thread-self/schedstat` field 0) AND monotonic wall time recorded side-by-side in every row; `n = 5` interleaved rounds after parity check + 1 warmup round. Validity checked by `cpu_spread = max/min <= 1.25` (at most 1 re-run if preempted; all rounds archived append-only).
- **Decision rule:**
  - **PASS (Paid Net Speedup):** a selective policy reduces pinned thread CPU time for `(select + construct + walk)` AND full end-to-end `(scan + mtf + select + construct + walk + unrle + crc + fold)` by `>= 2.0%` (`median ratio <= 0.98`, non-overlapping range against `U16`) with zero parity errors.
  - **CONSERVATION OBSTRUCTION:** otherwise record the exact empirical conservation law (nanoseconds per eliminated retained row vs nanoseconds per walk visit, and `unit_work` / dictionary / step inflation), and trigger a distinct Stage 2 rescue (e.g., skipping dictionary interning for width-1 bands, zero-copy/fast-path RLE1+CRC skip on zero-quartet blocks, or direct selective-band island representation) without retrying an unchanged arm.
- Budget: VM-only; no workstation i9 submission or production change.

## 5. Stage 2 Rescue & Exact Thread-CPU Dissection (Appended After Stage 1 Census)

Stage 1 Gate 0 passed 100% exactness across all 15 policies × 431 Wikidata blocks (`stage1_census.tsv`
preserved intact), revealing two actionable findings before completing all 5 timed rounds (which timed
out at 10 minutes wall under 12-peer 2-vCPU contention):

1. **Methodological fix:** Stage 1's sub-stage timers used `Instant::now()` (wall clock), which was
   inflated 6–7× by concurrent peers while total `cpu_ms` (`/proc/thread-self/schedstat`) stayed clean.
   Stage 2 measures **every** sub-stage (`select`, `endpoint`, `wire`, `walk`, `unrle`, `crc`, `fold`)
   and `Ref-Supplied-Island-C` acquisition in exact nanosecond thread CPU time using a reused file
   descriptor on `/proc/thread-self/schedstat`.
2. **Stage 2 Rescue Arms (frozen before Stage 2 timing):**
   - **Candidate-filtered O(r_cand) selection:** skip all thin runs with `w < min_w` during symbol-bucket
     scatter (cutting selection work 10×–50× for `min_w >= 4, 8, 17`).
   - **Higher-base selective demotion/promotion (`L_base = 32`):** test `U32`, `S_fthin(32, 17)` (promote
     width `17..=32` only when F-side zero-split), `S_iso(32, 17)`, `S_fthin(32, 8)`, and `S_iso(16, 4)`
     / `S_iso(16, 8)` to test whether avoiding band-shattering `17..=32` strips beats `U16` in total paid CPU.
   - **Uninterned width-1 rescue (`skip_u1_dedup`):** test skipping `Dictionary::contents` hash dedup on
     width-1 bands for `S_iso` and `S_fthin_w4` to separate dictionary-hash cost from elimination-step cost.
   - **Direct zero-quartet RLE1 bypass diagnostic:** measure how much of `unrle` + `crc` disappears when
     blocks with zero RLE1 4-runs bypass the `unrle` copy pass (`pre_buf` -> direct `crc32` + `fold`),
     closing the complete acquisition-to-delivery cost ledger against `Ref-Supplied-Island-C`.

