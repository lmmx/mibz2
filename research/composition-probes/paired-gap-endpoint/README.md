# Can two mutable orders share a predecessor?

The shipped narrow Open endpoint keeps both forward and backward links
in each of two lists. During a strict right-end Rauzy move, a band moves
from the end of one list to just after the other list's last band. Consider
the matching of **gaps** immediately before bands in the two lists.
It does not change in **any** sequence of strict moves. At equality we
can repair it with at most two new pairs. This is the permutation of
successors with a boundary suppressed. The new feature here is how to use
the invariant to acquire, execute and release the actual decoder state.

[One diagnostic and decision rule](REGISTER.md). Source tree
`9747fed2cff1fe6110ac5ec6b416f1c0be1de68d` at
`1978a841070407749ab7eeab43c9fc9c46dffaf5`, including the compact
symbol handover, out-scratch flat spelling and the public pool.
All changes to the decoder are in disposable builds. The intake, public
reader, CRC, emission, error handling and output ownership stay the same.

## State and exact step

Number labels from one. Write A, B left to right, x and y their last
labels, 0 before their starts. Give each gap the address of the following
label. Match A and B gaps if the preceding label is the same. If x differs
from y, only the A gap following y and the B gap following x remain. Pair
them and call its A address h. Otherwise h is 0. Write S for this bijection
from A gap addresses to B gap addresses, T for its inverse. Store the common
predecessor J at the A address, unused at h. Thus on the A side only h has
an exceptional predecessor (y). On B only S[h] does (x).

With widths a and b, let v = T[y], c = x if a < b and y otherwise.
Close the hole with J[h] = c, index 0 disposable. Concatenate x's word
before y's into c unless x=y, which simply drops the common tail. Subtract
min(a,b) from the remaining distance and from the larger width if unequal.

* For a < b the new tails are J[x] and y, with new hole x. In A, moving
  x after y makes the old hole follow x, the same predecessor it already
  had in B. The gap at x is now exceptional with predecessors y and the
  new A tail. If x=h the cut and insertion coincide and the new A tail
  is x itself. This is why the J read follows the write.
* For b < a the symmetric rule in A addresses gives x and J[v], hole v.
  Again there is no edit to S or T. Only one J entry changes.
* At equality drop x from A, drop the tail y from B, and if x differs
  from y rename B's remaining x to y. This removes A-address x and
  B-address y. Match their two former partners by installing v to S[x].
  If x differs from y follow with T[x] to y, using the updated T.
  Addresses of dropped labels are dead. The new tails are J[x], J[v].
  Their gaps form the new exception v unless x=v, when the two tails
  coincide. For x=y only the first pairing is needed. This also gives the
  right exception when the input had no hole and the new tails differ.

These cases preserve the representation independently of the next choice.
The ordinary list update supplies a reference after *every* step in
[gaps.py](gaps.py), including incidence coincidences and self moves.

## Acquisition, release and cost

[hole.rs](hole.rs) numbers strips and A gaps in domain order, closing a
terminal prefix in B from those gaps. The image-order pass adds B gaps
physically last, logically first in A. During B generation the adjacency
p to b gives S[p+1] = b and T[b] = p+1. Patch the rotation at the two
prefix ends and move the partner of the gap after x to the exception.
This gives every pair directly, using the same two strip passes as stock.
The extra scratch is one temporary id per strip, one provisional trailing
gap and no allocation. For ns strips, most=3ns+3. Even with a sentinel,
4(most+1)+ns words fit in the existing 8 most arena words following the
4 ns header. Width and word stay in the same slots. The first two words
become J and S | T<<16. All live ids fit in 16 bits. Safe Rust only.

After reaching the boundary, walk B backwards, subtracting widths to
assign destinations. Starting with successor h of y, at gap g=T[y] the
next B label is J[g] with A-successor g, except at g=h where x has
A-successor 0. This fills the forward A order *in that same sweep* in the
unused high half of J. The final successor is A's first label. Each S,T
word becomes a destination after its last read. Use the exact original
dictionary sealer and unchanged wiring and emission.

