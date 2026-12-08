# Registration: can L_D run heads be named from Φ-phrase copies instead of walked?

Investigation `permutation-product-discovery--phi-copy-spelling` (mechanism
`phi-phrase-piece-spelling`), draws on `permutation-product-discovery--long-chain-global-certificate`
at `6f22cb1c`. Frozen before any count is computed. Counts only; nothing timed.

## Question

The long-chain receipt ([`2026-12-06-long-chain-global-certificate.md`](../../../frontier/atlas/products/2026-12-06-long-chain-global-certificate.md))
left open whether derived-letter spelling can be read from the phrase structure rather than
walked. With a free certificate its acquisition price was `walk + spell_suffix` = 0.0271 + 0.1282 =
0.155 `n`, against `OpenCells`' 0.130 `n` pair updates (reported only).

Within a run of `L_D` on `I = I(top_3gram)` the return word is already copied from the row above
(the chain first-hit theorem), so the only words that need spelling are the `r_D` run heads. Read
the head row `x`'s return word backwards along `LF` (`z_0 = x`, `z_{k+1} = LF z_k`, `k < ret(x)`).
Letter `L[z_k]` equals its SA-neighbour's letter `L[z_k − 1]` exactly when `(z_k − 1, z_k)` is not
an irreducible pair, and then the pair stays adjacent under `LF`. So the word is a concatenation of
copies from the predecessor row's reading (the Φ-phrase parse), broken only at literal positions
where the letters differ.

## Quantities (held-out totals and per block)

- `N_pred`: over run heads, `Σ #{k < ret(x) : z_k = 0 or L[z_k] ≠ L[z_k − 1]}`, the literals the
  predecessor-only (Φ) copy scheme must supply. Each costs at least one dependent step to locate,
  so `N_pred` is a **naming lower bound** for that scheme, before resolving what the copied
  letters are.
- `N_best`: the minimum number of pieces when each piece may copy from either SA-neighbour
  (`z−1` or `z+1`, fixed within the piece) and a position matching neither is a one-letter literal
  piece; computed greedily (optimal for this interval cover). A lower bound for two-sided copying.
- Parity: `Σ r_D` = 741,399 and `C_word` = Σ head `ret` = 34,522,200 on the 116 held-out blocks
  (both pinned by the long-chain receipt). A mismatch voids the census.

Corpus and admission identical to the long-chain receipt: `wikidata.bz2` SHA-256 `82f65ace…9915`,
233 admitted blocks, held-out = last 116, `n = 104,398,845`.

## Decision rule (frozen)

Let `X = min(N_pred, N_best)`.

- **STOP (copy-naming closed):** `0.0271 n + X ≥ 0.130 n`, i.e. `X ≥ 0.1029 n` (10.74M). Naming
  run heads from copies cannot beat `OpenCells` even with a free certificate and free resolution.
- **ROOM (lower bound only):** otherwise. This is not a constructor result: certificate (0.121 `n`),
  resolution of copied letters, derived-letter ranking and trie/sort costs are uncharged; the next
  question would be resolution cost.

Also reported, not decided on: `X` against `spell_suffix` (13.39M), the share of `X` from blocks
with `r/n > 0.1`, and the per-block distribution.
