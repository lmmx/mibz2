# Evolving Inverse During Huffman, MTF/RLE2, and Run Formation

**Investigation ID:** `grothendieckian-synthesis--evolving-inverse-run-formation`  
**Mechanism:** `mtf-arrival-wavefront-signed-fifo-evolving-inverse`  
**Base master:** `5082827648e8b9a2facb8bf51c7413d2abe0e286`

## Frozen Pre-Data Contract

### 1. Question

Derive the evolving inverse BWT during Huffman interpretation, MTF/RLE2 decoding, and run formation:

1. **Coordinate availability and the late-arrival horizon:** Exactly which coordinates, contacts, reductions, and output bytes of the inverse BWT are finalized online during Huffman/MTF/RLE2 run formation (before `EOB`), and which arrive strictly late at `EOB`? Prove a sharp causal-horizon law (exact positive boundary + constructive primitive-BWT obstruction) stating what *cannot* be decided before `EOB` and what state *must* survive across `EOB`.
2. **X-order (arrival-order) evolving inverse via 256 signed FIFO queues:** Given the $\sigma$ bucket offsets $C[0..\sigma)$, formulate incremental disclosure (`7f0f274b`) strictly in $L$-arrival order ($X$-order, the exact order runs emerge from MTF/RLE2). Prove that the active exterior response collapses to at most $\sigma$ mutually exclusive signed FIFO queues $(Q_X[b], Q_Y[b])$ with $O(1)$ head pops, $O(1)$ in-place partner splits, and zero sorting, zero predecessor search trees, and zero bitmap probes. Measure its exact join, feedback, queue-footprint, and word-expansion costs against widest-first disclosure (`7f0f274b`) and two-stacks (`326bdb12`) on all 431 pinned Wikidata blocks (both primary-only $\tau=0$ and Open thick-strip $\tau=16$) and on adversarial primitive BWT families, and check whether $X$-order faces a join-count obstruction (and whether thick-strip / bucket-aware variants escape it).
3. **Bucket-threaded zero-materialization acquisition from MTF/RLE2 into Two-Stacks Round 0:** Under strict bzip2 semantics (where $C[a]$ arrives at `EOB`), determine which intermediate representations and passes between Huffman/MTF/RLE2 and Two-Stacks (`326bdb12`) genuinely disappear versus merely move, defer, or share cost. Build an exact executable direct-from-runs bucket-threaded Round-0 overlay that eliminates `syms: Vec<u16>`, `records: Vec<u16>` (`CAP=127` chop/re-merge), flat `g.Y` materialization, and the Round-0 explicit contact array.

### 2. Material Drawn On (Exact Pins)

- `research/foundations/two-stacks/README.md` (`326bdb12618d252330d3ecc4d7080ab5060f3c8b`, present at `5082827648e8`)
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-0535-independent-disclosure-order.md` (`7f0f274ba071566975780c1eaa61e3af0d83e7ae`, present at `5082827648e8`)
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-0617-independent-solitary-side.md` (`db7b759fceecaff8300cf7c4653be33f90127058`, present at `5082827648e8`)
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-0629-independent-all-orders.md` (`13e405deff17bf2715dbf04cb3315a8a421fbe77`, present at `5082827648e8`)
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-0721-independent-positive.md` (`c9db372ceeb9cd22243159718700b5cec4397d7a`, present at `5082827648e8`)
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-0842-independent-fixed-diagonal.md` (`879242b3f3d414a660fa505779161fd431ff9ce9`, present at `5082827648e8`)
- `research/fused-scan-mtf/README.md` (present at `5082827648e8`)
- `src/runs.rs`, `src/open.rs` (present at `5082827648e8`)
- Pinned Wikidata corpus (`bench/wikidata.json`, `origin/bench-data` commit `a0692452b67e`, `corpus_sha256 = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 large blocks > 500,000 rows).

### 3. Prior-Attempt Check

- **`research/fused-scan-mtf/`** fused Huffman decoding into MTF/RLE2 and maximal run emission (eliminating `Vec<u16>` `syms` and `CAP=127` splitting), but stopped at flat run emission without deriving the evolving inverse or eliminating post-EOB geometry acquisition passes.
- **`docs/journal/2026-12-08-exchange/2026-12-10-2240-seat-b-wire-and-place.md`** analyzed arrival-order wiring *downstream* inside `Open::wire_fwd_edges` after Open's `bands` already existed. It did not analyze coordinate availability or evolving-inverse construction *during* Huffman/MTF/RLE2 run formation.
- **`7f0f274b` (`2026-12-12-0535-independent-disclosure-order.md`)** established the general incremental-disclosure exterior response and strict-record join law, tested widest-first and analyzed random order, but required 8.30M predecessor bitmap probes + sorting and did not analyze $X$-order (arrival order) wavefront disclosure or the signed-FIFO-queue collapse.
- **`326bdb12` (`research/foundations/two-stacks/`)** builds `g.X`, `list[256]`, flat `g.Y`, and Round-0 contacts after reading runs; it does not analyze online coordinate availability before `EOB` or direct bucket-threaded Round-0 acquisition from MTF/RLE2.

### 4. Form of Result Sought

- **(a) Exact theorems and constructive obstruction:** Exact characterization of the online causal horizon before `EOB` ($a_0$-closure + exact certifiable trailing-output prefix vs. primitive-BWT shift obstruction for all $a > a_0$ and space lower bound across `EOB`).
- **(b) Exact executable construction + record-law comparison (X-order 256-Signed-FIFO-Queue Wavefront Disclosure):** Standalone C++20 reference implementation with ASan/UBSan checks, verified on exhaustive small permutations, adversarial primitive families, and all 431 pinned Wikidata blocks ($\tau = 0$ and $\tau = 16$). Exact join, split, feedback, active-band, and record-law counts compared against widest-first disclosure (`7f0f274b`) and two-stacks (`326bdb12`).
- **(c) Exact executable construction (Bucket-Threaded Direct-From-Runs Round-0 Two-Stacks):** Standalone C++20 implementation eliminating `records`, `g.Y`, and the Round-0 explicit contact list, verified byte-exact on all 431 Wikidata blocks, with an explicit elimination-vs-moving/deferring/sharing ledger.
- **(d) Reusable journal laws, counterexamples, and cost model:** Compact `findings.tsv` + `RESULTS.md` + delta stating exactly which passes/objects genuinely vanish, which only move or defer, and what this changes for next steps.

### 5. Verification Checks

1. Exhaustive verification of the online causal horizon ($a_0$-closure + adversarial primitive-BWT twin generator proving zero certifiable contacts for every $a > a_0$ across all valid completions).
2. ASan + UBSan checks of the 256-Signed-FIFO-Queue Wavefront Disclosure engine on thousands of random/exhaustive permutations, self-feedback cases, and the solitary-side all-orders obstruction family (`13e405de`), verifying exact match with dense LF inversion AND exact agreement with the `7f0f274b` gap-path strict-record law on every run.
3. Full 431-block Wikidata verification (`corpus_sha256 = 82f65ace...`) comparing decoded output byte-for-byte against `bzip2 -dc` (both $\tau=0$ and $\tau=16$) for both Construction B (256-FIFO Wavefront Disclosure) and Construction A (Bucket-Threaded Direct Round-0 Two-Stacks).

### 6. Finite Effort Budget

One bounded investigation session (<= 2 hours); standalone code strictly inside `research/synthesis/evolving-inverse-run-formation/`; zero edits to production `src/`; no workstation queue launch.
