# Registration: depth-one columns plus the interval tree as a stored representation

Frozen on 6 December 2026 on `origin/master` `ee1c8875379c7429a69cdbd2eb4474914e88ea0d`, before any
implementation or held-out data. Investigation
`permutation-product-discovery--depth-one-interval-tree-storage`, mechanism
`depth-one-plus-interval-tree-representation`. Campaign lead 5 of
[derived-bwt-campaign-opportunities](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md).

Exact byte accounting and exact operation counts only: no timings, no consumer benchmark, no
`src/`, `bench/` or `frontier/atlas/catalog.json` edits, no workstation queue or spending.

## Question

Depth-one canonical columns plus the ordered interval tree determine every deeper canonical column
([depth-one reconstruction check](../../../docs/journal/2026-12-05-algebra-of-computational-structures/depth-one-reconstruction-check.md)).
Priced as a stored representation, is that pair smaller than per-context routing tables for the
contexts a decoder would use, and is reconstructing a context's column from it on demand cheap
enough to make the storage worth holding?

## Premises and non-overlap

- Acquisition of the all-letter depth-one layer by band elimination is STOP (`1.24 n`), and the
  single-letter factored path `L -> C -> W` with its multi-context amortisation is already priced
  in operation counts
  ([depth-one-routing-acquisition](../../../frontier/atlas/products/2026-12-06-depth-one-routing-acquisition.md),
  `data/heldout_blocks.tsv` SHA-256 `a64fc595…7e4b6f`). This investigation imports those counts for
  the on-demand cost; it does not recount or retime them.
- Building `D_w` and deriving inside it, timed against direct construction, belongs to the live
  investigation `permutation-product-discovery--derived-acquisition-by-composition` (lead 4). No
  derivation is timed here.
- The routing byte formula is the passing `derived_select_rle_u8` arm of
  [derived-column-routing](../../../frontier/atlas/products/2026-12-06-derived-column-routing.md),
  generalised only in field widths when a section exceeds 16-bit indices.

## Definitions

Per held-out block with BWT column `L` (length `n`, `r(L)` runs, active alphabet size `sigma`):

- A **section** `W = I(w)` is the row interval of a context `w`; its occurrences in text order
  `p_1 < … < p_k` (cyclic) give return words `u_i = T[p_i, p_{i+1})`. `F_W` numbers distinct
  outgoing words in row order (equal words are contiguous, which the probe checks by comparing the
  count of row-order changes with the number of distinct words); `L_W(j) = F_W(rho_W(j))` with
  `rho_W` the backward first return. Statistics: `k = |W|`, `sigma_W`, `r(L_W)`, `H_0(L_W)` in bits
  per row, and `spell_W = sum of |u|` over distinct words `u`.
- **Routing table bytes** (`derived_select_rle_u8`, generalised):
  `T(W) = k + 4 * ceil(k / 256) + r(L_W) * (cw + dw) + 32`, with code width `cw = 2` if
  `sigma_W <= 65,536` else 4 and band-delta width `dw = 2` if `k <= 65,536` else 4. At `cw = dw = 2`
  this is the receipt's formula (`32` approximates its primary-rule metadata). **Packed edges**:
  `P(W) = 4k`.
- **Dictionary bytes** `D(W) = 8 * sigma_W + spell_W` (one 64-bit span per distinct word plus raw
  spelling, unpadded). A **decode-capable** table is `T(W) + D(W)`: anchors, routing and spelling
  suffice to emit the block.
- **Depth-one storage for one letter** `c`: `S_1(c) = T(I(c))`, plus `8` bytes per target section
  interval. Because every `W`-return word is a concatenation of `C`-return words (unique
  factorisation), the decode-capable form is `T(I(c)) + D(I(c)) + 8 K`.
- **All-letter depth-one storage** `S_1 = sum_c T(I(c))` and its decode-capable form
  `sum_c (T(I(c)) + D(I(c)))`. **Full ordered interval tree**: the unlabelled tree of all context
  intervals, priced succinctly as balanced parentheses, `2 (n + m)` bits, where `m` is the number of
  distinct internal intervals of width `>= 2` (internal suffix-tree nodes, from the circular LCP).
