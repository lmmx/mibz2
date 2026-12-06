# Investigation: a global certificate for long chains (derived-BWT campaign, lead 2)

Append-only record for `permutation-product-discovery--long-chain-global-certificate` (mechanism
`phi-phrase-chain-certificate`). Registration frozen at `808ef8cfeb486fa7e1b4f76e87af4ce30e79e568`
([`registration.md`](registration.md), SHA-256
`5721b05114616dd8474d38b9b5bd544797e5ef5611f384598f334634feec6e50`) before any implementation,
check or census.

## Pins

- Base: `origin/master` `45d083191ea4b7a9f378251ff1863f4bd48c8c2b`.
- Corpus: `wikidata.bz2` rebuilt from `origin/bench-data` (`bench/wikidata.py build`, 431 blocks,
  0 windows failed), SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
  Admission: `src/open_core.rs` byte-identical to `irreducible-chain-derived-runs` (SHA-256
  `92a27156…5382`); 233 admitted, held-out = last 116, `n = 104,398,845`.
- Census code: `src/main.rs` is the earlier probe's census with its row-for-row assertions kept
  (direct `L_D` against first chain hits, `r_D = hits + 1`), plus the Q2 tally and Q3 tries.
  `#![forbid(unsafe_code)]`, `cargo fmt` and `cargo clippy --release -- -D warnings` clean.
- Machine: this session's container, `rustc 1.97.0`; counts only, nothing timed. Census 21 s;
  exhaustive check 4.3 s. Hashes in `data/SHA256SUMS`.
- **Pin reproduction:** `Σ r_D = 741,399`, hits `741,283`, `C_bnd = 21,069,647`,
  `C_word = 34,522,200`, `Σ σ_D = 422,571`, all equal to the receipts.

## Q1: chains are the r-index's Φ-phrases

Index a pair by its lower row `y` (pair `(y−1, y)`, `1 ≤ y < n`) and let `q` be the text position
of row `y`'s rotation. `Φ(q)` is the text position of row `y − 1` (Kärkkäinen–Manzini–Puglisi; the
r-index's `Φ`). Then `L[y] = T[q−1]` and `L[y−1] = T[Φ(q)−1]`, so:

- the pair is **irreducible** (an `L`-run boundary, a chain terminal) iff `T[q−1] ≠ T[Φ(q)−1]`:
  the copy of `T[q..]` from `T[Φ(q)..]` breaks one letter to the left. This is exactly the r-index
  sampling rule; call such `q` a **phrase start**.
- if the pair is reducible, `Λ` maps it to the pair of rows `LF(y−1), LF(y)`, whose rotations
  start at `Φ(q)−1` and `q−1`, adjacent (chain Lemma 1). So the pair at `q − 1` exists and
  `Φ(q−1) = Φ(q) − 1`.

Hence `Λ^-1` moves a pair from text position `q` to `q + 1`, a chain is the stretch from a phrase
start `q₀` up to the next phrase start (or the position of row 0, which carries no pair), and
**inside a phrase `Φ` is a constant shift**. Chain length = phrase length; the `r − 1` phrases
partition the `n − 1` positions that carry a pair. With the chain first-hit theorem:

> **`r_D(I(w)) − 1` is the number of Φ-phrases that contain the start of a non-top occurrence of
> `w`** (an occurrence whose row lies strictly inside `I(w)`), and each run boundary of `L_D` is
> the occurrence nearest its phrase's start, in text order. The hit offset `h` is that
> occurrence's distance from the phrase start.

So the derived column's run count is a **phrase-coverage count**: how many phrases of the
bidirectional parsing that the BWT runs induce are touched by occurrences of `w`. Occurrences of
`w` later in the same phrase are copies (constant `Φ` shift), and so repeat the derived letter.

The converse of the constant-shift statement fails: `Φ` can be a constant shift across a phrase
start by coincidence, so phrases must be cut by the letter rule, not by the shift.

**Exhaustive check** (`check_phi_phrases.py 14 9`, independent of `LF` and `Λ`: rotations sorted
directly, `Φ` from the sorted order, phrases from the letter rule, `L_D` boundaries from backward
return words), every primitive text, every occurring `w` with `1 ≤ |w| ≤ 3`
(`data/exhaustive.txt`):

| alphabet | primitive texts | cases `(T, w)` | boundaries | phrases | coincidental constant-shift breaks | failures |
|---|---:|---:|---:|---:|---:|---:|
| `{a,b}`, `n ≤ 14` | 32,474 | 408,180 | 599,512 | 183,182 | 0 | 0 |
| `{a,b,c}`, `n ≤ 9` | 29,358 | 475,008 | 223,792 | 136,762 | 3,770 | 0 |

Asserted per text: phrase starts = irreducible pairs; `Φ` a constant shift inside every phrase;
phrase lengths sum to `n − 1`; per `w`, first non-top occurrence per phrase = direct `L_D`
boundaries. Observed, not proved: on two letters no coincidental constant-shift break occurs in
this range.

