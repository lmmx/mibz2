# Experiment spec — context sections, derived BWTs and a batched constructor

6 December 2026. Status: **specification, not a result.** The synthetic
numbers below come from a Python prototype (Appendix A) run while writing
this spec; they are not Wikidata measurements and say nothing about speed.

## 0. Question

Open performs first-return induction on a section chosen from the **last
column** (rows in short runs, plus the primary row). A section chosen from
the **first column** — the rows whose context begins with a word `w` — turns
the induced map into an ordinary LF on a smaller, derived column. This spec
tests whether such context sections can replace expensive Open work with
exact jumps and exact output, first when the derived table is supplied
for free, then when its construction is charged.

If Open wins even with the derived table supplied, the direction stops there.

## 1. Lemmas this spec relies on

### 1.1 Derived-BWT theorem

Let `T` be a primitive cyclic text, `w` a factor occurring `k ≥ 2` times.
Write the occurrences cyclically and let `r_j` be the segment from
occurrence `j` up to (not including) occurrence `j+1`: the **return words**.
Order return words by the lexicographic order of the complete return words
`r_j w`. Let `D = r_0 r_1 … r_{k-1}` be the derived cyclic word over this
alphabet. Then:

1. The rows of the `w`-interval of the BWT matrix of `T`, in order, are the
   rows of the BWT matrix of `D`.
2. The first return of LF to the `w`-interval is LF of `D`'s BWT.
3. The word emitted along that return is the derived BWT letter at the row.

*Proof.* Complete return words form a prefix code: if `rw` were a proper
prefix of `r'w`, then `w` would occur inside `r'w` strictly before its end,
contradicting the definition. Two rotations beginning with different complete
return words therefore compare within the shorter one, so the order of
derived rotations agrees with the order of the corresponding original
rotations. LF on the `w`-rows steps back to the previous occurrence of `w`,
which is LF on derived rotations; the skipped segment is the return word. ∎

Checked on 2,550 random primitive cyclic texts (alphabet 2–4, length ≤ 60):
row order, destination and emitted word all agree.

Extended BWT (several cycles) and non-primitive blocks need the
multi-necklace form of the statement; that case is **not** yet written
down and is part of §5.

### 1.2 Open's sections are a different choice

Open's section rule ([src/open.rs](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L9-L16))
keeps rows in last-column runs of at most `LIMIT = 16` rows, plus the primary row. Its
induced map is not in general the LF of any derived column. Counterexample
(reproduced): the single-cycle column

```
b⁴ c¹⁹ a⁴ c³ b²¹ a²⁰ b³ a      primary row 67, n = 75
```

has one-byte `a` returns landing at retained ranks 0, 1, 2, 3 and 5, while
rank 4 is reached from row 73 by the 20-byte word `bacacacacacacacacaca`.
LF destinations for one letter must form a contiguous block, so no ordering
of the return-word alphabet makes this an LF. Context sections are a new
section family, not a renaming of Open.

### 1.3 Run count is a representation measure, not a routing bound

The derived BWT's run count is the number of contiguous, same-output
translation bands the induced map needs. It is **not** a lower bound on
routing cost: an alternating column has a run at every row and still routes
by parity and a shift. Report derived run counts as a description of the
band representation only.

## 2. The batched constructor

Building the derived column naively walks every excursion. The batched
constructor extends the whole `w`-interval backwards at once:

1. Find the `w`-interval by backward search (`|w|` rank steps).
2. For a node with context `u·w` and interval `[lo, hi)`, and each byte `c`
   present in `L[lo:hi)`: the child interval is
   `[C[c] + rank_c(lo), C[c] + rank_c(hi))`. LF preserves order within a
   branch, so the child's rows map back to the original `w`-rows by
   filtering the parent's row list with the mask `L[lo:hi) == c`
   (rank/select, or word-parallel byte comparison).
3. Stop a branch the first time `c·u·w` begins with `w`. The branch now has
   an exact return word `c·u` and an exact destination interval; write that
   letter into every original row it carries.

Overlapping occurrences are handled by the stopping test. The nodes form the
**reversed trie of return words**.

### 2.1 Accounting identity

Each row is filtered once per byte of its return word, and the return words
of a cycle concatenate to that whole cycle. Hence

> **total row-filter operations = total length of the LF cycles that meet
> the section.**

