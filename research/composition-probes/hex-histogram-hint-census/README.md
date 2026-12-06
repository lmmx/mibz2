# Hex-histogram hint census: what a pre-walk "hex-heavy" hint reaches on Open

- **Investigation:** `decoder-composition--hex-histogram-hint-census`
- **Mechanism:** `hex-block-histogram-hint`
- **Protocol frozen at:** `origin/master` `eba098c1b5a7af9c021be61ab860aa61a81888a5`, before any checker code
  or measurement in this directory.
- **Lead:** workload specialisation with exact fallback (`frontier/claims/decoder-composition.toml`;
  `docs/journal/2026-12-05-algebra-of-computational-structures/workload-specialisation-from-a-retrieval-gist.md`),
  as corrected at 22:59: *a block's byte histogram can say a block is hex-heavy, and so whether to try a path;
  it cannot say which rows belong to a GUID or where those bytes go.* This census measures only that
  "whether to try" role. It never treats the hint as a certificate of a path's inputs, and it is not the
  GUID-ceiling oracle arm (which needs the i9); it bounds the share of Open's work that arm could apply to.

## Frozen pre-data protocol

### 1. Question

Before the walk, an Open worker already holds the block's L byte histogram (needed to build the column),
its L-run records (needed for the kept set) and therefore `n`, `r` and the kept-set size `V_b = |S_16|`.
Using only those, how much of Open's GUID-region visit work does a frozen per-block hint reach, at what
detection cost, and how often does it fire on blocks that are not hex-heavy? And does it add anything over
the trivial rule "every Open-admitted block is a candidate"?

### 2. Definitions (exact, no timing)

- Blocks: the 233 Open-admitted blocks of `corpora/wikidata.bz2`
  (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), admitted by the rule used in
  `research/synthesis/open-residual-run-floor/checker` (`64 r >= n` and `100 r < 21 n`, `n >= 1024`).
  Stream order; the first 117 are **training**, the last 116 **held-out**, as in that census.
- Visits: production `OpenCells` kept set `S_16 = {row : L-run width <= 16} ∪ {orig_ptr}`, the exact rule of
  `build_induced_system` in that checker (from `src/open.rs::split`). `V_b = |S_16|`.
  Parity gate: held-out `ΣV_b = 13,525,480` and every block's `V_b` equal to `open16_vis` in
  `research/synthesis/open-residual-run-floor/data/per_block_run_floor.tsv`, or the run is VOID.
- GUID positions: the `guid_hex` class of that checker's `classify_syntax`, copied verbatim (36-byte UUID span
  plus an optional `Q\d+$`/`P\d+$`/`L\d+$` prefix), over the whole decoded block (not only `U_1`).
  `G_b` = kept rows whose decoded position is `guid_hex`; `g_b = G_b / V_b` (ground truth, post-walk).
- **Hex-heavy** block: `g_b >= 0.15`. **Misfire**: the hint fires on a block with `g_b < 0.15`.
- Pre-walk features (from the L histogram `c[·]` only): `f_dollar = c['$']/n`, `f_hex = Σ c[0-9a-f]/n`,
  `f_af = Σ c[a-f]/n`, `f_hyph = c['-']/n`.
- Hint: fire iff `f >= θ` for one feature `f`.
- Reach: `Σ_{fired} G_b / Σ G_b`. Misfire rate: misfires / fired blocks. Baseline B0: fire on every block.

### 3. Frozen selection (training only)

For each feature, `θ` = the largest training value such that training reach `>= 0.98`. Choose the feature with
the lowest training misfire rate; ties go in the order `f_dollar, f_hex, f_af, f_hyph`. The chosen
`(feature, θ)` is written to `data/frozen_rule.txt` and committed before held-out results are read; it is then
applied once to the 116 held-out blocks. Fitted (training) and predicted (held-out) figures are reported
separately.

### 4. Frozen decision rule (held-out)

Let `M0` be B0's held-out misfire rate and `(R, M)` the hint's held-out reach and misfire rate.

- **WORKLOAD_UNIFORM:** `M0 < 0.05`. Nearly every Open block is hex-heavy; a per-block hex gate is moot on
  this workload and the GUID-ceiling oracle question alone decides whether a hex path is worth anything.
- **HINT_USEFUL:** `M0 >= 0.05`, `R >= 0.95` and `M <= 0.5 · M0`.
- **HINT_WEAK:** otherwise.

### 5. Descriptive, not decision-bearing