- **Raw column** `n` bytes: `L` itself determines the whole family.
- **Contexts**: the top trigram `W = I(w)` (longest interval, tie smallest `lo`) and the prior
  probe's ranked top-`K` trigrams inside `C = I(w[0])`, `K in {1, 2, 4, 8, 16}`, together with the
  nested chain `C ⊇ B = I(w[0] w[1]) ⊇ W`.

## Frozen questions and decision rules

**E0 (exactness and reproduction; any failure halts metrics until reconciled).** Reproduce
`sum n = 104,398,845`, `sum r(L) = 7,508,693`, per-block `c_len`, `w_len` and `r_D_w` of the prior
probe's `heldout_blocks.tsv` exactly, and its `n_trigrams_in_C`. For every computed section:
contiguity holds (row-order changes `= sigma_W - 1`), `rho_W` is a permutation, and the
derived-BWT identity `LF` of `L_W` equals `rho_W`. For every top trigram `W`, rebuild `L_W` from
`L_C` and the interval alone (the theorem's construction: forward excursions of `C`-codes, adjacent
sequence comparison, induced routing) and match the directly spelled `L_W` with `0` mismatches.

**Q1 (census by depth).** For `C`, `B`, `W` on every block: `k`, `sigma_W`, `r(L_W)`, `H_0`,
`T`, `P`, `D`, `T + D`. Plus all-letter `S_1`, its decode-capable form, the full tree bits and
`n`. Descriptive.

**Q2 / D1 (storage against per-context tables).** For each `K`, over blocks with at least `K`
trigrams inside `C`: routing-only ratio `R_K = (T(C) + 8K) / sum_j T(W_j)` and decode-capable
ratio `R'_K = (T(C) + D(C) + 8K) / sum_j (T(W_j) + D(W_j))`. Depth-one storage is
**byte-favourable at `K`** iff the ratio summed over those blocks is `<= 0.75`. `K*` (and `K'*`)
is the least such `K`, or none.

**Q3 / D2 (all-letter storage).** The all-letter pair is a **viable stored representation of the
block** iff `S_1 + tree bits / 8 <= n` summed over the 116 blocks (it must at least beat storing
`L`, which determines it). Otherwise it is a scoped negative: storing it is dominated by storing
`L`.

**Q4 / D3 (on-demand reconstruction).** For each target `W_j`, count the literal construction's
operations from stored `L_C`: `|C|` forward excursion steps per context plus the exact number of
`C`-code comparisons the adjacent-sequence test makes. Import the prior probe's labelled
`C_to_W_lab_sub` per-context band-elimination counts (multi-context totals, `multi_context_summary.tsv`).
On-demand reconstruction is **cheap at `K`** iff `min(literal, imported labelled sub) / K <= 0.10 n`
summed over blocks (each context costs at most a tenth of one decode).

**Verdict.** **PASS** iff `K*` exists in `{1, 2, 4, 8, 16}` and D3 holds at `K*`; the stored pair
then opens a separately registered consumer or constructor question. Otherwise **STOP** for
depth-one-plus-interval-tree storage as a decoder representation on held-out Wikidata, naming
which of D1, D2 and D3 failed, with a `dead-ends.tsv` row. D2 is reported with the verdict but
does not by itself decide it.

## Budget and deliverables

- **Budget:** 3 active hours, this container only; no timings, workstation, spending or launches.
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452`) via `bench/wikidata.py`,
  SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; held-out = the last
  116 of 233 Open-admitted blocks (admission code copied unchanged from the prior probe).
- **Deliverables:** standalone `#![forbid(unsafe_code)]` Rust probe crate (public `mibz2` API only)
  in this directory; append-only `INVESTIGATION.md`; raw per-block TSVs and `data/SHA256SUMS`;
  Atlas product receipt `frontier/atlas/products/2026-12-06-depth-one-interval-tree-storage.md`;
  a delta; a `dead-ends.tsv` row on STOP.
