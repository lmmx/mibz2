# Investigation record: `derived-acquisition-by-composition`

- **Investigation:** `permutation-product-discovery--derived-acquisition-by-composition`
- **Mechanism:** `derived-text-composition-acquisition`
- **Campaign lead:** 4 (acquisition by composition) in
  [derived-bwt-campaign-opportunities](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md).
- **Frozen registration:** [`registration.md`](registration.md), commit `cc82c948332253f123fc04f65aa85fc77f83b841`
  (SHA-256 `ba670ea078503f374307b3290b4659db79401010066586aba194ae5afb569b96`), base `origin/master`
  `ee1c887537`, pushed before any code or data.
- **Kind:** exact band-elimination operation counts with row-for-row exactness checks on the 116
  held-out Wikidata blocks. Zero timings; no `src/`, catalogue, queue or spending changes.

## Attempt 1 — the frozen census

**Code.** `src/engine.rs` is the band-elimination engine (`eliminate_sub`, `eliminate_hop`,
`compact_bands`, `verify_bands_exact`, `load_admitted`) and `src/open_core.rs` the Open admission
core, both copied verbatim from `depth-one-routing-acquisition` (only visibility widened).
`src/main.rs` builds per block: `LF`, the text by the `FL` cycle walk, suffix order and a cyclic
Kasai LCP (to name context intervals, uncharged as registered), the path `u_1 ⊂ … ⊂ u_8` under the
widest 8-gram, and the 16 widest 4-grams with their prefix trie. Every product partition is checked
row for row against a brute-force first return of `LF` (`verify_bands_exact`), in both metrics.
`derived r_D` is computed independently from backward return words compared byte for byte.

**Corpus.** `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` with
`bench/wikidata.py build` (431 blocks, 0 windows failed; libbzip2 and lbzip2 checks), SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (matches the spec). Admitted
233, held out the last 116.

**Deviation recorded before reading the totals.** The registration lists "peak live bands per arm"
as a memory proxy. The copied engine does not expose live-band peaks and I did not modify it;
the record reports the band count of every intermediate product (`bands_d`, and merged unlabelled
`merged_d`) instead. No decision rule uses this quantity.

**Process note.** A first full run was started from a build whose `main.rs` then failed `clippy`
(`contains_key` followed by `insert`). That run was killed before it finished and its partial
output was deleted unread; the fix (`entry` API) changes no behaviour. The census below ran from
commit `5f987dd28231eef742fb0779d336f17791cf80c5` (4 threads, 3 min 19 s wall, not a measurement).

## Results (`data/heldout_blocks.tsv`, `data/summary.txt`)

**E0 PASS:** 116 blocks, `Σn = 104,398,845`, `Σr(L) = 7,508,693`. **Gate E PASS:** every product
partition in every arm and both metrics (8 direct, 8 chain, 7 + 3 `via`, 2 doubling, 6,764 trie
nodes, 1,856 tree targets with their direct and first-letter products, per block) equals the
brute-force first return row for row; no mismatch. Chain products' band counts equal the
independently computed `r(L_{u_d})` at every depth.

The path (sums over blocks): `|I(u_1)| = 0.0792 n` (`r_D = 839,035`), `|I(u_2)| = 0.0135 n`
(`417,667`), `|I(u_3)| = |I(u_4)| ≈ |I(u_5)| = 0.0112 n` (`≈ 364,500`), `|I(u_8)| = 0.0060 n`
(`274,335`). The widest 8-gram is a JSON-key run, so depths 3 to 5 usually refine nothing.

| arm (Σ over 116 blocks) | `E_sub` | `/ n` | vs direct | `E_hop` | `/ n` | vs direct |
|---|---:|---:|---:|---:|---:|---:|
| direct(4) | 15,296,581 | 0.1465 | 1 | 42,930,578 | 0.4112 | 1 |
| **chain(4)** | 14,923,285 | 0.1429 | **0.9756** | 24,165,095 | 0.2315 | **0.5629** |
| direct(8) | 15,574,339 | 0.1492 | 1 | 50,786,172 | 0.4865 | 1 |
| **chain(8)** (primary) | **15,290,168** | 0.1465 | **0.9818** | 24,548,508 | 0.2351 | **0.4834** |
| best via: via(1,8) | 15,385,537 | 0.1474 | 0.9879 | 24,808,424 | 0.2376 | 0.4885 |
| via(2,8) / via(3,8) | 15,529,840 / 15,663,487 | | 0.9971 / 1.0057 | 39,600,385 / 43,310,777 | | 0.7797 / 0.8528 |
| doubling(8) | 15,290,167 | 0.1465 | 0.9818 | 24,548,527 | 0.2351 | 0.4834 |