**What a global certificate is, therefore.** Chain length is phrase length, so an exact
certificate of chain lengths is the set of phrase starts in text order: the run-boundary
suffix-array samples. The best measured recovery of those samples without a unit `LF` lap is
weight-only Rauzy–Veech induction at 1.68–1.87 `r` steps on admitted Wikidata, the same count as
the shipped Cells induction (gemini-neon record, round 5); Kempa's `O(n / log n + r log⁵ n)` is
asymptotic only. Given the samples, `Φ` becomes a move structure over `r` intervals and the
boundary set of `L_D` needs one `Φ` step per row of `I` (from a toehold in `I`, marking the
text-smallest occurrence per phrase id): `|I|` steps instead of `Σ(h+1)`.

## Q2: cheap certificates from the RLE2 stream (feature family F)

Feature per `L`-run boundary: the two letters and the two adjacent run lengths (each capped at 8);
132,774 distinct values. Groups ordered by in-sample hit rate (the best certificate in F, fitted
on the very blocks it is scored on). Curve: `data/certificate_curve_1pct.tsv` (full per-group
curve regenerable; its hash is `data/full_curve.sha256`).

| hits retained | boundaries kept | discarded |
|---:|---:|---:|
| 50 % | 12.6 % | 87.4 % |
| 80 % | 35.4 % | 64.6 % |
| 90 % | 48.7 % | 51.3 % |
| 95 % | 60.5 % | 39.5 % |
| **99 %** | **71.9 %** | **28.1 %** |
| 100 % | 82.5 % | 17.5 % |

**Rule Q2: FAIL.** At 99 % of hits retained the optimal F-certificate discards 28.1 % of
boundaries, against the frozen ≥ 50 %. In-sample fitting makes this an upper bound on F's value,
so the fail is final for F. Local run shape carries real signal (half the hits sit in an eighth
of the boundaries), but the tail of hits is spread across common run shapes, consistent with the
locality obstruction.

## Q3: pricing the certificate route (held-out totals)

| term | steps | `/ n` |
|---|---:|---:|
| `cert`: run-boundary samples at 1.68 `r` | 12,614,604 | 0.1208 |
| `walk` = min(`Σ(h+1)` = 10,929,786; `|I|` = 2,831,933) | 2,831,933 | 0.0271 |
| `spell_run` (one walk per run, `= C_word`) | 34,522,200 | 0.3307 |
| `spell_prefix` (trie of return words from the run's first row) | 15,367,677 | 0.1472 |
| `spell_suffix` (trie from the return end) | 13,388,010 | 0.1282 |
| `Σ` distinct-word lengths / `spell_floor` (`+ r_D`) | 22,113,574 / 22,854,973 | 0.2118 / 0.2189 |
| **`cert + walk + min(spell_suffix, spell_prefix)`** | **28,834,547** | **0.2762** |
| free certificate: `walk + spell_floor` | 25,686,906 | 0.2460 |
| free certificate: `walk + min(spell_suffix, spell_prefix)` | 16,219,943 | 0.1554 |
| reported only: `OpenCells` pair updates | 13.53M | 0.130 |

Per block: `cert + walk + spell` is 0.207–0.617 `n` (median 0.232; 77 of 116 blocks at or below
0.25 `n`); with a free certificate 0.117–0.294 `n` (median 0.132). `r / n` is 0.053–0.200 and
the heavy-`r` blocks carry the sum. Suffix sharing beats prefix sharing on 108 of 116 blocks;
`spell_suffix` (13.39M) is close to `v4d`'s 12.00M elimination steps, the form that already
exploits it.

**Decision (frozen rule): not promising.** `0.2762 n > 0.25 n`. The scoped-STOP clause is not
triggered (`walk + spell_floor = 0.2460 n ≤ 0.25 n`), so the result is the gap per term:

- the **binding term is the certificate**: 0.121 `n`, which is Cells' own induction count; the
  exact certificate costs as much as the decode it is meant to shortcut;
- with the certificate free, chain-seeded acquisition with shared spelling is 0.155 `n`: under
  the gate, still above `OpenCells`' 0.130 `n`;
- `walk` falls by 3.9× once the certificate exists (`|I|` against `Σ(h+1)`), so walking is no
  longer the issue; spelling is (0.128 `n` even shared).

Optimism left uncharged: building the `Φ` move structure (sorting `2r` samples), finding the
toehold, and the fact that a trie node count is a lower bound on any spelling that must read
letters to locate itself in the trie. A note on the registration: `spell_floor` was registered as
an optimistic floor, but tries share letters across distinct words, so both trie forms are below
it. It is not a lower bound; the rule used it only for the STOP clause, which it does not trigger.

## What this settles and the next question

- **Settled (proof + 883,188 exhaustive cases + 116/116 blocks):** chains are the r-index's
  Φ-phrases, and `r_D(I(w)) − 1` counts the phrases holding a non-top occurrence of `w`.
  Lead 2's "global certificate" exists and is exactly the run-boundary suffix-array samples.
- **FAIL (frozen rule):** the certificate route costs 0.276 `n` against 0.25 `n`; the certificate
  alone costs Cells' induction. Cheap RLE2-shape certificates (family F) cannot retain 99 % of
  hits while discarding half the boundaries.
- **Next distinct question (not taken):** where the samples are a by-product of work already
  paid (a decoder that runs Cells induction anyway), the free-certificate column applies:
  0.155 `n`, with spelling (0.128 `n` shared) the remaining term. Whether derived-letter spelling
  can be read from the phrase structure (occurrences of `w` copied along `Φ` carry their letters
  with them) rather than walked is the open part.
