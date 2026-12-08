# Period histories: independent checks, and every observation is necessary in the worst case

6 December 2026. Status: **finite checks and one proposition with proof.** Follows
[complete period histories and partial observations](complete-period-histories-and-partial-observations.md),
whose minimality check was reported without code. Binary words throughout; `P_i` is the exact
period set of the prefix of length `i`.

## Run

```
python3 docs/journal/2026-12-05-algebra-of-computational-structures/period_history_checks.py
```

Standard library only; about 15 seconds.

## 1. Complete histories

`i − 1 ∈ P_i` exactly when the `i`-th letter equals the first, so the complete history
`(P_1, …, P_n)` determines the word up to swapping `a` and `b`. Checked for every binary word
up to length 12.

## 2. Locally consistent histories that no word realises

Call a history *locally consistent* when every `P_i` is the period set of some word of length
`i` and every step `P_i → P_{i+1}` is realised by some one-letter extension (not necessarily
of the same word). Realisable histories correspond to words up to swap, so there are
`2^(n−1)` of them.

| `n` | locally consistent | realisable | unrealisable |
|---:|---:|---:|---:|
| 1 | 1 | 1 | 0 |
| 2 | 2 | 2 | 0 |
| 3 | 4 | 4 | 0 |
| 4 | 8 | 8 | 0 |
| 5 | 22 | 16 | 6 |
| 6 | 62 | 32 | 30 |
| 7 | 190 | 64 | 126 |
| 8 | 608 | 128 | 480 |
| 9 | 2,014 | 256 | 1,758 |

This confirms the reported minimality: no locally consistent history fails below length 5, and
`{1} → {1,2} → {3} → {3,4} → {4,5}` is one of six failures at length 5 (it forces `aabaa`,
whose fifth period set is `{3,4,5}`). Local consistency quickly loses discriminating power:
at length 9 only 12.7% of locally consistent histories are realisable.

## 3. Partial histories: no observation can be dropped for all words

**Proposition.** For every `n ≥ 2` and every `2 ≤ k ≤ n`, the observations
`{P_i : i ≠ k}` do not determine a binary word of length `n` up to swap.

*Proof.* For `k = n`, take `aⁿ` and `aⁿ⁻¹b`: they differ only at the last position, so only
`P_n` separates them. For `k < n`, take `u = aᵏ bⁿ⁻ᵏ` and `v = aᵏ⁻¹ bⁿ⁻ᵏ⁺¹`. Their prefixes of
length `i < k` are both `aⁱ`. At length `k`, `aᵏ` has every period and `aᵏ⁻¹b` has only `k`.
For `i > k` both prefixes have the form `aˣ bʸ` with `x, y ≥ 1` and `x + y = i`, and such a
word has only the trivial period `i`. A period `p < i` would have to match the last `a` (position
`x`) with position `x + p`, which is a `b` unless `x + p > i`, so `p > y`; and it would have to
match the last letter `b` (position `i`) with position `i − p`, which is an `a` unless
`i − p > x`, so `p < y`. These contradict. So `u` and `v` agree on every `P_i`
with `i ≠ k`. They are distinct words beginning with `a`, hence not swaps of each other. ∎

Checked for all `n ≤ 40`. With `P_1 = {1}` always, the unique minimum set of observations that
determines every word of length `n` is `{2, …, n}`; an exhaustive search over all observation
sets confirms this for `n ≤ 12`.

So the question "which observations can be removed without losing reconstructibility?" has the
answer **none**, when asked for all words at once. The substantive partial-history questions are
therefore per word or per observation pattern: which sets of observations pin a *given* word,
how large the fibre of words compatible with a given partial history is, and which patterns of
observations behave well on which classes of words.

As a sanity check on the code, the number of distinct final period sets (`n = 2, …, 12`: 2, 3, 4,
6, 8, 10, 13, 17, 21, 27, 30) agrees with the known count of binary autocorrelations, OEIS
A005434.

## Not checked here

The word-algebra contributions on one-letter transitions (PRs #14 and #15) are not rerun in
this note.
