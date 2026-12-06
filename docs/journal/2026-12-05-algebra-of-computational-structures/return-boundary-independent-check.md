# Return-boundary theorem: independent check, and what the family forgets

6 December 2026. Status: **finite checks and one proposition.** Primitive cyclic texts only.

The theorem under check is stated and proved in
[`return-boundaries-and-the-implicit-context-family.md`](return-boundaries-and-the-implicit-context-family.md),
with its own script [`return_boundary_checks.py`](return_boundary_checks.py). This check is
written separately and shares no code with that script. Running the original script with
`python3 -I` on master `0c37ebf7` reproduces its reported counts: 70,256 exhaustive columns
over 5,186 texts and 24,629 sampled columns over 200 texts.

## Run

```
python3 docs/journal/2026-12-05-algebra-of-computational-structures/return_boundary_independent_check.py
```

Standard library only; about 3 seconds. `--max-n 10 --max-sigma 7` gives the full run
(about 30 seconds).

## What it checks

For every nonempty context section of every primitive binary and ternary text up to the
given length, it computes the canonical derived column directly (spelling each excursion and
sorting the derived word's rotations) and compares it with the gap formula
`L_W(j) = F_W(ρ_W(j))`, where `F_W` counts the gaps whose common prefix `P` satisfies
`|H(P)| < |W| ≤ |P|`.

| Run | Texts | Columns | Mismatches |
|---|---:|---:|---:|
| default, `n ≤ 8` | 10,172 | 118,156 | 0 |
| full, `n ≤ 10` | 90,122 | 1,357,318 | 0 |

It also asserts the worked examples: `aacabab` and `aacacab` share the rotation order
`(0, 5, 3, 1, 6, 4, 2)`, with columns `1120` and `1220` at context `a`.

## What the family forgets

**Proposition.** Let `c₁ < c₂ < … < c_σ` be distinct letters and let `T` be any cyclic
arrangement of the doublets `c c`. All `(σ − 1)!` such necklaces have the same canonical
family indexed by row intervals, with the same named alphabet and letter counts.

*Proof.* Each letter `c` heads two rotations, `cc…` and `cd…`, where `d ≠ c` is the next
letter in the arrangement, so the first-letter sections are the same pairs of ranks in every
arrangement. Every context of length two or more occurs once, so all other sections are
singletons with column `0`. In a pair section the two return words are `c` (from the `cc…`
row) and the rest of the cycle (from the `cd…` row), and each row's previous visit is the
other row. If `c < d`, the rows are ordered `cc…, cd…`, the word `c` has code 0, and the
column is `10`. If `d < c`, both the row order and the code order reverse, and the column is
again `10`. ∎

The arrangements differ only in which singleton is `cc` and which is `cd`, which is
information held by the byte-string locator, not by the family. So the family forgets the
**order of the doublets**, not merely individual bytes. Checked for `σ = 2, …, 7`: 1, 2, 6, 24,
120 and 720 distinct necklaces, one family each.

## Scope of "depth one"

The theorem shows that the links `P ↦ H(P)` together with the cyclic order inside each
first-letter section **suffice** to determine every section's routing and canonical column.
That is a statement about what routing information is sufficient. It is not yet a claim
about how cheaply that information can be acquired from a compressed block or queried during
decoding.
