# One existing word supplies both an extension and the address after it

12 December · [Plan and prior work](PLAN.md) · [Census](screen.cpp) · [Worker](join.rs) · [Transform](adapt.py)

We want the same operation to evaluate **different** content and avoid forming an eligibility or address directory before applying it. Use the moment when the worker assigns an edge. An edge at s carries a payload ID and next index q in a 32-bit word. Assignment groups have the same final letter, in increasing byte order. All the q values in a band come out of the real thin queues. Source indices within a band are consecutive. The order in which points are visited on the final lap is entirely unknown.

## Integer operation

Let b address bits suffice and put L = 2ᵇ. The native packed value is aL + q, where IDs a below 256 are literal bytes. Extend the catalogue by the words ab₂ for literal b₂ < a < 128. Use contiguous IDs Dₐ + b₂ with Dₐ = 2048 + a(a−1)/2. There are 8,128 possible pairs, in a prescribed order independent of text or code frequency.

Initially all slots have unsigned maximum. On assigning a literal a in the enabled range at s, read the existing word z at q once. If z < aL, store z + DₐL at s. Otherwise store the ordinary value. In the first case **the same addition** both adopts the position following q and changes the spelling to the correct ordered pair. The extra address had already been computed by the queue. No iteration at the right operand, no access to a head, no search for a second endpoint. The write at q stays. There is no codebook lookup to decide what to pair. No two consecutive words have to be equal. A long word is ineligible.

Why it works. The comparison can only see a finished lower literal. Every one has been processed in an earlier letter group. A fused word cannot be used as a suffix. The only incoming incidence of q is s so nobody else can consume q. A slot that consumed q cannot itself be consumed, because its finished tag is now high. Nor can a still unassigned slot have been consumed. The selected adjacent pairs are disjoint, regardless of text, mark and code order within a letter. Replacing each with a single transition preserves spelling and every cycle with the usual induced order on live rows. The unused slot can be left in the array because no live transition leads there. This is a one-operand instance of contraction by arrival order. Starting a walk at the middle of a contracted pair is invalid.

## Scope before the price

[Summary](report.txt) · [Rows](screen.csv). The screen uses the [supplied geometry](../couples/geometry.hpp) exported from the paid ancestor and protects only the primary. It constructs Q from the retained letter list, instantiates every band and checks the induced outgoing and incoming degree, the lap, delivery, decoded length and CRC at every option. [Synthetic](tiny.txt) 9,000 map trials including shuffled bands and multiple cycles test both retirement rules at arbitrary marks. A body may appear in three synthetic trials.

On 233 large blocks, 26,567,581 visits, 21,672,913 single literals, 19,213,501 adjacent literal pairs not ending at the primary. Even a free matching of disjoint literal pairs removes at most 10,127,972 visits. If **unbounded** codes can always include the whole previously completed right record, the original queue order can absorb 13,166,872 with a single read each. This is just a calculation of reach, without a usable packed representation. It counts 1,860,201 such products longer than 16. A candidate code can itself be part of a subsequent product.

| Enabled a | Extra word reads | Successive line changes including first | Retired | Fraction of reads |
|---|---:|---:|---:|---:|
| 0..127 | 21,672,913 | 9,883,232 | 6,964,590 | .3213 |
| 48..57 | 11,910,092 | 5,585,215 | 3,416,776 | .2869 |
| 58..127 | 7,813,461 | 3,534,745 | 4,141,044 | .5300 |

Line change counts assume a 64-byte aligned base. Neither unique lines nor cache misses. This is a favourable accounting. It does not pay for resets or for installing pairs.

## Whole worker