For a single-cycle column this is `n`. Checked on 800 random primitive texts
with no exceptions. The constructor therefore never does fewer element
operations than a full walk of the cycles it touches. What it can change is
their **form**: dependent random reads become streaming, order-preserving
filter operations over contiguous ranges, plus `O(σ · nodes)` independent
rank queries, with dependent depth equal to the longest return word.

The win to look for is therefore **the same logical row work, paid for with
fewer dependent memory reads** — not fewer LF steps discovered. The
group-survival curve (§3.3) says whether that is plausible before any timing
is interpreted.

The identity is per section. Several context tables each pay for every row
of the cycles they meet, even where the decoder can skip those rows only
once.

### 2.2 What decoding then costs

With the derived table built, the dependent chain is the derived LF chain of
length `k = |w-interval|` instead of `n`, plus emission of known words.
Fragmentation is the failure mode: when return words are mostly distinct,
the trie has about as many leaves as rows and the rank queries exceed the
walk.

### 2.3 Prototype figures (synthetic, not timings)

| Text (n) | w | rows k | return words | trie nodes | rank queries | row filters | walk steps |
|---|---|---:|---:|---:|---:|---:|---:|
| Fibonacci (2,584) | `a` | 1,597 | 2 | 2 | 8 | 2,584 | 2,584 |
| Fibonacci | `ab` | 987 | 2 | 4 | 16 | 2,584 | 2,584 |
| Tribonacci prefix (2,000) | `a` | 1,088 | 3 | 3 | 18 | 2,000 | 2,000 |
| Tribonacci prefix | `ab` | 591 | 4 | 9 | 54 | 2,000 | 2,000 |
| Uniform random, σ=4 (2,000) | `a` | 491 | 193 | 566 | 4,528 | 2,000 | 2,000 |
| Uniform random, σ=4 | `aba` | 28 | 28 | 1,930 | 15,440 | 2,000 | 2,000 |

Tribonacci prefixes are closed cyclically, which perturbs the vocabulary (4
rather than 3 for `ab`). The random rows show the fragmentation regime.

## 3. Protocol

Use the frozen held-out split in
[research/composition-probes/open-selective-contraction/RESULTS.md](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/open-selective-contraction/RESULTS.md).
Freeze every rule below on training blocks before touching held-out blocks.

### 3.0 Baseline

For each held-out block, record Open's work per arc: retained edges
traversed, dependent reads on the lane critical path, construction events,
and wall time on the matched four-lane Open control. Mark the **expensive
residual arcs** with the existing instrumentation's definition.

### 3.1 Candidate sections

Candidate set, fixed in advance: every byte context of length 1–3 whose
occurrence count `k` lies between `n/4096` and `n/4`, ranked by Open
residual work inside excursions between its occurrences. Evaluate the top
32 per block. Report (a) the result of a selection rule fixed on training
blocks and (b) the oracle-best `w` per block, labelled as an upper bound.

Report the **best single section first**. Any combination of sections is
charged the full construction of every table in it, and credited only for
the **distinct** Open work it replaces: rows skipped by two sections count
once.
Credit nothing that short-period repeat handling or affine-repeat
absorption already captures.

### 3.2 Stage 1 — free derived table

Supply the derived column, `C` and rank for each section. Consumer = derived
LF chain plus emission of return words, with entry from and exit to Open
where the section does not cover the cycle. Record per block:

- Open edges replaced per derived step;
- derived chain length `k` versus Open's dependent depth on the same arcs;
- rank-query cost on the derived column (runs, alphabet, structure size);
- emission writes and entry/exit adapters;
- wall time versus Open on the same arcs, and whole-block.

**Kill:** if no candidate beats Open on the arcs it covers with the table
supplied, stop. Context sections are dead as a replacement for Open's
sections on this data.

### 3.3 Stage 2 — batched constructor, charged

Build each surviving section's derived table with the constructor of §2.
Record per section:

- trie nodes, rank queries, bytes written;
- **group survival curve**: fraction of the row filters (§2.1) performed in
  groups of size ≥ 8, ≥ 64, ≥ 512 before branches reach singletons;
- filter throughput achieved (scalar vs word-parallel);
- dependent depth of construction (longest return word on the path).

Acceptance:

```
C_backward_search + C_rank_queries + C_filters + C_writes + E_derived
    <  C_Open + E_Open
```

on the matched control, exact output, with measured reduction in dependent
reads.

**Kill:** if construction consumes the Stage 1 saving, reject the batched
constructor for this data. If the group survival curve shows most filters
happening in singleton groups, record that the data fragments and stop
regardless of timing.

### 3.4 Order of work

