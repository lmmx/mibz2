# Acquisition by composition along the context tree: STOP, and an r(L) floor for every word-valid chain

**Kind:** held-out Wikidata operation-count census, plus a structural floor proved and asserted on
every run. Diagnostics and mathematics only: no timings, no consumer benchmark, no `src/` or
`frontier/atlas/catalog.json` edits.

**Investigation:** `permutation-product-discovery--derived-text-composition-acquisition`
(mechanism `derived-text-composition-build`), derived-BWT campaign lead 4.
**Frozen registration:** [`registration.md`](../../../research/permutation-product-probes/derived-text-composition-acquisition/registration.md)
at `4b40757e` (SHA-256 `b7fc8e3e…6e68`), base `origin/master` `ee1c8875`. Record:
[`INVESTIGATION.md`](../../../research/permutation-product-probes/derived-text-composition-acquisition/INVESTIGATION.md);
manifest `data/SHA256SUMS`. Corpus `wikidata.bz2` (SHA-256 `82f65ace…9915`), 116 held-out
Open blocks, admission byte-identical to `depth-one-routing-acquisition`; E0 exact
(`Σ n = 104,398,845`, `Σ r(L) = 7,508,693`, `Σ k = 2,831,933`, `Σ r_D = 741,399`).

## Question

The composition theorem `D_v ∘ D_w = D_{η(v)w}` lets a deep context's derived column be built
inside a shallower derived column. Is each level of the context tree cheaper than the last, so
that a chain `L → I(u[..1]) → I(u[..2]) → … → I(u)` builds a deep column for materially less than
direct band elimination `L → I(u)`? The depth-one receipt priced one intermediate, `I(u[0])`, for
trigrams. This receipt adds the bigram intermediate and full prefix chains for top contexts of
depth 3, 4, 6 and 8. It also adds word labels, so intermediate levels may merge bands that emit
the same word, the only merge a derived column admits.

## Results (sums over 116 blocks, `E_sub` / `E_hop` per frozen model; best = cheaper per level)

| depth | direct `E_sub` | best word-valid chain | ratio | first level alone |
|---:|---:|---|---:|---:|
| 3 | 13,335,868 | full chain, word, best | **0.9374×** | 0.7831× |
| 4 | 14,365,016 | letter, raw, `E_sub` | 0.9943× | 0.9122× |
| 6 | 15,103,292 | letter, word, best | 1.0001× | 0.9408× |
| 8 | 15,574,339 | full chain, word, best | 0.9797× | 0.8173× |

- **D1 (≤ 0.50× direct for the trigram consumer): STOP.** Routing-only merging, which a derived
  column cannot use, reaches `0.9285×`. The probe independently reproduces the depth-one Q5
  figure (`0.9467×`).
- **D2 (each level cheaper than the last in ≥ 90% of blocks at every depth): fails**
  (100%, 38%, 91%, 9.5%). The aggregate descent after the first level is steep
  (`10.44M → 1.68M → 0.38M` at depth 3), but the first level carries 78–94% of every chain.
- **D3 (deeper contexts): no opportunity.**
- **Word merging between levels does nothing:** every level's output is already the derived
  column's maximal equal-word runs (`925,000 = r(L_C)` entering level 2), as the
  induction-band correspondence predicts.

## Floor

**Proposition.** Start from `L`'s run bands, with any intermediate sections, any elimination order
and any equal-word merging. Reaching a target section `T` then costs at least `F(T)`
substitutions, where `F(T)` is the number of maximal pieces of `L`-runs outside `T`. The reason:
a band's rows emit one word, whose first letter is `L` of each row, so every word-valid band lies
inside one `L`-run. Each such piece outside `T` must be removed by at least one elimination,
which costs at least one substitution in a single-cycle block. The proof is in the record; the
bound is asserted on every valid `E_sub` run, and every band at every level was checked to lie
in one `L`-run.

On held-out Wikidata, `F(T)` is `0.9938 r(L)` (`0.0715 n`) for the trigram and `≥ 0.998 r(L)`
deeper. For the trigram it is `0.5596×` direct `E_sub`, so **no word-valid composition or
elimination order can reach D1's bar**. The best measured chain is `1.675 F`; `v4d`'s recorded
elimination (11,996,922 steps, its own endpoint count) is `1.608 F`. Starting from `L`'s runs
caps the elimination saving available to any band constructor at about 38% of `v4d`'s, which is
inferred (not measured) to be insufficient against `v4e`'s ~2.5× four-lane Open.

## Concurrent investigation

An independent lead-4 record, [`derived-acquisition-by-composition`](2026-12-06-derived-acquisition-by-composition.md)
(#2586, the depth-8 path and a 4-gram trie), reports identical totals on the cells both priced
(depth-8 direct `E_sub` `15,574,339`, chain `15,290,168`). The floor above explains its observed
1.7–2.1 steps per `L` run whatever the depth. It also bounds its proposed next step: a
target-driven union root eliminated from `L` costs at least `F(∪ T_j)`.

## Disposition and next question

STOP for composition-order band elimination of a single derived column from `L`. The
proposition identifies the escapes. One is a first level whose bands span `L`-runs: routing-only
merging does that, but it measured `0.9285×` and leaves the words unrecovered. Another is
obtaining the first level's runs without materialising `L`'s runs, from MTF/RLE2 or Huffman-stage
structure. That second escape is the composition note's §3 question and the constructor
receipt's conclusion, and it is the credible next investigation. Multi-context consumers pay the
floor once for the union of their targets (depth-one `K* = 2`).
