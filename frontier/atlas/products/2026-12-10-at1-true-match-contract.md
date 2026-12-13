# AT-1: a next-head span has an exact terminal-byte guard

10 December 2026. **PROVED operation and executable counterexample**, without a
constructor or timing claim. Input is a canonical run-length BWT of a primitive
cyclic word, primary row, and selected run heads. This resolves the byte-copy
semantics of the chain output in [the 09:22 placement note](../../../docs/journal/2026-12-08-exchange/2026-12-10-placement-claude.md)
at `7ac0be045a254e1d841058fc85403c3c0526ded6`, part B. It does not resolve the
cost of obtaining that output.

## The operation

Let `H` be all starts of runs in `L`, including row zero. Let `F` be the sorted
first column and `psi = LF^-1`. For `b in H`, define

```
ell = min { k > 0 : psi^k(b) in H }
N   = psi^ell(b)
t   = LF(N)
```

`ell` counts rows of the span, including its terminal row `t`, and `N` is the
next head. For nonzero `b`, the source is row `b-1`, with text position
`SA[b-1]`. The exact length of its common prefix **capped at this span** is

```
copy_length = min(ell, cyclic_LCP(SA[b-1], SA[b]))
            = ell - [t is the first row of an F bucket]
            = ell - [N is the first L-run of its symbol].
```

If the bracket is one, emit `ell-1` source bytes and then the literal `L[N]`.
Otherwise all `ell` source bytes agree. Row zero has no lexicographic predecessor
under this contract and contributes one literal; its span has length one.

A single scan of run records records a first-occurrence bit for each run. For
a fixed byte alphabet this costs `r` run visits and O(r + 256) storage including
the head directory, with no psi steps. A next-head **run ID** gives a constant
lookup per selected head; a row-valued `N` needs its run-ID lookup, e.g. O(log r)
comparison search or expected O(1) hashing. No constant-time predecessor oracle
is silently assumed. The literal is already the next run's symbol. Existing
LF run bases can be reused if available, but are not required for this bit.

This adapter uses the already-acquired `(ell,N)`. It supplies neither a
next-head query, source membership, absolute placement, nor a safe writer
schedule. Sources can be forward references or overlap. All positions and
matches here are cyclic; a linear output copy must also respect the output
end, source availability and any required wrap split.

## Proof

For any non-head row `y`, `L[y-1] = L[y]`. Stable counting therefore gives
`LF(y-1) = LF(y)-1`. Put `y=psi(x)`; if `y` is not a head, then
`psi(x-1)=psi(x)-1` and `F[x-1]=F[x]`.

Starting with adjacent rows `b-1,b`, apply this fact for each of the first
`ell-1` transitions. The rows remain adjacent and emit identical bytes. At the
terminal row they are `t-1,t`. Their bytes differ exactly when `t` starts an
F bucket. If they differ, the true LCP is exactly `ell-1`; if they agree, at
least `ell` bytes match, which is all this span claims. Since `psi(t)=N`,
`t=LF(N)`. For a run `(c,w,s)`, `LF(s)=C[c]+occ_c(L[0:s])`, which is the bucket
start exactly when this is the first run containing `c`. Its terminal byte
is `F[LF(N)]=L[N]`.

Every F-bucket start has a run head as its psi image. Thus every bucket start
is a terminal. Over the full head partition there are exactly `sigma` literal
terminals including the special row-zero span, and `n-sigma` bytes certified
by the other source spans. This is byte agreement, **not** a proof that those
bytes can all be scheduled as already-written copies or acquired cheaply.

## A second error: numeric adjacency is not a next-head stopping rule

The source `long_copy_candidates/trace.py` continues when
`psi[x-1]+1 == psi[x]` and `psi[x] != 0`, without comparing the F bytes.
That can step across a run boundary. For `T=abc`, `L=cab`, all three rows are
run heads and `psi=[1,2,0]`. At head 1, that predicate returns a two-step span;
the next head is row 2 after one step, and the two current bytes `a,b` do not
match at all. Requiring equal F bytes as well as adjacent images is equivalent
to testing that the next row is **not** in `H`. Merely excluding row zero is
insufficient. This counterexample concerns that scalar predicate, not a
correctly formed partial gap exchange.

On the specified `abcabcxabcabcy` trace, this also affects the short head at
row 4: the source predicate yields length 2, while its next head is row 8 after
one step. The long head 1 still has the requested seven-step span, but only
six bytes match. Its terminal is row 13 (the `y` bucket start), and `N=0` is
the first `y` run.

| Head b | SA[b] | ell | N | Source head h | Offset j | SA[b-1] | Copy bytes | Literal |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| 0 | 0 | 1 | 4 | — | — | — | 0 | a |
| 1 | 7 | 7 | 0 | 0 | 0 | 0 | 6 | y |
| 2 | 3 | 3 | 12 | 1 | 0 | 7 | 3 | — |
| 4 | 1 | 1 | 8 | 1 | 3 | 10 | 0 | b |
| 8 | 2 | 1 | 2 | 1 | 4 | 11 | 0 | c |
| 12 | 6 | 1 | 1 | 1 | 5 | 12 | 0 | x |

`SA[b-1] = (SA[h]+j) mod n`. This modular qualification matters when the primary
row is inside a chain; the checker includes every rotation of each primitive
word. The trace's source shift at row 1 is `0-7=-7`, and it authorizes
`abcabc` followed by literal `y`, never copying the source's `x` as that last
byte.

## Reproduction and exact counts

[The stdlib checker](../../../research/permutation-product-probes/at1-true-match-contract/check.py)
accepts JSON containing `runs`, `primary` and optional `selected`. With no
arguments it returns the selected head 1 of the specified trace. It reports
`(ell,N,h,j,SA)` plus terminal, capped copy length and true cyclic LCP. The
scalar oracle constructs LF/psi in O(n) storage, walks all heads for `n`
dependent psi steps, and independently places rows by an `n`-step primary
orbit. These are separate charged passes. Selected-span and unselected-chain
steps are also printed, so a small selected set cannot conceal the oracle's
short-chain work. The new terminal guard uses zero psi steps after `(ell,N)`.

```
python3 research/permutation-product-probes/at1-true-match-contract/check.py
python3 research/permutation-product-probes/at1-true-match-contract/check.py --exhaustive
```

[Saved results](../../../research/permutation-product-probes/at1-true-match-contract/results.json)
from the frozen finite test:

| Primitive words | Cases | Nonzero heads checked | Terminal mismatches | Adjacency-only span errors | True LCP exceeds span |
|---|---:|---:|---:|---:|---:|
| binary, length 1–14 | 32,476 | 183,182 | 32,474 | 0 | 109,082 |
| ternary, length 1–9 | 29,361 | 136,762 | 55,794 | 3,770 | 21,354 |

There were zero failures of the terminal theorem, LF/psi identity, direct
rotation-SA comparison, head partition or source membership. Six malformed
or unsupported inputs are explicitly rejected, including a multi-cycle psi;
this checker makes no periodic-text placement claim. The LCP-exceeds-span
column also prevents confusing this capped certificate with maximal-match
search.

No direct-contraction, marked-position or Open-strip visit count is compared
here: those products must first supply the same `(ell,N)` semantics and pay
for their own preprocessing and queries. This local adapter can compose with
any of them. It removes an extra byte-agreement walk; it does not establish
the proposed sub-0.8r chain-construction budget or any decoder throughput.
