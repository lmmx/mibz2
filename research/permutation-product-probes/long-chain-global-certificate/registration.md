# Registration: a global certificate for long chains (derived-BWT campaign, lead 2)

Frozen on 6 December 2026 on `origin/master` `45d083191ea4b7a9f378251ff1863f4bd48c8c2b`, before any
implementation, check or census. Investigation
`permutation-product-discovery--long-chain-global-certificate`, mechanism
`phi-phrase-chain-certificate`. Draws on (provenance only)
[`2026-12-06-irreducible-chain-derived-runs.md`](../../../frontier/atlas/products/2026-12-06-irreducible-chain-derived-runs.md)
and the campaign list
([lead 2](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md)).

## Premises (read, not re-derived)

- Chain first-hit theorem (receipt above): with `Λ(i, i+1) = (LF i, LF i + 1)` defined iff
  `L[i] = L[i+1]`, each `Λ`-path ends at one irreducible pair `τ` (an `L`-run boundary), and an
  inner pair of `I = I(w)` is a run boundary of `L_D` iff it is the first inner pair met by the
  `Λ^-1` walk from its terminal. Held-out census: 741,283 hitting chains of 7,508,577 (9.87 %),
  `C_bnd = 21,069,647`, of which `Σ(h+1) = 10,929,786` and non-hitting `10,139,861`;
  `C_word = 34,522,200`; `w = top_3gram`, one context per block.
- The campaign's open item: a cheap **global** certificate identifying the hitting ~10 % would leave
  "`Σ(h+1) ≈ 0.10 n` plus shared word spelling". The locality obstruction rules out window rules of
  radius below `n − 5` only.
- Run-boundary suffix-array samples (the r-index samples) are recoverable without a unit `LF` lap by
  weight-only Rauzy–Veech induction in **1.68–1.87 r** steps on admitted Wikidata blocks, the same
  count as the shipped Cells induction
  ([gemini-neon record, round 5](../../../docs/journal/2026-11-19-gemini-neon/README.md)); Kempa
  (SODA 2019) gives `O(n / log n + r log⁵ n)` asymptotically.

## Q1 (theorem, exhaustive check)

Write `succ(x) = FL(x)` (the row of the next text position) and, for `x ≥ 1`, `Φ(x) = x − 1` read as
a map on **rotations**: `Φ` sends the rotation of row `x` to the rotation of row `x − 1`.
Conjecture: a pair `(x, x+1)` is reducible-backwards (`Λ^-1` defined and adjacent) iff
`Φ(succ(x+1)) = succ(x)`, i.e. `Φ` commutes with the text successor there. Hence the chains are
exactly the maximal text-order stretches on which `Φ` is a constant shift (the phrases of the
`Φ` / r-index parsing), chain length = phrase length, and

`r_D(I(w)) − 1 = #{phrases containing the start of a non-top occurrence of w}`,

the boundary row of each such phrase being the occurrence nearest the phrase start (text order).
Check exhaustively on every primitive text over `{a,b}` with `n ≤ 14` and `{a,b,c}` with `n ≤ 9`,
every occurring `w`, `1 ≤ |w| ≤ 3`, by an independent computation (rotations sorted directly; `Φ`
from the sorted order, phrases from `Φ` offsets in text order; no `LF`, no `Λ`), against the
direct `L_D` boundaries.

## Q2 (cheap certificates: census only, held-out set)

Feature family **F** (readable from the RLE2 stream and letter counts, no `LF`): for each
`L`-run boundary `τ`, the letters on both sides and the lengths of the two adjacent `L`-runs, each
capped at 8. Group boundaries by feature value; order groups by hit rate (the Bayes-optimal
certificate within F, fitted on the held-out set itself, hence optimistic). Report the curve
(boundaries kept vs hits retained).

**Rule Q2.** F yields a *useful* cheap certificate only if some prefix of that ordering retains
≥ 99 % of hits while discarding ≥ 50 % of boundaries. Since the fit is in-sample, a pass is a lead
needing out-of-sample confirmation; a fail is final for F.

## Q3 (pricing the certificate route, counts only, held-out set)

Terms (steps; each a dependent load or a node visit):

- `cert`: exact chain-length certificate = the run-boundary samples, charged at **1.68 r** (the
  low end of the receipt; optimistic). `cert = 0` gives the free-certificate floor.
- `walk`: boundary extraction given the certificate, the smaller of `Σ(h+1)` (walk only hitting
  chains) and `|I|` (one `Φ` step per row of `I`, deduplicating phrase ids).
- `spell`: derived letters given the boundaries. Measured forms:
  - `spell_run`: one full walk per `L_D` run (`= C_word`, 34,522,200);
  - `spell_suffix`: node count of the trie of all runs' words read from the return end (suffix
    sharing, the form `v4d`'s DAG exploits);
  - `spell_prefix`: node count of the trie read from the run's first row;
  - `spell_floor = r_D + Σ_{distinct words} |word|` (every distinct word spelled once, every run
    labelled in one step: an optimistic floor, not a constructor).

**Decision rule.** The certificate route of lead 2 is *promising* only if
`cert + walk + min(spell_suffix, spell_prefix) ≤ 0.25 n` summed over the held-out set. If even
`0 + walk + spell_floor > 0.25 n`, it is a **scoped STOP for every global certificate**, and the
binding term is named. Otherwise the result is the measured gap per term. `OpenCells`' 13.53M
pair updates (`0.130 n`) are reported alongside, not gated.

## Pins and budget

Corpus `wikidata.bz2` rebuilt from `origin/bench-data` (`bench/wikidata.py build`), SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; admission copied verbatim from
`irreducible-chain-derived-runs` (233 admitted, held-out = last 116). Must reproduce
`Σ r_D = 741,399` and `C_bnd = 21,069,647` first; any other value is a pin discrepancy reported
before anything else. Counts only, nothing timed; this session's container; at most 4 hours of
compute; no `src/`, `bench/` or catalogue change.
