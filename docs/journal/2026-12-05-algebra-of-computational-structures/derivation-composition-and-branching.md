# Derivation of BWTs: composition, the context tree and branching inside return words

6 December 2026. Status: **mathematical note with finite checks.** Proofs are for primitive
cyclic texts; the extended BWT (several cycles) is not covered. The checking code is in the
appendix and runs as written.

Background: the derived-BWT theorem in
[`context-sections-derived-bwt-experiment.md`](context-sections-derived-bwt-experiment.md) §1.1,
and its first use on real data in
[`2026-12-06-derived-column-routing.md`](../../../frontier/atlas/products/2026-12-06-derived-column-routing.md).

## Notation

`T` is a primitive cyclic text. A **context** `w` selects the BWT rows whose rotation begins
with `w`; these rows are contiguous. Its **return words** are the segments of `T` from one
occurrence of `w` up to the next; `rw` is a **complete return word**, and complete return words
form a prefix code. The **derived word** `D_w(T)` rewrites `T` as its sequence of return words,
over an alphabet ordered by complete return words. `η_w` spells a derived letter back into
bytes. The derived-BWT theorem says the `w`-rows, in order, are the BWT rows of `D_w(T)`; first
return of LF to them is LF of `D_w(T)`; and the emitted word is the derived letter.

## 1. Primitivity carries over

**Lemma.** `D_w(T)` is primitive if and only if `T` is.

*Proof.* If `D_w(T) = s^q` with `q ≥ 2`, then `T = η_w(s)^q`. If `T = x^q` with `q ≥ 2`, the
occurrences of `w` are invariant under the shift by `|x|`, so the return-word sequence repeats
with that shift and `D_w(T)` is a proper power. ∎

The derived-BWT theorem therefore applies again to `D_w(T)` without a further hypothesis.

## 2. Composition

**Theorem.** Let `v` be a context in `D_w(T)` and `u = η_w(v)·w`. Then
`D_v(D_w(T)) ≅ D_u(T)` as labelled return maps: the same rows of `T`, in the same order, with
the same first-return destinations and, after spelling by `η_w`, the same emitted words.

*Proof.* (i) *Same occurrences.* An occurrence of `v` at derived position `j` spells
`η_w(v)`, followed by the next occurrence of `w`, so `u` occurs at the corresponding position
of `T`. Conversely, `u` begins with `w` (it begins with a complete return word), and a complete
return word contains `w` only as a prefix and a suffix, so scanning an occurrence of `u` for
successive starts of `w`, overlaps included, recovers exactly the return words of `v`. (ii)
*Same order.* By the derived-BWT theorem the `w`-rows of `T` and the rows of `D_w(T)` have the
same order; restricting both to the occurrences in (i) keeps it. (iii) *Same return map and
words.* The `u`-rows lie inside the `w`-rows, so by the nested-return lemma first return to
them through `D_w(T)` equals first return in `T`; the emitted words concatenate. ∎

The occurrence statement is close to Durand's classical result that derived sequences of
derived sequences are derived sequences. The addition here is that rows and their order
compose as well, so composition holds at the level of BWTs.

**Checked:** 1,958 random primitive texts (binary and ternary, length 10–69), contexts of up
to 2 and up to 4 symbols at each stage: rows, order, destinations and emitted words agree in
every case; no non-primitive derived word occurred (§1).

## 3. Cost of a chain of derivations

Building a derived column with the batched constructor costs the total length of the cycles
it meets (accounting identity, experiment spec §2.1). Building `D_u(T)` as `D_v(D_w(T))`
therefore costs `n` row operations for the first level and `k_w = |occ(w)|` for the second,
and a chain `w ⊂ u₁ ⊂ u₂ ⊂ …` costs `n + k_w + k_{u₁} + …`. Only the first level touches all
`n` rows. The question that matters computationally is whether the **first** derived column
can be obtained without walking the original, for example from upstream decoder structure.

## 4. The family of context sections is a tree

