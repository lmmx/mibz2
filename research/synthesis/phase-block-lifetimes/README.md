# Block births need not be linear in the starting bands

The proposed bound `P_split = O(d0)` for itinerary-aware phase rounds is false,
already for single-cycle binary columns with **two initial bands**. There is a
Fibonacci family with `P_split = q`, `max d = 3`, and `n = F_(2q+3)`. Every extra
band lasts exactly one phase. Thus total births and simultaneous excess are
different quantities: this family has unbounded births but only one extra live
band, and it still takes O(log n) rounds and band work.

This answers the total-splitting part of journal T29. It does **not** settle
whether every block-born band has uniformly bounded lifetime on arbitrary
inputs. The finite census below sees at most four phases under the explicit
record identity convention in [LOG.md](LOG.md).

## Contract and evidence

Source pin: `c3f6f0b5fb08df07b56e0ce61980139085f91b16`.
The closest source is the [18:25 exchange](../../../docs/journal/2026-12-08-exchange/1825-chatgpt.md),
section 4, and the journal's `phase_rounds.py` plus
`observable_recompression_check.py`. These already supply the phase policy and
its small-case census. This contribution instruments exact record lifetimes
and derives an infinite two-band counterexample to the proposed cumulative
split bound; it is not a new recompression policy or a decoder speed claim.

`P_split` here is the sum of **positive net band-count increases** over block
rounds. This is sufficient for the source's max-band inequality when pair
rounds are neutral. Counting gross fragments instead can only increase the
quantity, so the counterexample also defeats that stronger bound. Gross
record births are reported separately; changed words count as new records,
whereas an unchanged subband may retain identity. The final singleton is not
scanned and contributes no band-rounds.

Run from the repository root (Python standard library only):

```sh
python3 research/synthesis/phase-block-lifetimes/check.py --out /tmp/phase-lifetimes-replay
```

The output retains per-round counts, record births/deaths, origin and lifetime,
original permutations/labels for the named census, aggregate histograms, and
the Fibonacci recurrence checks. Every tested transition is checked against
a direct original-permutation first return, with the entire original-label
itinerary; every trajectory is compared with the unmodified phase reference.
The sum of all record lifetimes equals the total scanned bands exactly.

## A two-band recurrence

Let the current column have two words `U,V`, with top widths `a,b`, and let
its map be rotation by `b` on `a+b` rows. Equivalently, start with the binary
column `1^a 0^b`, top order `U,V`, bottom order `V,U`. Assume
`b < a < 2b`. Write `c = a-b`.

The self-atom of `U` occupies `[b,a)`. A mandatory block round deletes it.
In the collapsed row coordinate the remaining three bands are:

| top interval | word | image interval |
|---|---|---|
| `[0,c)` | `UU` | `[2b-c,2b)` |
| `[c,b)` | `U` | `[b,2b-c)` |
| `[b,2b)` | `V` | `[0,b)` |

Their widths are `c,b-c,b`. The only common interior top/bottom boundary is
`b`, so the corner segments are `[0,b)` and `[b,2b)`. The first segment is a
whole one-source phase with source `V`; the second a whole one-target phase
with target `V`. Both have mass `b`, and no candidate has greater mass.
Whichever is accepted first, their roles conflict, so the greedy policy
selects that whole half and no atom of the other half. This conclusion is
independent of set iteration or equal-mass tie order.

After that pair round the retained `b` rows have two bands of widths
`c,b-c` and again rotate by `b-c`. Their words are either `VUU,VU` or
`UUV,UV`, according to the selected half. In both cases they are distinct;
the first is longer. Thus the recurrence preserves exactly the same
geometric form, with

```text
(a,b) -> (a-b, 2b-a).
```

For Fibonacci numbers `F0=0,F1=1`, take
`a=F_(2q+2)`, `b=F_(2q+1)`, `q>=1`. The recurrence lowers both Fibonacci
indices by two. It applies q times, ending at widths `(1,1)`; one last pair
round leaves a singleton. Consecutive Fibonacci numbers are coprime, so the
initial rotation is a single cycle. These are valid primitive cyclic-BWT
columns over two byte values, not arbitrary multi-cycle permutations.

All three words at an intermediate block state are distinct: initially `U`
and `V` are different letters; subsequently `|U|>|V|`, while `|UU|>|U|`.
Both affine breaks in the table are real. Hence the itinerary band-count
trace and the exact totals are

```text
d_t = (2,3)^q, 2
n = F_(2q+3), d0 = 2, max d = 3
R = 2q+1
P_split = q
sum_t d_t = 5q+2
productions = 3q+1
```

At each `2 -> 3` block step only the `UU` fragment is a changed-word birth
under the literal-record convention. At the next phase it is either removed
or becomes a composite with `V`, so its lifetime is exactly **one phase**.
The identity-independent excess above the initial count is also q band-rounds:
`sum_t max(d_t-2,0)=q`. As `q=Theta(log n)` grows and `d0=2` remains fixed,
`P_split=O(d0)` cannot hold. Nothing in this example contradicts an
`O(d0 log n)` work target or establishes that target for general inputs.

## Reproduced measurements

The checker verifies the recurrence for `q=1..10`, up to 28,657 rows,
including exact words and coordinates, not just the count formulas.

| q | n | d0 | P_split | rounds | band-rounds | max extra-band lifetime |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 5 | 2 | 1 | 3 | 7 | 1 phase |
| 3 | 34 | 2 | 3 | 7 | 17 | 1 phase |
| 6 | 610 | 2 | 6 | 13 | 32 | 1 phase |
| 10 | 28,657 | 2 | 10 | 21 | 52 | 1 phase |

The broader diagnostic covers 27 named cases (tiers through k=64,
minimal-stratum chains through k=321, two-storey maps through 1,024 rows,
compounding and text-derived cases), 729 exhaustive single-cycle binary
columns through length 10 and ternary columns through length 7, and 128
seeded single-cycle permutations. No fallback or neutrality failure occurred.
The 857 exhaustive/random validation cases have 3,387 total rounds, and their
block-record lifetime histogram, in phases, is `{1:601, 2:85, 3:29, 4:1}`.
Those are gross block-created records, including births on count-neutral
rounds; they must not be equated with the net-growth population.

Selected named cases:

| input | d0 | P_split/d0 | largest growth-born lifetime (phases) |
|---|---:|---:|---:|
| tiers k=64 | 256 | 0 | 0 (none) |
| minimal stratum k=321 | 322 | 1/322 | 1 |
| compounding `c^9 b^36 a^35` | 3 | 4/3 | 1 |
| Fibonacci 610 | 2 | 3 | 1 |
| periodic + noise 1500 | 17 | 4/17 | 2 |

The next useful bound should control simultaneous excess or its summed
lifetime directly, allowing repeated short-lived births. Charging every
block birth once to the initial bands fails on this family. No Wikidata
measurement, constructor, unsafe code, production change or physical timing
is included.

## Supplementary independent census

A concurrent investigation was discovered to overlap after both had started.
Its later reservation was released and its evidence preserved at
[`919153d9bf5badd706a0a782b21765c9b0544882`](https://github.com/lmmx/mibz2/tree/919153d9bf5badd706a0a782b21765c9b0544882/research/synthesis/phase-band-lifetimes).
That independent checker uses a stricter identity: **both** children of a split
start fresh. It also reports Fibonacci-610 with net and parent-child split
counts both six, but twelve split-born records, all with one-round lifetime.
This difference is exactly the identity-convention distinction, not a count
contradiction. Its 44 named case/observable combinations and 300 random
single-cycle permutations are supplementary evidence; the recurrence proof
and checks above do not depend on that branch.