Per block, `chain(8)/direct(8)` in `E_sub` lies in `[0.886, 1.030]` (22 of 116 blocks `≤ 0.90`);
in `E_hop` in `[0.402, 0.589]` (116 of 116).

Per-level cost of `chain(8)` (`E_sub`): `12,728,156; 2,019,291; 175,717; 121; 30; 169,952;
143,384; 53,517`. The first level is **83.2%** of the chain (`E_hop` 86.5%). Levels 2 to 8 together
cost `2,562,012 = 0.0245 n` (`0.34 r(L)` steps) for seven further derived columns.

Direct cost hardly depends on the target in `E_sub`: `0.1219 n` to `u_1`, `0.1492 n` to `u_8`
(`1.70` and `2.07` steps per `L` run). In `E_hop` it grows with depth (`0.2035 n` to `0.4865 n`),
because each surviving piece hops through more eliminated bands; composition caps that growth.

Tree (16 widest 4-grams per block, 1,856 targets, 6,764 trie nodes):

| | `E_sub` | `/ n` | `E_hop` | `/ n` |
|---|---:|---:|---:|---:|
| direct_sum(16) | 244,192,262 | 2.339 | 712,878,283 | 6.828 |
| first_letter(16) | 191,734,439 | 1.837 | 386,575,556 | 3.703 |
| **tree(16)** | **191,078,504** | 1.830 | **381,394,002** | 3.653 |
| tree / direct_sum | **0.7825** | | **0.5350** | |
| tree / first_letter | 0.9966 | | 0.9866 | |

## Decisions (frozen rules)

- **D1 — FAIL** (`E_sub` `0.9818× > 0.90×`; also `0.9756×` at `D = 4`). Composition does not
  make a single deep column materially cheaper to acquire in the primary metric. In `E_hop` it
  halves the cost (`0.4834×`), but the best `E_hop` arm (`0.2351 n`) is still dearer than direct
  `E_sub` (`0.1492 n`), so the cheapest single-target acquisition measured is `E_sub` `chain(8)` at
  `0.1465 n`, 1.8% below direct.
- **D2 — FAIL** as a geometric law. Levels after the first are small (`l_2/l_1 = 0.159`,
  `l_3/l_2 = 0.087`) but do not decay monotonically: they follow how many rows a refinement drops
  (zero at depths 4 and 5, then `169,952` at depth 6). Per parent band the cost of a proper step is
  `0.4–2.4` steps, so a level costs about what its parent column's runs cost, not a fixed fraction
  of the previous level.
- **D3 — FAIL** (`E_sub` `0.7825× > 0.50×`; `E_hop` `0.5350×`). The trie adds almost nothing over
  factoring through each target's first letter (`0.9966×`): the 16 targets span many first
  letters, and each first-letter column costs a full first level of `≈ 1.7` steps per `L` run.

**Mechanism.** In the dual of `v4d`'s endpoint elimination the work is eliminating the complement of
the target, about `1.7–2.1` piece substitutions per run of `L`, and it is almost the same whatever
the target's depth. Composition therefore cannot move the first level; it makes everything after
the first level cheap (`0.0245 n` for seven deeper columns on the path). Acquisition cost along the
context tree reduces to the cost of the first derived column, `≈ 0.12 n` steps here, which is the
open item of the composition note §3: obtaining that first column without eliminating `L`.

**Scope.** Exact band-elimination counts in the registered model only. Context intervals and `η`
spelling were not charged. Steps are not time; the campaign's binding gap is measured time, which
this take does not measure. Not a lower bound for other constructors.

**Next question (not taken).** A first level that is not a single context: a root `A_U` that is
the union of the first-letter sections the targets need, eliminated once, then split. The
`depth-one-routing-acquisition` STOP priced all-`σ` halving at `1.24 n`; a target-driven subset
with `|U| ≈ 12` is untested.
