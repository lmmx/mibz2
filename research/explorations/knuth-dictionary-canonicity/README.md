# Canonical sharing in the A6b word dictionary: Knuth's unique table, memo cache and hash-consing

Investigation `explore--knuth-dictionary-canonicity` (4 December 2026), drawing on the read-only
inventory of TAOCP fascicles at `spin-arb/knuth-fascicles@ad101d65` and on `src/open/endpoint.rs` at
master `1f1083a0`.

## Question

OpenCells' A6b construction eliminates an auxiliary interval exchange (`Elim::eliminate`), building
each surviving node's word by concatenation (`Elim::join`, with `power` for the Zorich-style
spirals). The words are then numbered by `Dictionary::code`, which uses two direct-mapped tables
in the dead edge arena: `pairs`, keyed by (rule id, retained byte), and `contents`, keyed by a hash
of the word's bytes (4,096 slots). A collision in either overwrites the slot.

TAOCP 7.1.4 (inventory concepts `unique-table`, `memo-cache`, `binary-decision-diagram`, all
`pf1b:7.1.4`) makes a sharp distinction between two such tables. A **memo cache** of operation
results may be direct-mapped and lossy, because a forgotten result is recomputed. The **unique
table** from (V, LO, HI) to a node must be exact, because a BDD's canonicity, and so equality by
pointer, depends on it. `pairs` is a memo cache in exactly Knuth's sense. `contents` is a lossy
unique table, and `join` makes a new rule on every call, with no hash-consing. So the questions
were:

1. How many duplicate codes does the lossy `contents` table mint on real blocks? What would an
   exact unique table save in codes, table bytes, spelling and band references?
2. The spelling buffer also holds expansions that no code points to: a word spelled, found already
   present, and kept because child memo offsets may point into it. Where do these orphan
   expansions come from: memo-cache misses on a repeated (rule, byte) key, or different rules
   spelling the same word?
3. Would BDD-style hash-consing of `join(left, right)` (a unique table on rule pairs) remove the
   rest?

## Method

The method was a test-only census (`census.patch`, applied to master `1f1083a0`; not merged). It
runs the shipped `OpenCells` admission (`OpenCellsOf::<false>::cap`, `within_cap`) and
`Kernel::try_run::<true, true>` on every block of the pinned `corpora/wikidata.bz2` (SHA-256
`82f65ace…`, 431 blocks, 209.7 MB decoded, built from `origin/bench-data` windows). It then
compares the kernel's minted codes against an exact `HashMap` over word contents. `cfg(test)`
thread-local tallies inside `Dictionary::code` and `Elim::join` classify every lookup and join.
They key per block on the rule id and the byte, or on the (left, right) rule ids. Run it with:

```sh
git apply research/explorations/knuth-dictionary-canonicity/census.patch
MIBZ2_DICT_CENSUS=corpora/wikidata.bz2 cargo test --release --lib dict_census -- --ignored --nocapture
```

The default build has no `a6b-endpoint-redesign`, so this is the shipped `induced` path.
`data/wikidata-dict-census.tsv` holds the per-block rows and the totals. The counts are
deterministic: they depend only on the input and the code, not on the machine.

## Results (233 Open blocks of 431)

| quantity | value |
|---|---:|
| codes minted (words) | 187,032 (p50 827 / max 1,456 per block, against 4,096 `contents` slots) |
| duplicate codes (same word as an earlier code) | **51 (0.027%)**, of which 36 long, in 49 blocks |
| long-word bytes, as minted vs exact | 6,853,148 vs 6,850,618 (**−2,530 B, −0.037%**) |
| band references to a duplicate code | 96 of 827,858 (0.012%) |
| spelling buffer | 10,125,582 B. 3,272,434 B (32.3%; per-block p50 32.6%) are orphan expansions |
| orphan expansions | 40,392. **0** of them repeat a (rule, byte) key seen earlier in the block |
| `pairs` hits / misses | 52,959 / 315,908. **0** misses minted a new code for a repeated key |
| `join` calls | 1,647,746. 367,087 (22.3%) repeat an earlier (left, right) pair |
| long joins (≥ 16 bytes) | 393,324, of which **3,828 (0.97%)** repeat an earlier pair |

1. **The lossy unique table is effectively exact.** Its load factor is at most 0.36, so an exact
   unique table would remove 51 codes and 2.5 KB of 10.1 MB of spelling across the whole corpus.
   Nothing downstream needs "equal word implies equal code". This is unlike a BDD, where
   canonicity is the point. So the lossy table is not merely acceptable: it is sound, and its
   price is now measured at about zero.
