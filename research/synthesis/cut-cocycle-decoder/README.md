# Cut and glue: RLE1 and CRC across any first-return cut

- **Investigation:** `grothendieckian-synthesis--cut-cocycle-decoder`
- **Mechanism:** `cut-cocycle-rle1-summary`
- **Base:** `origin/master` `aec91bad03a0eaf2b3d88d672b58932b26a86a91`

---

## Frozen protocol (written before the checker ran)

### 1. Question

Two recent lines of work cut a decoder's sequential process into pieces:

- the interval cut and Open, which cut the forward walk at a kept set of rows, so the text is a
  concatenation of return words in the order of the first-return map; and
- the RLE1 boundary work, which asks what must cross a cut in the RLE1 finish.

Do these give one construction, in which RLE1 and the block CRC are carried across *any*
first-return cut, with a definite answer to the pilot's open question: what is the minimal
exact composable summary of a piece entered in an unknown RLE1 state? That question has two
parts. How many unbounded counters must the summary carry, given that the five-case summary
carries five? And how far into a piece does the entering state matter at all?

### 2. Material (paths at the base above)

- `research/synthesis/rle1-boundary-state-pilot/README.md`: the counting automaton
  (`4q + 1` states), the five-phase non-synchronisation of a constant run, and the open question
  on interval summaries.
- `frontier/atlas/products/2026-12-02-rle1-five-case-summary.md` and
  `research/composition-probes/rle1-boundary-summary/README.md`: the five-case theorem and
  closed-form homogeneous runs.
- `research/composition-probes/rle1-crc-transfer-summary/`: CRC composition with the pending-byte
  substitution.
- `research/synthesis/interval-cut-position-census/README.md` and
  `docs/journal/2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md`:
  the interval cut and its return words.
- `research/composition-probes/rle1-crc-piece-summary/` (VM STOP) and
  `frontier/deltas/2026-12-07-rle1-output-origin-result.md` (i9 STOP): the measured price of the
  RLE1 finish.
- `src/rle.rs` `unrle_scalar`: the rule checked against.

### 3. Form of result sought

(a) and (d) of the programme: a statement in which the walk's cut and the RLE1/CRC boundary are
one object (a monoid-valued cocycle over first return), a reformulation of the interval summary
whose first consequences are derived and checked, and a paper estimate of what it could move.
It is mathematics first; any computational claim is bounded by the prior STOPs above.

### 4. Checks that will establish it

`check.py` (standard library only) writes `report.txt` and must reproduce it byte for byte.

1. **Transcription.** The eager counting automaton agrees with a transcription of
   `unrle_scalar` on validity, output bytes and partial output on `RunUnfinished`, for every
   input over `q = 2` up to length 12 and `q = 3` up to length 8, and on seeded byte inputs.
2. **Normal form.** For every nonempty word in those ranges and seeded byte words, a
   closed-form normal form (head run, break, two tracks) reproduces all five cases' exit states
   and emitted lengths, computed independently by running the five representatives.
3. **Composition.** A composition rule on normal forms agrees with the normal form of the
   concatenation for all splits of every word in the exhaustive ranges, and is associative on
   all triples there.
4. **Counter lower bound.** Witness words are exhibited whose length vectors, all with the same
   first byte and the same five exit states, contain a rank-2 lattice grid; checked by
   evaluation, for every first byte `b` in `0..=255` over a two-letter alphabet.
5. **Cut and glue.** For every text and every set of cut positions in the exhaustive ranges, and
   for seeded byte texts and cut sets, decoding each piece's tail independently (from its
   synchronisation point) and gluing heads in order gives byte-identical output, the same
   bzip2 block CRC and the same `RunUnfinished` partial output as serial decoding.
6. **Cut sets are kept sets.** On every small BWT checked, cutting the forward walk at a kept
   row set gives the same pieces as cutting the text at the corresponding positions, for every
   kept set, including every contiguous interval.

Any failure is preserved in the record before a fix.

### 5. Budget

At most one working session (about three hours), checker under ten CPU minutes, no timing, no
workstation run, no decoder change. If a part fails, the record says so and stops there.

---

## Investigation log

Before the freeze, a throwaway exploration (not kept) built the product automaton of the five
cases on small alphabets and found that its cycle weights span only rank 2. Everything below was
then derived by hand and established by the frozen checker. All six checks passed on their
first complete run; no counterexample was found and nothing was fixed. One reporting column was
added to the fixture census before the report was committed (head bytes differing from an idle
speculation), because the entering *case* overstates which pieces need repair.

`python3 check.py > report.txt` reproduces [report.txt](report.txt) byte for byte (about 40 s,
standard library only). The reference is [cutglue.py](cutglue.py).

