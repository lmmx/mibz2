# Experiment spec — context sections, derived BWTs and a batched constructor

6 December 2026. Status: **specification, not a result.** The synthetic
numbers below come from a Python prototype (Appendix A) run while writing
this spec; they are not Wikidata measurements and say nothing about speed.

## 0. Question, narrowed by precedent

Open performs first-return induction on a section chosen from the **last
column** (rows in short runs, plus the primary row). A section chosen from
the **first column** — the rows whose context begins with a word `w` — turns
the induced map into an ordinary LF on a smaller, derived column (§1.1).

### 0.1 What has already been measured

The general version of this experiment has largely been run already, with
`w` = the block's most frequent trigram and section
`A = I(top_3gram) ∪ {orig_ptr}`:

- **Free table.** The prebuilt packed return table
  (`top_3gram_flat_c32_1lane`: one 4-byte edge per anchor packing
  `(word code << bits) | next anchor`, 8-byte word spans, padded spelling)
  decoded 116 held-out Wikidata blocks in 21.10–21.85 ms warm against
  87.48–94.54 ms for four-lane Open
  ([kgram flat frontier](../../../frontier/atlas/products/2026-12-01-kgram-flat-frontier.md)).
  A supplied return table beating Open is established; this spec does not
  re-test it.
- **Backward-trie constructors.** `v2_back_trie_mlp4` (depth-first backward
  LF trie) cost about 3.0–3.1× Open with construction and emission charged.
  `v3_level_bwt` — a level-synchronous, order-preserving backward trie, which
  is the batched constructor of §2 in all essentials — was exact but 1.23–1.30×
  *slower* than `v2` and was stopped
  ([v3 receipt](../../../frontier/atlas/constructors/2026-12-02-top3gram-v3-level-bwt.md)).
- **Endpoint induction.** `v4d_endpoint_direct7` brought the paid cost to
  2.07–2.12× Open
  ([v4 receipt](../../../frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md)).

All are standalone VM results, not whole-decoder timings.

### 0.2 What remains untested

The derived-BWT theorem supplies a representation the earlier work did not
price. The packed table stores each anchor's destination explicitly. The
theorem says those destinations are the **standard permutation of the
derived column**: they are determined by the sequence of word codes in row
order, through `C` and rank (LF direction) or select (forward direction).
So the narrowed questions are:

1. **Representation.** On the same anchors and excursions, does a
   rank/select-coded derived column — word codes only, destinations
   computed — beat the packed edge table on bytes, and what does it cost the
   consumer per anchor? Four-lane Open is the reference.
2. **Construction, only if (1) is competitive.** If a constructor needs to
   produce only word codes in row order, destinations follow from one
   counting pass. Does that remove a measured cost from `v4d` (its
   elimination and table phases), or is the code sequence as expensive to
   obtain as the edges?

If the coded column loses on the consumer and saves no construction work,
the theorem is a structural explanation of the trigram product and nothing
more for this decoder.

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

This is, in all essentials, `v3_level_bwt` (§0.1), which was measured and
stopped. §§2.1–2.3 are kept because the accounting identity explains that
result: the constructor does the same row work as a walk and could only win
on access pattern, which on that machine it did not.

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
fewer dependent memory reads** — not fewer LF steps discovered. Any future
batched constructor should report a group-survival curve (the fraction of
row filters done in groups of at least 8, 64 and 512 rows before branches
reach singletons) before its timings are interpreted.

The identity is per section. Several context tables each pay for every row
of the cycles they meet, even where the decoder can skip those rows only
once: report the best single section first, charge any combination for all
its tables, and credit only the distinct Open work it replaces.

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

## 3. Protocol (narrowed)

### 3.0 Fixture

Start from the archived trigram fixture and its frozen held-out split: the
116 held-out Wikidata blocks, `wikidata.bz2` SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, the
`kgram-flat-frontier` crate and the `top_3gram_flat_c32_1lane` consumer.
Reuse its exactness harness (byte-identical replay against
`mibz2::bwt::walk`) and its timing discipline (pinned core, 7 interleaved
repeats, warm and 64 MiB-evict cells, baseline and native builds, control
spread ≤ 1.25). Record the machine; do not compare absolute times across
cells.

### 3.1 The primary row

