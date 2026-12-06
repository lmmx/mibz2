# Exact batch certification of shared permutation words

`probe.py:verify` checks supplied labelled shortcuts against a finite permutation
without expanding each occurrence of a shared word. It streams power-of-two
word ranks and destinations one level at a time. A dictionary word is read once
and reduced through shared exact pair identifiers; its reuse by another shortcut
requires only set-bit chunk comparisons and endpoint checking.

This is a standalone reference operation for certifying the hybrid shortcut
contract in [selective partial contraction](../selective-partial-contraction/).
It does not construct or select shortcuts, certify first-return minimality,
validate compressed bzip2 input, or improve measured decoder throughput.

Run from the repository root:

```sh
python3 research/permutation-product-probes/shared-word-certification/probe.py
```

Only Python's standard library is used. Inputs are a bijective row permutation,
one byte per row, a list of explicit `bytes` words, and `Query(start, target,
steps, word_id)` records. The output contains a Boolean per query and logical
work counters. An invalid base or dictionary type raises `ValueError`; malformed
query fields return false. Duplicate dictionary entries are charged separately.
Empty words are allowed as unused entries, but a shortcut must emit at least
two bytes. Original row coordinates and ordered labels are preserved.

## Exactness

At level h, let J_h(x)=p^(2^h)(x), and let R_h(x) be the exact rank of the
2^h labels emitted starting at x, with the label at x emitted before moving.
Initially J_0=p and R_0 is the byte value. The recurrence is

```
J_(h+1)(x) = J_h(J_h(x))
R_(h+1)(x) = intern(R_h(x), R_h(J_h(x)))
```

Each level uses one fresh interner shared by the base and dictionary chunks.
The interner compares full ordered integer pairs. Its hash table can collide
without making different pairs equal. By induction, two ranks at one level
agree exactly when their equal-length byte strings agree. IDs from different
levels or verifier calls have no equality meaning.

Partition a word of length L into chunks of sizes 2^h for the set bits of L,
in increasing h order. These chunks concatenate to the original word: for
L=13 the chunks have lengths 1,4,8 at offsets 0,1,5. Reduce each chunk's byte
leaves in adjacent pairs with the same interner as the permutation powers.
At its final level its single rank therefore names its exact bytes.

Before processing bit h of a query, its current row is p^s(start), where s is
the sum of already processed lower set bits. Compare the base rank there with
the corresponding dictionary chunk and advance by J_h. After all set bits,
all comparisons hold iff the complete ordered word agrees, and the current row
is p^L(start). Checking that row against the supplied target proves the stated
acceptance predicate. No assumption about cycle length or single-cycle structure
appears, so periodic words and arbitrarily repeated cycle traversal are covered.
Comparisons continue after a mismatch only to keep the implementation simple;
an incorrect query cannot regain acceptance.

## Charged work and storage

Let n be rows, q supplied queries, d dictionary entries, D dictionary bytes,
and H=max(1,bit_length(maximum dictionary word length)). Each base power costs n
pair interning calls and n jump compositions. Each valid query is inspected at
every level and compares at most H chunks. Dictionary chunks are full binary
trees whose combined leaves are D, so there are fewer than D internal pair
calls. Their decomposition and all level scans take O(D+d), since a size-2^h
chunk survives only h+1 levels. Including input validation and setup gives

**O(n H + D + d + q H) logical operations**, assuming expected constant-time
exact dictionary access. A deterministic ordered interner adds its comparison
factor; this is not a worst-case Python hash-table time bound.

Only the current and next rank/jump arrays, current and next chunk frontiers,
one interner, and query positions/flags coexist. Each interner has at most
n+D/2 pairs, and the chunk frontier has at most D ranks. Including all input,
metadata, arrays and output gives **O(n+D+d+q) live storage**. This is a scalar
storage bound, not a measured Python byte count; Python object overhead matters.
There is no retained O(n H) jump/rank table and no per-query emitted transcript.
The supplied dictionary itself still costs D bytes.

The frozen registration omitted d. That universal bound is false when there
are arbitrarily many unused empty words and n=D=q=0: merely validating those
entries costs Omega(d). The original text and this counterexample are retained
in `investigation.md`. With nonempty dictionary words d<=D, the original bound
is recovered. This correction does not change shortcut acceptance.

## Evidence and limits

Registration: `648fda35`. First implementation/evidence: `66a5d914`.
Accounting refinement: `bcdc1daf`. Final implementation and `results.json`:
`f07171d6ada2de3a4177f616665e3d082b2b897b`.

All 873 permutations through n=6 were checked with constant, alternating and
distinct-row byte labels (duplicate families removed), all starts and lengths
2..2n+1, and wrong words/endpoints/step counts: **704,726 query comparisons**.
An additional **300 seeded random cases / 239,632 queries**, **36 long periodic
queries**, **13 malformed rejections**, empty domains and a 1,000-empty-entry
dictionary passed. These are finite checks supporting the proof, not a proof
of any production implementation. The script records its own SHA-256.

Deterministic operation census at n=4,096:

| case | queries | word length | dictionary bytes | direct labelled steps | charged work units | steps / work |
|---|---:|---:|---:|---:|---:|---:|
| shared short | 4,096 | 16 | 16 | 65,536 | 90,152 | 0.727 |
| shared unaligned | 4,096 | 255 | 255 | 1,044,480 | 156,162 | 6.688 |
| shared long | 4,096 | 4,096 | 4,096 | 16,777,216 | 196,624 | 85.326 |
| sparse short | 4 | 16 | 16 | 64 | 49,232 | 0.0013 |
| single long | 1 | 4,096 | 4,096 | 4,096 | 122,914 | 0.033 |
| distinct short | 4,096 | 16 | 65,536 | 65,536 | 253,952 | 0.258 |

Charged units include pair intern calls, jump compositions, query bit tests,
rank/endpoint comparisons, dictionary partition bit tests and setup scalar items
(4n+D+4d+3q). They expose setup omitted by the first narrow counter; they are
heterogeneous logical operations, **not equal-cost instructions or timings**.
Hash probing, metadata operations, allocations and byte representation still
have implementation costs; no speed ratio is established. Shared-word controls
use a constant-labelled cycle; distinct words use seeded random labels.

Disposition: an exact conditional verifier with linear live storage; the
high-reuse operation-count criterion passes, while short/sparse/distinct-word
controls lose. The all-row setup makes this unsuitable as a universal replacement
for direct validation. The next distinct question is a demand-restricted verifier
that constructs only power states actually queried, charging memoization and
worst-case state expansion. No additional work is acquired here.

Provenance: selective-partial-contraction at
`1b9785669123b8780b2d2e334fce6ee4916bc6b2`; provisional canonical-word-concat at
`857a1e19f83df066a8a726d4d94fd2c084795fff` for the independent exact-pair-ID and
alignment-cost discussion. No arbitrary concatenation algorithm is used or
duplicated: this verifier combines equal-length halves only.