Two forward contexts' sections are nested or disjoint: a row beginning with both has one
context as a prefix of the other. A right extension of a context that drops no occurrence
gives the same section. After identifying equal sections, the family is a tree that branches
exactly where the next byte separates occurrences: the branching (right-special) contexts of
`T`, which is the shape of its suffix tree. By §2, descending a branch that ends at a return
boundary of its parent is a single derivation step in the parent's derived word.

## 5. A child that stops inside a return word

Let `x` be a proper child of `w` (it begins with `w` and keeps some but not all
occurrences) whose end need not fall at a return boundary. Let `U` be the derived positions
whose spelled suffix begins with `x`.

**Proposition.** (a) `U` is a contiguous block of rows of `D_w(T)`'s BWT. (b) It need not be a
single context of `D_w(T)`: in general it is a union of several adjacent context intervals.
(c) First return of `D_w(T)`'s LF to `U`, spelled by `η_w`, is exactly the derived BWT
`D_x(T)`: the same rows, order, destinations and words.

*Proof.* (a) The `x`-rows are contiguous in `T`'s BWT and lie inside the `w`-rows, whose order
is `D_w(T)`'s. (c) `D_x(T)` is the derived BWT of `T` at the context `x` by the theorem; first
return to `U` through `D_w(T)` equals first return to the `x`-rows in `T` by the nested-return
lemma. (b) is shown by example below. ∎

So induction on such a union still gives **one** derived BWT in the inherited order. Its
letters are ordered by `η_w(s)·x`, which is not the derived word's own lexicographic order
followed by a derived context; the parent's derived column alone, over abstract letters, does
not determine the child. **The parent must retain its spelling dictionary `η_w`**: with it,
the child's interval and its letter order are determined without reopening `T`, and the
child's construction costs `k_w` row operations by §3.

**Checked:** 2,357 random proper children extending `w` by 1–6 bytes: `U` contiguous in every
case; the lifted first-return map equals `D_x(T)` in every case; `U` is a single derived
context in 1,081 cases and a union of 2 to 8 derived contexts in 1,276.

**Example.** `T = bbbabbaaabaaabbbbbbbbaabaaaab`, `w = aa`, `x = aab`. The `x`-rows form a
union of three derived contexts, the return words spelled `aab`, `aabbbbabb` and
`aabbbbbbbb`: `x` ends inside each of them.

## 6. Open

- The extended BWT (several cycles) and the primary-row convention: §§1–5 are stated and
  checked for primitive cyclic texts only.
  *Settled 6 December 2026* in
  [extended derived BWTs and the primary index](extended-derived-bwts-and-the-primary-index.md):
  §§1–5 hold verbatim for the extended BWT, non-primitive blocks are `q` copies, and `origPtr`
  transports to each section as a derived row and a byte offset.
- How much of `η_w` a child actually needs: only the spellings of letters whose complete
  return words begin with `x`, read to depth `|x| − |w|`.
- Whether Open's last-column sections relate to this tree, which is built from first-column
  contexts.

## Appendix — checking code