- `ΣG / ΣV` on held-out and training: the share of Open's visits a GUID-specialised consumer could apply to
  (the ceiling oracle's applicable share), and GUID bytes per GUID visit.
- 40-hex reference hashes (`"` + exactly 40 `[0-9a-f]` + `"`, outside `guid_hex`): bytes and visits, as the
  other hex content a hex path might meet.
- A count estimate `Ĝ_b = k · c['$']` with `k` fitted on training (least squares through the origin); held-out
  median absolute relative error. A "how much" hint, never a certificate of which rows.
- Detection cost: stated as operations on the histogram the decoder already holds. No timing.

### 6. Budget

Two active hours, local CPU only, zero timing runs, zero workstation entries, no `src/` or `bench/` edits.
Standalone `#![forbid(unsafe_code)]` checker in `checker/`.

---

<!-- RESULTS APPENDED AFTER FROZEN PROTOCOL; everything above is unchanged from commit b10d802c -->

## Results

Commits: protocol `b10d802c`; checker, training census and frozen rule `40351046` (held-out not yet
read); held-out judgement below. Checker `checker/` (`#![forbid(unsafe_code)]`, copies the source census's
SHA-256, loader, kept-set rule and `classify_syntax`). Raw per-block rows: `data/train.tsv`,
`data/heldout.tsv`; logs `data/select.log`, `data/judge.log`. Zero timing.

**Parity:** all 233 blocks' `V_b` equal `open16_vis` in the source census; held-out `ΣV = 13,525,480`. PASS.

**Frozen rule (training only):** `f_dollar = c['$']/n >= 0.000784444`. Every feature reached 0 training
misfires, so the tie order chose `f_dollar`.

| split | blocks | `ΣG / ΣV` | `g_b` min / p10 / p50 / p90 / max | blocks with `g_b < 0.15` | B0 misfire | hint reach | hint misfire |
|---|---:|---:|---|---:|---:|---:|---:|
| train (fitted) | 117 | 0.3468 | 0.222 / 0.281 / 0.340 / 0.436 / 0.615 | 0 | 0/117 | 0.9820 | 0/114 |
| held-out (predicted) | 116 | 0.3100 | 0.208 / 0.265 / 0.297 / 0.364 / 0.531 | 0 | 0/116 | 0.9870 | 0/114 |

**>>> FROZEN VERDICT (held-out): WORKLOAD_UNIFORM** (`M0 = 0.000`, `R = 0.987`, `M = 0.000`).

### What it means

1. **A per-block hex gate is moot on the target workload.** Every Open-admitted Wikidata block has at least
   20.8% of its Open visits on GUID positions; there is no non-hex-heavy Open block to avoid. The trivial rule
   "Open-admitted ⇒ candidate" reaches 100% of GUID visits with no misfire; the histogram hint can only lose
   reach (1.3% here). Whether a hex path is worth anything is decided entirely by the GUID-ceiling oracle
   (placement still paid), not by detection. Detection would cost one histogram read and one compare per block
   (the decoder already holds `c[·]`), but it buys nothing here.
2. **The histogram does give a good count, not a placement.** `Ĝ_b = 39.54 · c['$']` (training fit) predicts
   held-out GUID visits with median |relative error| 2.3% (p90 4.6%). That is a "how much" estimate; per the 22:59
   correction it says nothing about which rows are GUID rows or where their bytes go.
3. **The applicable share is about a third of Open, and hex is about half.** GUID positions carry 31.0% of
   held-out Open visits (`4,193,211`; 1.175 GUID bytes per visit) across the whole block, consistent with the
   `U_1`-only 31.00% of `open-residual-run-floor` (`4,192,731`): essentially all GUID visits lie in `U_1`.
   Quote-delimited 40-hex reference hashes (not `guid_hex`) carry a further **18.6%** of held-out Open visits
   (`2,513,543` visits on `4,172,680` bytes, 1.66 B/visit; training 16.0%). Prior attempt: the 20 November
   working-backwards journal (`docs/journal/2026-11-20-working-backwards.md`) already found that sha1 hashes
   repeat and sit on thin but rarely width-1 rows ("copies, Astra C's territory"); what this adds is their exact
   share of the shipped `S_16` visits. They are a different object from GUIDs: repeated spellings, so their
   shortcut question is reuse (copy sourcing, the dictionary-keyed lead), not placement of once-used pieces.

### Scope and next step

This is a census on one corpus, as registered; it says nothing about wall time. For the GUID-ceiling oracle
arm (decoder-composition lead): its applicable share is ~31% of Open visits, and no detector is needed to
apply it on this workload. A hex-specialised consumer should price the hash40 class separately, under the reuse
question, rather than fold it into the GUID ceiling. No kernel follows from this census.