2. **The memo cache loses nothing that matters.** No orphan, and no new code, came from a
   (rule, byte) key that the block had already seen. Every orphan is a word that a *different*
   rule id spelled again.
3. **Hash-consing `join` is not operative either.** The 22% of joins that repeat a pair are almost
   all short inline words, whose rule is a 16-byte payload write that a hash probe would not
   undercut. Only 3,828 long joins repeat, about a tenth of the 40,392 orphans. The orphans are
   therefore mostly **the same word reached through a different bracketing**:
   `join(join(a, b), c)` and `join(a, join(b, c))` get different ids. A unique table on (left,
   right) cannot detect this. In a BDD, canonicity comes from the fixed variable order. Words under
   associative concatenation have no such order.
4. **The remaining non-canonicity is cheap.** 3.27 MB of redundant expansion on a 209.7 MB output
   is 1.6% of output bytes in `extend_from_within` copies, plus one hash and one `memcmp` for each
   of the 40,392 orphans. Against the dictionary phase, 30% of A6b in
   `frontier/surface.tsv` row `C-A6b`, this is a small fraction (derived, not timed: the copies and
   compares are about 2% of the bytes the phase already spells and hashes). The orphan bytes are never read by the walk,
   because no code points to them. At p50 44.5 KB of spelling per block, the orphans' 32% does not
   change cache residency against the per-block `edges` of hundreds of kilobytes.

## Verdict and the precise deficiency

Knuth's canonical-sharing machinery is not operative on this dictionary. The shipped lossy design
is already at the dedup optimum that an exact unique table or a memo cache can reach: 99.97% of
codes are distinct words. The residue is a non-canonicity of the grammar, not of the tables.

The inventory has the right *diagnosis* but not the *operative substance*:

- **Present:** the unique-table/memo-cache distinction and the reasons for it (`pf1b:7.1.4`), and
  canonical forms for Boolean functions under a variable order (`binary-decision-diagram`).
  Lyndon words (`prime-string`, `v4f2:7.2.1.1`) give a canonical factorization of a *finished*
  word.
- **Missing:** a canonical, *incremental* naming of words under concatenation. Equal strings would
  get equal names in O(1) or polylogarithmic time per `join`, whatever the bracketing. Examples are
  locally consistent parsing and signature encodings (Mehlhorn–Sundar–Uhrig; Alstrup–Brodal–Rauhe's
  dynamic strings), recompression (Jeż) and balanced canonical straight-line programs. None of
  these is in TAOCP Volume 4 or its pre-fascicles. Recomputing the Lyndon standard factorization
  of each joined word costs time linear in the word's length per join, which is the very spelling
  work it would save.
- **Why it would hardly matter here:** even a perfect canonical scheme could save at most the
  40,392 orphan expansions (3.27 MB) and 51 duplicate codes. On this workload that is a small fraction of A6b's
  dictionary phase (derived, not timed), so the deficiency does not block the 10 GB/s direction.

Other inventory mechanisms checked against the same code paths while choosing this question
(source inspection only, not measured here):

| inventory concept | mibz2 status |
|---|---|
| `rightmost-bit-operations`, `sideways-addition`, `bit-extraction-by-delta-shifts` (7.1.3) | Absorbed: `runs::front_avx2` builds 64-symbol `lit`/`one` bitmaps and counts runs with `pext`, `tzcnt` and `popcnt` |
| `zero-byte-test` (7.1.3) | Superseded on target by the AVX2 RLE1 scan (`rle::unrle_avx2_2load`) |
| `cyclic-redundancy-check` by two MXORs (pf1a eq. 182–183) | Not operative on the i9-10900K: GFNI, the x86 analogue of MXOR, is absent on Comet Lake, and a PCLMULQDQ fold (`crc::clmul_update`) is already shipped |
| `sparse-set` / generation stamps (O(1) clear) | Absorbed as the generation-tagged `GenCache` of the opt-in `a6b-endpoint-redesign` path |
| interval exchanges, Rauzy–Veech/Zorich induction, straight-line programs, prefix-code (Huffman) decoding, BWT/MTF, random-permutation cycle statistics | Absent from the inventory: TAOCP Volume 4 and the MMIX fascicle do not treat them |

## Next

None is owed. The dictionary needs no change. A future grammar redesign that makes `join`
associativity-normal would need the missing substance above, and its ceiling on this workload is
the orphan figure measured here.