```python
"""Checks for the composition and branching of derived BWTs (journal note, 6 December 2026).

Conventions: T is a primitive cyclic text; LF sends the rotation at position p to the
rotation at p-1; a context w selects the rows whose rotation begins with w. The derived
word D_w(T) spells T as its sequence of return words to w, with letters ordered by their
complete return words r+w.
"""
import random


def rot_sort(S):
    n = len(S); SS = S + S
    return sorted(range(n), key=lambda i: SS[i:i + n])


def occs(S, w):
    n = len(S); SS = S + S
    return [i for i in range(n) if SS[i:i + len(w)] == w]


def primitive(S):
    n = len(S)
    return not any(n % p == 0 and S == S[:p] * (n // p) for p in range(1, n))


def derive(T, w):
    """Derived word over private-use symbols, its spelling map eta, and the occurrences of w."""
    n = len(T); TT = T + T; o = occs(T, w); k = len(o)
    R = [TT[o[j]:o[j] + ((o[(j + 1) % k] - o[j]) % n or n)] for j in range(k)]
    letters = sorted(set(R), key=lambda r: r + w)
    sym = {r: chr(0x100 + i) for i, r in enumerate(letters)}
    return ''.join(sym[r] for r in R), {s: r for r, s in sym.items()}, o


def induced(S, P):
    """First return of LF to the positions P of S: rank(p) -> (rank(q), emitted word)."""
    n = len(S); SS = S + S; SA = rot_sort(S); rank = {p: r for r, p in enumerate(SA)}
    P = set(P); res = {}
    for p in P:
        q = (p - 1) % n
        while q not in P:
            q = (q - 1) % n
        res[rank[p]] = (rank[q], SS[q:q + ((p - q) % n or n)])
    return res, rank


def w_rows(T, w):
    SA = rot_sort(T)
    return [r for r, p in enumerate(SA) if (T + T)[p:p + len(w)] == w]


def lift(two, T, w, eta):
    """Express a first-return map computed on D_w(T) in T's rows and bytes."""
    rows = w_rows(T, w)
    return {rows[r]: (rows[d], ''.join(eta[c] for c in word)) for r, (d, word) in two.items()}


def check_composition(trials, seed, max_ctx):
    rng = random.Random(seed); tested = bad = nonprim = 0
    for _ in range(trials):
        n = rng.randrange(10, 70)
        T = ''.join(rng.choice('abc'[:rng.choice([2, 2, 3])]) for _ in range(n))
        if not primitive(T):
            continue
        i = rng.randrange(n); w = (T + T)[i:i + rng.randrange(1, max_ctx + 1)]
        D, eta, o = derive(T, w)
        if len(o) < 2:
            continue
        if not primitive(D):
            nonprim += 1; continue
        j = rng.randrange(len(D)); v = (D + D)[j:j + rng.randrange(1, max_ctx + 1)]
        Dv = occs(D, v)
        if len(Dv) < 2:
            continue
        two, _ = induced(D, Dv)
        u = ''.join(eta[c] for c in v) + w
        direct, _ = induced(T, occs(T, u))
        tested += 1; bad += lift(two, T, w, eta) != direct
    return tested, bad, nonprim


def check_branching(trials, seed):
    rng = random.Random(seed)
    st = dict(tested=0, noncontiguous=0, mismatch=0, single_context=0, union=0, max_pieces=0)
    for _ in range(trials):
        n = rng.randrange(12, 70)
        T = ''.join(rng.choice('abc'[:rng.choice([2, 2, 3])]) for _ in range(n))
        if not primitive(T):
            continue
        i = rng.randrange(n); w = (T + T)[i:i + rng.randrange(1, 3)]
        D, eta, o = derive(T, w)
        if len(o) < 3:
            continue
        j = rng.randrange(len(o)); x = (T + T)[o[j]:o[j] + len(w) + rng.randrange(1, 7)]
        xo = set(occs(T, x))
        if len(xo) < 2 or len(xo) == len(o):
            continue                       # a proper child that separates occurrences
        U = [jj for jj, p in enumerate(o) if p in xo]
        two, Drank = induced(D, U)
        direct, _ = induced(T, xo)
        st['tested'] += 1
        Ur = sorted(Drank[jj] for jj in U)
        st['noncontiguous'] += Ur != list(range(Ur[0], Ur[0] + len(Ur)))
        st['mismatch'] += lift(two, T, w, eta) != direct
        # cover U by maximal D-context intervals
        DD = D + D; Us = set(U); pieces = set()
        for jj in U:
            L = 1
            while not all(jj2 in Us for jj2 in range(len(D)) if DD[jj2:jj2 + L] == DD[jj:jj + L]):
                L += 1
            pieces.add(DD[jj:jj + L])
        st['max_pieces'] = max(st['max_pieces'], len(pieces))
        st['single_context' if len(pieces) == 1 else 'union'] += 1
    return st


if __name__ == '__main__':
    print('composition, contexts <= 2:', check_composition(4000, 11, 2))
    print('composition, contexts <= 4:', check_composition(4000, 23, 4))
    print('branching:', check_branching(6000, 31))
```