`A = I(top_3gram) ∪ {orig_ptr}` is one row larger than the context section.
The extra anchor cuts the excursion that passes through it into two, so the
anchor set's return map is the derived LF with one split. Handle it as one
explicit exception record (its own word code and successor) and verify that
the derived column on `I(top_3gram)` alone, with that exception applied,
reproduces the fixture's `edges` exactly on every block before any timing.

### 3.2 Arms

All arms decode the same anchors and emit the same words from the same
spans and spelling; only the successor computation differs.

- `packed_edges` — the existing `top_3gram_flat_c32_1lane` (one dependent
  32-bit load per anchor).
- `derived_select` — store the derived column of word codes in row order
  with a select structure; next anchor = `select_c(L_D, i − C_D[c])` for the
  forward direction, word code from the anchor's own bucket or stored
  alongside. Report which.
- `derived_rank_rev` — the LF-direction form (`C_D[c] + rank_c(L_D, i)`),
  emitting in reverse into a pre-sized buffer, if the reverse fill is
  compatible with the consumer's chunked copy.
- `ctrl_open_fwd_4lane` — reference.

### 3.3 Measurements

Bytes are reported under two denominators, kept separate:

- **Routing bytes**: everything that exists only to find the next anchor
  and its word code. For `packed_edges` this is the fixture's `struct_B`
  (the 4-byte `edges` plus any `extra` code array; 11,328,176 B over the
  held-out set). For a `derived_*` arm it is the stored code column plus
  every rank/select or bucket-lookup structure plus the primary-row
  exception.
- **Full footprint**: routing bytes plus the shared word dictionary (spans
  and spelling; `dict_B` = 25,498,728 B in the fixture). This is identical
  across arms by construction and is reported so that a routing saving is
  not mistaken for a total one: halving routing bytes moves the full
  footprint by about 15%.

Decompose each `derived_*` arm's routing bytes into code bits per anchor,
successor bits removed relative to the packed edge, and support bytes added,
so that a miss can be attributed either to too small a saving or to too slow
a successor reconstruction.

Also per block and in total: dependent loads per anchor on the chain;
consumer time warm and evicted; exactness. Record the derived column's run
count and alphabet size, labelled as descriptions of the band
representation only (§1.3).

### 3.4 Rules, frozen before data

- **Denominator:** the gate below is on **routing bytes** as defined in
  §3.3. Full footprint is reported, not gated.
- **Representation pass:** a `derived_*` arm has at least 25% fewer routing
  bytes than `packed_edges` **and** stays within 1.25× of its consumer time
  in every valid cell. Report both quantities regardless.
- **Kill:** if no `derived_*` arm passes, stop. The theorem then adds no
  representation this decoder can use; record which condition failed and
  do not build a constructor.
- **Construction (only after a pass):** register separately. The question
  is whether a code-only constructor plus one counting pass removes measured
  `v4d` phases. Charge everything, against both `v4d` and four-lane Open.

## 4. Predictions, stated in advance

- `packed_edges` already spends one dependent load per anchor. Computing the
  successor by select or rank adds work on the dependent chain, so the most
  likely outcome is a byte saving (the next-anchor field, about half of
  each edge) bought with a slower consumer.
- The successor field is about 15 of each edge's 32 bits on average
  (roughly 24,000 anchors per block), and a block's word codes need about
  12 bits. A bit-packed code column could therefore clear the 25% routing
  gate even after modest select support; a byte-aligned one has less room.
- Even a passing arm moves the full footprint (0.35 bytes per input byte
  today) by well under a fifth, because the shared dictionary dominates.
- A constructor benefit is less likely than a byte benefit: the word codes
  are the expensive part of `v4d`'s output, and the successors come almost
  free from its band linking.

## 5. Open items

- State the derived-BWT theorem for the extended BWT (several cycles) and
  non-primitive blocks with bzip2's primary-index convention, and the
  forward (select) form explicitly.
- Relate context sections to Baier's tunneling (CPM 2018) and its
  Wheeler-graph form (Alanko, Gagie, Navarro, Seelbach Benkner): a tunnel is
  a block of rows carried as a whole by LF, i.e. a locally clustering
  derived column.
- Commit the prototype (Appendix A) as the correctness reference.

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