The gain can disappear. Every B step now has a dependent T then J read,
and ties change the pairing. The potential saving is in updates to the orders.
Step count, emitted bytes and allocation stay fixed. The narrow width guard
and tape overflow decline before sealing, preserving the header for the
stock inline-short fallback. Wide calls are untouched. No unchecked loads.
The staged decoder uses as_chunks_mut on the pinned compiler. A production
port would also need an MSRV 1.80 compatible safe view.

## Why measure this

The 10 December T118 study of consecutive winners
([prior work](../../../docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/induction/README.md))
sought fewer choices. Here the matching stays invariant even on perfectly
alternating strict winners. The neutral-round constructor STOP and compact
flat tape UNRESOLVED in frontier/dead-ends.tsv still stand. This version
needs no extra tape and no construction rounds. See also the
[earlier compact pool study](../pool-ideal-delivery/results/README.md)
for the supplied construction and emission interaction. Its VM CE point
0.456 included two large grants. Only the present through-consumer
comparison can test whether this change buys anything.

An exploratory VM comparison at 1.90.0 matched the cursor, every packed
band, inline bytes, lengths, spelling, nodes and steps on all 233 actual
narrow calls. Six alternating rounds with four hot replays per call,
restoring the consumed 4 ns header, summed to 75.49 ms stock vs 70.17 ms
new in block medians. These supplied-strip timings motivated a test. The
[notebook](https://github.com/lmmx/mibz2/blob/9d007ac944e5c91613a7bd4ca53764c32bc30bfb/research/foundations/checkpoint-20261215/record/241-hole-rust.md)
keeps the first replay error too. On 1.99.1 the minimal library harness
passed 250 enabled tests with six ignored. No physical claim.

## Rehearsal and readback

From the root on Linux at Rust 1.99.1, with the SHA-verified single copy
of Wikidata from bench/wikidata.json available locally, run

~~~sh
d=research/composition-probes/paired-gap-endpoint
python3 -B "$d/gaps.py"
python3 -B "$d/test_score.py"
bash "$d/physical.sh" --rehearse /path/to/wikidata.bz2
~~~

The rehearsal has two pairs per cell, three threads for transfer and
no hardware counters. It never gives an i9 verdict. On both machines
there are four fresh builds, each subjected to the same 132 reader and
malformed cases. Child panics are fatal even if the library would recover.
[overlay.py](overlay.py) specialises the private source and the existing
pool-study driver. [stage.py](stage.py) pins dependencies, builds offline
and verifies digests. [physical.py](physical.py) uses the pinned paired
runner and stock libbzip2 comparison code. Each binary checks its arm.

After independent review, applicable CI, run-card registration, authority
and release priority, the proposed atomic row is

~~~
bench-paired-gap-endpoint research/paired-gap-endpoint expect=15m
~~~

Verify the landed row and exact ready tag before recording dispatch.
At the reviewed pin in a clean checkout, after the final receipt, use

~~~sh
git fetch --no-tags origin +refs/heads/evidence:refs/remotes/origin/evidence
python3 -B research/composition-probes/paired-gap-endpoint/readback.py "$(git rev-parse HEAD)"
~~~

The helper checks all three receipts, roles, archive ancestry, sidecar,
size, digest, solver and recorded decision. For a failed attempt preserve
the original archive and logs. Recover a missing archive by resubmitting
the retained bundle following frontier/OPERATIONS.md. No retry or
production adoption is authorised here.

## Disposition, 18 December 2026

The diagnostic above was never queued and is retired unrun. Its harness
pins `src/` to the 0.5.28 baseline `1978a841` through
`pool-ideal-delivery/build.py`, so at any head containing current master
(0.5.33) it fails closed before building. The `bench-paired-gap-endpoint`
recipe was removed for that reason. No i9 data were collected, and the
VM rehearsal result above stands as development evidence only.

The physical question passes to the `P0` arm of
[open-strip-chain-precollapse](../open-strip-chain-precollapse/README.md)
(#3629). `P0` is this paired gap on the newer Qbase source with the
predecessor load `v` moved inside the `wx >= wy` branch. On the VM at four
workers it measured `api 0.9483 [0.9337, 0.9839]`, eight wins in nine,
whereas this registration's three-thread rehearsal was adverse. An i9
screen of `P0` against unchanged Qbase, under a fresh registration on that
harness, is the next physical test of the layout.
