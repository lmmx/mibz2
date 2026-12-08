# Depth-one reconstruction: independent check and two reconciliations

6 December 2026. Status: **independent finite check of a proved construction.** Primitive cyclic
words only. Follows
[depth-one columns and context-family reconstruction](depth-one-columns-and-context-family-reconstruction.md),
whose verification code was not archived.

## Run

```
python3 docs/journal/2026-12-05-algebra-of-computational-structures/depth_one_reconstruction_check.py
```

Standard library only; about 3 seconds. `--max-n 10` adds ternary length 10 (about 2 seconds more).

## What it checks

For every nonempty context section `W` of every primitive necklace using all of `{a,b,c}` (lengths
3–10) or `{a,b,c,d}` (lengths 4–8), it rebuilds the canonical column `L_W` from **only** the
canonical column `L_C` of the first-letter section `C ⊇ W` and the rows of `W`:

1. `L_C` gives the first-return permutation on `C` (stable standardisation) and each row's
   outgoing code (`F_C`, the sorted column).
2. Each forward excursion to `W` is a sequence of `C`-return codes; two `W`-return words are equal
   exactly when these sequences are equal, by unique factorisation over a prefix code.
3. Equal sequences are contiguous in row order (derived-BWT theorem), so numbering them in row
   order gives `F_W`.
4. Induced backward routing gives the previous visit, and `L_W(j) = F_W(ρ_W(j))`.

Reconstructed and directly spelled columns agree on **200,153 columns over 15,321 necklaces, with 0
mismatches**. Restricted to the ranges the original response reported (ternary 6–10, quaternary
6–8), the counts reproduce its 199,586 columns exactly.

It also confirms the counterexample: `aacbac` and `abacac` have the same local first-return
permutations (`a: (0 2 1)`, `b: (0)`, `c: (0 1)`) but different columns at `a`, `120` and `110`.

## Reconciliations

**Local cycles are coarser than depth-one columns.** An earlier remark in this thread said that
depth-one children "are exactly the local cyclic orders", so that their fibres are word-algebra's
local-cycle fibres. That is wrong: a canonical column also records which rows share a return
word, and the counterexample above separates the two. The class counts in
[depth-one-columns-and-context-family-reconstruction.md](depth-one-columns-and-context-family-reconstruction.md)
use columns, not cycles, so they stand; the identification of their fibres with local-cycle fibres
does not.

**This refines the branching proposition.** [Derivation, composition and
branching](derivation-composition-and-branching.md) §5 says a child that stops inside a return
word cannot be determined from the parent's abstract column alone, and that the parent must keep
its spelling dictionary `η`. Both statements are consistent with the new construction: there `η`
was needed to *locate* the child's rows and to order its letters. When the child's row interval is
supplied by the interval tree, neither is needed. Equality of parent-code sequences decides the
child's letters, and contiguity in row order fixes their order.

## Scope

The construction concerns sufficiency of information, not cost: step 2 walks every excursion.
Periodic blocks and extended-BWT multisets are not checked here.