## Results

Notation. A state is idle `I` or `(c, k)`, `k = 1..4`, with eager emission: a literal is
written as it is read, and from `(c, 4)` the next byte `x` writes `x` more copies of `c`. Give
`I` phase 0 and `(c, k)` phase `k` in the 5-cycle of byte `c`. For a nonempty word with first
byte `b`, the five entering cases of the
[five-case theorem](../../../frontier/atlas/products/2026-12-02-rle1-five-case-summary.md) are
case 0 (idle, or `(c, k<4)` with `c != b`), cases 1 to 3 (`(b, k)`), and case 4 (any pending
`(c, 4)`). A run of `b` moves case `i` from phase `i` around the 5-cycle, writing 1 byte per
step except `b` bytes on the step out of phase 4.

### 1. Head run, break, two tracks (proved; check 2)

Write `w = b^m d v` with `d != b`, or `w = b^m`.

- **Single run.** If `w = b^m`, case `i` leaves at phase `(i + m) mod 5` having written
  `m + (b - 1) floor((m + i) / 5)` bytes. This is the closed form of the
  [homogeneous-run rescue](../../composition-probes/rle1-boundary-summary/README.md), and the
  five exit states stay distinct for every `m`, which is the pilot's five-phase
  non-synchronisation.
- **The break.** At `d`, exactly one case is at phase 4, namely `i* = (4 - m) mod 5`. It reads
  `d` as a count, writes `d` bytes and goes to `I`. The four others write `d` and go to `(d, 1)`.
- **Two tracks.** From then on, the five cases follow two deterministic runs on `v`, track A from
  `(d, 1)` and track B from `I`. The two states are always equal or adjacent phases of one byte's
  5-cycle. *Proof:* an equal or adjacent pair stays so on its own byte. On another byte, a phase-4
  state goes to `I` and every other state goes to `(e, 1)`, so the pair merges unless one member
  was at phase 4, and then it becomes `{I, (e, 1)}`, again adjacent. The roles can swap.
- **Lengths.** With `N = m + (b - 1) floor(m / 5) + 1 + L_A(v)` and `D = (d - 1) + L_B(v) - L_A(v)`:

      L_i = N + eps_i + D [i = i*],   eps_i = (b - 1) [ (m mod 5) + i >= 5 ],
      exit_i = A for i != i*,  exit_{i*} = B.

So the five-case summary is `(b, m mod 5, A, B; N, D)`: a finite tag and **two** integers. The
tag set is bounded by `5q` single-run tags plus `5q (4q + 1 + 10q)` break tags, since the pair
`(A, B)` is equal (`4q + 1` ways) or adjacent in either order (`10q` ways). Words checked realise
228 break tags for `q = 2` and 354 for `q = 3`. Check 2 confirms the closed form against the five
representatives run directly on 22,030 words. It also confirms it against all 1,025 real
entering states on 123,000 (word, state) pairs.

### 2. Composition on the normal form (derived; check 3)

`nf_compose` uses the two forms and nothing else, in constant work (two evaluations of the right
form):

- after a single run of `b`, a right word starting with `b` extends the head, with a carry in
  `floor(m / 5)`;
- after a single run, a right word starting with another byte supplies the break: track A is its
  case 0 and track B its case 4;
- after a break, the right form is evaluated at A and at B, and those two results replace A, B,
  N and D.

On 70,798 splits it gives the form of the whole word, and on 40,000 random triples it is
associative and equal to the direct form. The form is thus a monoid `M` with a homomorphism from
words that factors the five-case summary.

### 3. Two counters are necessary (proved; check 4)

For any first byte `b` and any `d != b`, the words

    w(x, y) = b d (d d d b b b b d)^x (d^5)^y

leave all five cases in the same states for every `x, y`. Cases 0, 1, 2 and 4 end at `(d, 1)`
and case 3 ends at `I`. The length vectors are exactly `L0 + x W1 + y W2`, with
`W1 = (7 + b)(1,1,1,1,1) + (d - b) e_3` and `W2 = (4 + d)(1,1,1,1,1)`. (On `d d d b b b b d`,
track A reads the first `b` as a count and track B reads the last `d` as one; a run of five `d`
returns both tracks to their phases.) `W1` and `W2` are independent when `d != b`.

*Theorem.* No exact summary of the length vector of the form "tag from a finite set, plus one
integer `n`, with `L = c_tag + n v_tag`" exists, even one that also records the exit states.
*Proof:* the `(K + 1)^2` words with `0 <= x, y <= K` have distinct length vectors on a rank-2
grid, and one line meets that grid in at most `K + 1` points, so at least `K + 1` tags are needed
for every `K`.

