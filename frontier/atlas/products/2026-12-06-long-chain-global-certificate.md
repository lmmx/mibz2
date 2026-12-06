# Derived-column runs count Φ-phrases; the exact long-chain certificate costs Cells' induction

**Kind:** structural theorem + exhaustive check + held-out census + priced route. Counts only;
nothing timed; no catalogue row.

**Frozen registration:** [`registration.md`](../../../research/permutation-product-probes/long-chain-global-certificate/registration.md)
at `808ef8cfeb486fa7e1b4f76e87af4ce30e79e568` (SHA-256 `5721b051…6e50`), base `origin/master`
`45d08319`. Record: [`INVESTIGATION.md`](../../../research/permutation-product-probes/long-chain-global-certificate/INVESTIGATION.md);
manifest `data/SHA256SUMS`. Corpus `wikidata.bz2` SHA-256 `82f65ace…9915`, held-out = last 116 of
233 admitted blocks (`104,398,845` B); pins `Σ r_D = 741,399`, `C_bnd = 21,069,647`,
`C_word = 34,522,200`, `Σ σ_D = 422,571` reproduced.

## Result

The chains of the [chain first-hit theorem](2026-12-06-irreducible-chain-derived-runs.md) are the
phrases of the r-index's `Φ`: a pair `(y−1, y)` at text position `q` is irreducible iff
`T[q−1] ≠ T[Φ(q)−1]` (the r-index sampling rule), `Λ^-1` moves a pair from `q` to `q + 1`, and
inside a phrase `Φ` is a constant shift. Hence

> `r_D(I(w)) − 1` = the number of Φ-phrases containing a non-top occurrence of `w`; each run
> boundary is the occurrence nearest its phrase's start.

Checked independently of `LF` (rotations sorted directly) on every primitive text over `{a,b}`,
`n ≤ 14`, and `{a,b,c}`, `n ≤ 9`, all `|w| ≤ 3`: 883,188 cases, 0 failures. Constant shift does
not imply continuation: 3,770 coincidental shifts across phrase starts on three letters (none on
two in range).

So lead 2's "global certificate" for long chains is exactly the run-boundary suffix-array
samples. Their best measured recovery without a unit `LF` lap is 1.68–1.87 `r` steps, Cells' own
induction count.

## Census and pricing (held-out totals; frozen rule `≤ 0.25 n`)

| term | `/ n` |
|---|---:|
| certificate (samples at 1.68 `r`) | 0.121 |
| boundary walk given it: `|I|` Φ steps (was `Σ(h+1)` = 0.105) | 0.027 |
| spelling, suffix-shared trie / prefix trie / one walk per run | 0.128 / 0.147 / 0.331 |
| **total** | **0.276: FAIL** |
| with a free certificate | 0.155 |
| `OpenCells` pair updates (reported only) | 0.130 |

Cheap certificates from local run shape (both letters and both run lengths at the boundary,
in-sample optimal): at 99 % of hits retained only 28.1 % of boundaries are discarded (rule ≥ 50 %):
FAIL.

## Disposition

Theorem settled; certificate route FAIL; scoped STOP clause not triggered (free certificate
0.246 `n` even at the registered spelling floor). Open, not taken: where the samples are a
by-product of an induction already paid, spelling (0.128 `n` shared) is the remaining term, and
whether derived letters can be carried along `Φ` copies instead of walked.