Use a scratch archive of the [same pinned source](https://github.com/lmmx/mibz2/tree/12d5507aaeedc349670b2d10fdbaa901b0cfa8a0) and [segmented tour](../replication/README.md). Retain the actual queue wire operation on every band, then do the extra reads in a contiguous loop over its newly installed words before the next band. Any current word read in this loop cannot pass the strict threshold, whether or not it has already been extended. The Rust unsigned addition wraps when speculating on a rejected value. An accepted value cannot overflow. The table has 10,176 entries and b≤18. Require the native dictionary to have no more than 1,792 entries. The new separate table is initialized once per worker and refreshed on the native prefix each time. It costs 172,992 bytes of logical slots and lengths. The real table of outgoing links must first be reset to the missing tag, adding 106,270,324 bytes of stores per copy on these blocks.

Protect the sparse grid of positions congruent to the mark modulo 512. If their finished tag is still a low literal, replace it before the next band with an alias above the activation threshold. No subsequent assignment can suppress that position. Choose 96 nearly equally spaced grid positions starting with the mark as the sentinels for the real writer. A nontrial path uses the old grid. Require at least 96 grid positions, at least 65,536 rows, queued links and the original lane admission. The equality test on table length used for an initial development build could collide with an ordinary 10,176-entry catalogue. The checked version passes the split flag explicitly.

There is no live row counter to maintain in the hot loop. The original upper bound m remains valid but the tour may be shorter. Require every anchor to close on the one mark cycle and the raw bytes written to total n. Each induced edge is positive. If this cycle omits another component, the total must be smaller. A refusal, including a short cycle, goes to the archived bounded scalar emitter on the same induced links. It repeats the cycle through the primary until n as before. These are internal decoder graphs, never an untrusted direct input of arbitrary pointers.

The [overflow-checked audits](audit.csv) counted 6,954,154 retirements with all opportunities and 4,134,106 with the upper range. 28,557 and 34,093 protected aliases. Every large block took the actual tour. Its delivered visits plus retirements equal the original count block by block. All byte checks pass. [Release](cert.txt) at 1, 3 and 9 workers verifies the ×4 1,724 boundaries and all 838,800,784 bytes without pool fallback. [Ordinary differentials](altered.txt) and [additional](exercise.txt) cases agree across all five arms. Eight of the 16 extra streams take the new path, providing the inputs for another 224 truncations and bit changes. This is evidence on those tests only.

## Elapsed price

[Timings](time.csv) · [Paired summaries](paired.txt) · [Runner](price.py). Same archived pool, release flags, pinned ×4 complete in-memory decoder, caller fold, affinity and accounting as [move_reader](../move_reader/README.md). Each arm has a separate executable. The **idle** arm charges the grid, reset, catalogue, altered tour and protection, omitting the second pass over literal bands. The all arm enables literals 1–127 (a zero cannot absorb an earlier letter), high enables 58–127. The arithmetic screen included a useless check at zero. Old and new use identical compressed bytes. Timing includes the entire pool. The four-CPU quota VM is shared. In particular the range at three workers is very wide. Nine workers oversubscribe it.

Median elapsed ms and paired median elapsed ratios with wins out of ten.

| Workers | Open | Tour | Idle | All | High | All / tour | High / tour | All / idle | High / idle |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 3 | 1234.04 | 1145.73 | 1107.51 | 1195.42 | 1215.30 | 1.0165 (5) | 1.1127 (3) | 1.0348 (4) | 1.0540 (4) |
| 1 | 1988.58 | 1882.95 | 1856.25 | 2030.02 | 1969.37 | 1.0899 (3) | 1.0425 (2) | 1.0800 (1) | 1.0487 (2) |
| 9 | 780.88 | 734.17 | 736.67 | 750.63 | 737.12 | 1.0312 (2) | 1.0091 (2) | 1.0210 (3) | 1.0012 (5) |

**Reject this physical realization.** Both arms lose by all twelve paired medians in the last four columns, though some are very close. Paired process CPU medians against tour and idle lose also. Three-worker all / Open .8794 looks attractive until the corresponding tour / Open .8308. The operating conditions change enough over time that the matched comparison matters. No i9 result.

This is an instance of eliminating work in the literal sense of a quarter of the tour and those emission steps, without a saving in elapsed time. An argument from edge counts alone would have predicted the wrong direction. Finding a good suffix in an existing slot still requires the read. The next question is whether the slot can **be** the arriving queue item, or its effect can be taken while the queue is being formed. That changes the addressing problem.

Reproduce the screen, audit, release builds and checks with `bash research/synthesis/subtract/replay.sh "$scratch" "$data"` from the root with absolute directories after [fixture recovery](../diagonal/replay.sh), x86-64 and rustc 1.99.1. The reference tour build has the previously recorded interface visibility warning. Run `python3 research/synthesis/subtract/price.py "$scratch" "$data" >"$scratch/t.csv"` then `python3 research/synthesis/subtract/price.py "$scratch/t.csv"` for a fresh price.