Check 4 evaluates the family for every `b` in `0..=255` (with `d = b + 1 mod 256`) and
`0 <= x, y <= 6`, 12,544 words. Together with section 1, the exact composable state-and-length
summary of a piece entered in an unknown state carries **exactly two unbounded counters**. The
pilot's open question is thereby answered for state and length. The five-case summary's five
lengths are two degrees of freedom with bounded corrections.

### 4. Where the entering state stops mattering (proved; checks 5, census)

By section 1, once the two tracks merge every case is in the same state, so the rest of the
piece writes the same bytes, the same number of them and leaves the same state, whatever came
before. Call the merge position the piece's synchronisation point `sigma`. It falls at the
latest one byte after the first run following the break that ends with neither track at phase
4. For text without runs, that is `sigma = m + 2`: the head run, the break and one byte. A piece
that is a single run, or whose tracks never merge, has no `sigma`, and the whole piece is head.

### 5. The construction: cut and glue (checked; checks 5 and 6)

For any set of cut positions, and hence any first-return cut, the following is exact.

- **Per piece, independently:** the normal form; the head `w[:sigma]`; the tail's bytes
  written from the merged state; the tail's length, exit state and zero-seeded CRC register
  `crc0(tail)`.
- **Glue, in order:** entering states and offsets come from the normal forms alone (a prefix
  over `M`, associative and so parallel-prefixable). Each head is written from its true entering
  state, and the tail is placed after it. The block CRC register is advanced as
  `R <- (R * x^(8 |tail|) mod P) xor crc0(tail)`, because the register update is linear. The
  shift and `crc0(tail)` are per-piece constants. At the end, a final pending state gives
  `RunUnfinished` with the decoder's partial output.

Check 5 runs every subset of cut positions of every text over `q = 2` up to length 10 and
`q = 3` up to length 7, 867,011 cut sets, plus 20,000 seeded byte cut sets on run-heavy, valid
RLE1-encoded and truncated texts. Output, error, partial output and bzip2 block CRC agree with
the transcription of `unrle_scalar` every time, and 50,064 cases end in `RunUnfinished`.

Check 6 builds the BWT of every text over `q = 2` up to length 8 and `q = 3` up to length 5, and
cuts the forward walk at every kept row set: 96,700 sets, 19,488 of them contiguous intervals.
The pieces are exactly the text cut at the kept rows' positions, and glue gives the serial
output. This direction is a bijection (rows correspond to positions), so every Open kept set and
every interval cut is covered.

### 6. One object: an `M`-valued cocycle over first return

Let `psi` be the forward walk, `S` a kept set with first return `g`, and `w_s` the return word of
`s` in `S`. Then `Phi(s) = nf(w_s)` is an `M`-valued cocycle over `g`. The decoder's exit state
and output offset at each kept row are the ordered product of `Phi` along the `g`-orbit from the
primary. Each piece's tail bytes, tail CRC and tail length depend on that piece alone. For
`S' ⊆ S` the cocycle induces in stages: `Phi_{S'}(s) = Phi(s) Phi(g s) ... Phi(g^{k-1} s)`, the
product over the excursion out of `S'`. That is the multiplicativity of `nf`, checked in check 3.
The two prior lines are instances of one statement:

