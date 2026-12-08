# Φ-copy naming of derived-column run heads: the literals are exactly the L-runs

Investigation `permutation-product-discovery--phi-copy-spelling` (mechanism
`phi-phrase-piece-spelling`). Registration frozen at `50c575f5` ([`registration.md`](registration.md))
before any count. Draws on `permutation-product-discovery--long-chain-global-certificate` at
`6f22cb1c`. Counts only; nothing timed.

## Pins

- Base: `origin/master` `42b7c1b8`.
- Corpus: `wikidata.bz2` rebuilt from `origin/bench-data` (`bench/wikidata.py build`, 431 blocks,
  0 windows failed), SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
- Admission: `src/open_core.rs` byte-identical to the long-chain probe's (SHA-256 `92a27156…5382`);
  `load_admitted` and the top-3-gram interval copied verbatim. 233 admitted, held-out = last 116,
  `n = 104,398,845`.
- Machine: session container, `rustc 1.99.1`. Census 2.7 s. `#![forbid(unsafe_code)]`,
  `cargo fmt` and `cargo clippy --release -- -D warnings` clean. Hashes in `data/SHA256SUMS`.

## Parity (void condition)

`Σ r_D = 741,399` and `C_word = 34,522,200`: both equal the long-chain receipt. The census is valid.

## Result (held-out totals)

| quantity | count | `/ n` |
|---|---:|---:|
| `r` (L-runs) | 7,508,693 | 0.0719 |
| `r_D` (run heads of `L_D`) | 741,399 | 0.0071 |
| `C_word` (letters a one-walk-per-head spelling reads) | 34,522,200 | 0.3307 |
| `spell_suffix` (cited, long-chain receipt) | 13,388,010 | 0.1282 |
| **`N_pred`: literals of the predecessor (Φ) copy scheme** | **7,508,693** | **0.0719** |
| `N_best`: pieces, two-sided greedy cover | 7,550,217 | 0.0723 |
| reported only: predecessor copy stretches between literals | 2,361,089 | 0.0226 |
| reported only: `N_pred` + copy stretches | 9,869,782 | 0.0945 |

`N_pred = r` on every one of the 116 blocks. Per block `N_pred / n` is 0.053–0.200 (median 0.060);
the 17 blocks with `r/n > 0.1` carry 25.8 % of it. `X = min(N_pred, N_best) = 0.0719 n`, 0.56× the
shared suffix-trie spelling.

**Frozen rule:** `0.0271 n + X = 0.0990 n < 0.130 n`: **ROOM (lower bound only)**. Certificate,
resolution of copied letters, derived-letter ranking and sorting are uncharged.

## The literal identity (why `N_pred = r`)

For a non-head row `y` of a run of `L_D` (same return word as `y − 1`), the pair
`(LF^k(y−1), LF^k y)` stays adjacent for every `k < ret(y)`: adjacency survives an `LF` step exactly
when the two `L` letters agree, and a disagreement at some `k < ret` would make the words differ.
So a non-head reading contains no literal, and every literal position (`z = 0` or
`L[z] ≠ L[z−1]`) on an `LF` cycle that meets `I` lies on exactly one head reading, because the `I`
rows cut each such cycle into returns. Hence

> `N_pred` = the number of `L`-run starts on the cycles meeting `I`; for a primitive block, `r`.

Checked exhaustively (`src/main.rs exhaustive`) on every column over `{a,b}`, `n ≤ 12`, and
`{a,b,c}`, `n ≤ 8` (18,025 columns, multi-cycle and non-primitive included; 145,896 adjacency
cases), with the top-3-gram interval as `I`: 0 failures. The held-out totals are its instance.

## What this settles

- **Yes, derived letters can be carried along Φ copies, and the letters that must be supplied are
  exactly the `L`-run starts**: the run records that the production scanner already emits from the
  RLE2 stream (`runs::front`). The literal term of Φ-copy naming is therefore already paid upstream,
  which is lead 0b's "fusion" in its strongest form, at zero marginal cost.
- **What is not free is where to copy from.** Resolving a copy needs the source row of each piece,
  i.e. `Φ` at the run boundaries: the long-chain receipt's certificate, 0.121 `n`, Cells' own
  induction count. With it paid, `cert + walk + X = 0.220 n` (and 0.242 `n` with copy stretches
  charged): below that receipt's frozen 0.25 `n`, above `OpenCells`' 0.130 `n`.
- So the spelling term is no longer binding (0.128 → 0.072 `n` as a naming lower bound); the
  certificate is, as before. This does not reopen the certificate route: it moves the whole
  remaining gap onto one term.

## Not charged (optimistic)

Resolution of copied letters (a bidirectional copy scheme may need dependent chases to reach a
literal), derived-letter identity and ranking (equal words named by different copy paths),
building the Φ move structure, and the toehold. `N_pred` is a naming lower bound, not a
constructor.

## Next distinct question (not taken)

Is there a source for `Φ` at the `r` run starts cheaper than 1.68 `r` dependent `LF` steps, given
the run records are already in hand? Equivalently: is the run-boundary SA-sample set computable
from the RLBWT in fewer dependent steps than the induction (the toehold-to-all-samples problem of
the r-index), on held-out Wikidata, priced against 0.130 `n − 0.099 n` = 0.031 `n` of room.