Run Stage 1 first. Do not widen the theory (multi-cycle statement, nested
sections) or build the paid constructor until Stage 1 shows Open work worth
replacing. A Stage 1 loss ends the experiment.

### 3.5 Stage 3 — only if Stage 2 survives

Nested induction on the derived column (sections of `D`), and multiple
disjoint sections per block. Not specified until Stage 2 has a survivor.

## 4. Predictions, stated in advance

- Structural JSON tokens (`"`, `":`, `{"`) have return words equal to the
  intervening strings. Vocabulary is large but heavily repeated (property
  keys), and the reversed trie shares suffixes, so these are the most
  likely survivors of Stage 2.
- Free-text and identifier-heavy regions will fragment like the random rows
  in §2.3.
- Stage 1 may well lose to Open on its own: Open's run-based sections
  already contract the cheap structure. A loss there ends the experiment.

## 5. Open items

- Write the derived-BWT theorem for the extended BWT (several cycles) and
  for non-primitive blocks, with the primary-index convention bzip2 uses.
- Relate context sections to Baier's tunneling (CPM 2018) and its
  Wheeler-graph form (Alanko, Gagie, Navarro, Seelbach Benkner): a tunnel is
  a block of rows carried as a whole by LF, i.e. a locally clustering
  derived column.
- Commit the prototype (Appendix A) with this spec as the reference
  implementation for correctness checks.

## Appendix A — reference prototype

Correctness reference only; not a performance model. `rank` is a dense
occurrence table and filters are Python list comprehensions.

```python
import random

def bwt(T):
    n = len(T); TT = T + T
    SA = sorted(range(n), key=lambda i: TT[i:i + n])
    return ''.join(TT[(p - 1) % n] for p in SA), SA

def batch_derived(L, w):
    """Derived letter (return word) for every row of the w-interval, by
    batched backward extension. Uses only C, rank on L and per-branch
    order-preserving row lists."""
    n = len(L); alph = sorted(set(L))
    C = {}; c = 0
    for a in alph:
        C[a] = c; c += L.count(a)
    occ = {a: [0] * (n + 1) for a in alph}
    for i, ch in enumerate(L):
        for a in alph:
            occ[a][i + 1] = occ[a][i] + (ch == a)
    rank = lambda a, i: occ[a][i]
    lo, hi = 0, n
    for ch in reversed(w):                      # backward search for w
        lo, hi = C[ch] + rank(ch, lo), C[ch] + rank(ch, hi)
    out = [None] * (hi - lo)
    stats = dict(rows=hi - lo, nodes=0, rank_queries=0, filters=0)
    stack = [(lo, hi, '', list(range(hi - lo)))]
    while stack:
        a_lo, a_hi, u, orig = stack.pop(); stats['nodes'] += 1
        for ch in alph:
            rl, rh = rank(ch, a_lo), rank(ch, a_hi); stats['rank_queries'] += 2
            if rl == rh:
                continue
            sel = [orig[i - a_lo] for i in range(a_lo, a_hi) if L[i] == ch]
            stats['filters'] += len(sel)
            nu = ch + u
            if (nu + w).startswith(w):          # context begins with w again
                for o in sel:
                    out[o] = nu
            else:
                stack.append((C[ch] + rl, C[ch] + rh, nu, sel))
    stats['vocab'] = len(set(out))
    return out, stats

def walk_derived(T, w):
    """Reference: walk each excursion from each w-row."""
    n = len(T); L, SA = bwt(T); TT = T + T
    res = []
    for r, p in enumerate(SA):
        if TT[p:p + len(w)] != w:
            continue
        q = (p - 1) % n; s = T[q]
        while TT[q:q + len(w)] != w:
            q = (q - 1) % n; s = T[q] + s
        res.append(s)
    return res

if __name__ == '__main__':
    rng = random.Random(5); checked = 0
    for _ in range(1500):
        n = rng.randrange(8, 50); a = rng.choice([2, 3, 4])
        T = ''.join(rng.choice('abcd'[:a]) for _ in range(n))
        if any(n % p == 0 and T == T[:p] * (n // p) for p in range(1, n)):
            continue                            # primitive texts only
        i = rng.randrange(n); w = (T + T)[i:i + rng.randrange(1, 4)]
        L, _ = bwt(T)
        got, st = batch_derived(L, w)
        assert got == walk_derived(T, w)
        assert st['filters'] == n               # accounting identity, §2.1
        checked += 1
    print('batched constructor matches walk on', checked, 'cases')
```