- the **interval cut** and Open's kept sets choose the base, the kept set `S`. The interval
  theorem says that for contiguous `I` the induced system is again an ordinary BWT, whose letters
  are the return words. Since `nf` is a homomorphism, RLE1 and the CRC commute with that
  derivation. Labelling the derived BWT's letters with `Phi` and decoding it gives the same
  product as the original, and equal return words (the census's maximal equal-word groups) share
  one label. Labels are thus acquired once per distinct word, not once per occurrence;
- the **RLE1 boundary** results choose the coefficients, the monoid `M`. The pilot's left-to-right
  boundary state (`4q + 1` states) is the case where the entering state is known; the five-case
  summary is a faithful but redundant presentation of `M`; sections 1 and 3 give `M`'s shape, a
  finite tag with `Z^2`.

So the question "what must cross a cut?" takes one form at every level of the cut. It asks for
the smallest coefficient monoid through which the decoder's cocycle factors, together with the
point in each piece after which the coefficients stop depending on the entering state. For RLE1,
state and length factor through a finite tag with `Z^2`, the dependence ends at `sigma`, and the
CRC is affine over the tail.

**Standing.** Sections 1 to 3 are proved and checked exhaustively in bounded ranges. Sections 4
to 6 are proved (they are elementary given 1 to 3) and checked in checks 5 and 6. The tag bound
in section 1 is proved, but the realised tag counts are measured in bounded ranges and are not
claimed closed. The normal form carries no CRC of the head: the construction writes heads after
the entering state is known instead of summarising their CRC. A CRC-carrying form would need the
[pending-byte substitution](../../composition-probes/rle1-crc-transfer-summary/README.md) for
case 4 and is not built here.

## Computational reading (paper estimate; no timing)

**What the construction moves.** It takes the RLE1 finish and CRC off the serial path between
pieces. Each emitter writes final bytes for its own pieces, and what remains serial is a prefix
over `M` plus the heads. On the six quantities:

- *work:* unchanged; the same automaton steps, plus one CRC shift per piece;
- *span:* the serial finish becomes per-piece, with an `O(pieces)` glue;
- *memory traffic:* one pass over the pre-RLE1 bytes is saved only if the pieces are delivered
  where they are written; otherwise a copy replaces it, which is moved work, not removed work;
- *temporary storage:* one normal form (about 22 bytes) and one head (about 3 bytes) per piece;
- *output assembly:* unchanged;
- *upstream cost:* none, since every quantity is read from the piece itself.

**Granularity decides it.** Fixture census (repository fixtures, *not* the primary corpus):

| fixture | pre-RLE1 bytes | RLE1 runs | mean head | head bytes at stride 8 | head bytes at stride 64 Ki | head differs from idle speculation |
|---|---|---|---|---|---|---|
| `zero-memset-u9u10-i9/corpora/text.bz2` | 13,270,548 | 388,162 | 3.35 | 41.8% | 0.0052% | 11.8% |
| `pooled-division/corpora/records.bz2` | 2,400,002 | 2 | 3.01 | 37.6% | 0.0048% | 0.001% |
| `zero-memset-u9u10-i9/corpora/runs.bz2` | 126,868 | 25,311 | 5.02 | 62.7% | 0.0071% | 79.7% |

- **Edge granularity.** Open's pieces average about 7.7 bytes, so the stride-8 column applies:
  around 40% of bytes would be head. Glue at edge granularity is therefore not cheaper than the
  serial finish. A rescue exists: speculate that every piece is entered idle, and repair only the
  pieces whose head bytes differ. Repair tracks the density of RLE1 runs: 0.001% on `records`
  and 11.8% on the run-heavy `text`. Wikidata x4 has 48,116 runs in 209.7 MB
  ([rle1-crc-piece-summary](../../composition-probes/rle1-crc-piece-summary/INVESTIGATION.md)),
  0.023% of bytes against `text`'s 2.9%. In proportion, that is about 0.1% of pieces. This is an
  estimate by proportion, not a measurement.
- **Lane granularity.** Four lanes, or sixteen free rows, put the head share near 0.005%, and
  the glue costs sixteen classifications and sixteen CRC shifts per block.

**Against the ground.** On the destination cell (10T/8W, block-parallel), the
[i9 consumer replication](../interval-cut-consumer-i9/README.md) found the walk off the
critical path. The RLE1 finish is a few percent of a decode, and skipping its run scan showed no
measurable room ([rle1-crc-piece-summary](../../composition-probes/rle1-crc-piece-summary/INVESTIGATION.md),
VM). Moving the finish's origin was an i9 STOP
([rle1-output-origin](../../../frontier/deltas/2026-12-07-rle1-output-origin-result.md)). A
construction that moves span, not work, has no paper gain on that cell, so **no engineering probe
is opened**. Where it does apply is intra-block parallel output: fewer blocks than workers (one
block, small inputs, a stream's tail) and any delivery that keeps output in pieces. There, the
RLE1/CRC finish stops being an ordering constraint, and the remaining dependency is the walk's
own order of pieces.

## What this changes in the programme's picture

- The pilot's open question is answered for state and length: the minimal exact composable
  interval summary is a finite tag with two counters, and two is a lower bound.
- The "five phases never synchronise" obstruction is located: it lives entirely in a piece's
  first run. After the first break, at most two tracks remain, and they merge at the next break
  where neither is at phase 4.
- Any first-return cut, whether Open's, an interval or a lane split, carries RLE1 and the CRC at
  `O(1)` per piece plus its head. Placement, not RLE1, is the remaining cross-piece obstruction,
  in agreement with relation 3 of the
  [7 December synthesis](../../../frontier/deltas/2026-12-07-synthesise-oracle-delivery-bistability.md).
- **Library handoff:** sections 1 to 3 belong in the proposed `spin-arb/automata-theory`
  repository next to the pilot. The general question there is when a subsequential transducer's
  interval summaries factor through a finite tag with `Z^r`, and how small `r` can be. For RLE1,
  `r = 2`; the pilot's length-only consumer is a further instance.
