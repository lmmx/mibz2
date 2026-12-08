# Harnessing the convergence: drafted direction for two programmes (8 December 2026)

Owner, 11:51Z: the morning's discussion was useful and should be harnessed rather than left as
conversation. This entry turns it into **drafted lead text** for the lead owners to integrate once,
through the coordinator. It follows
[observation, evaluation and the representation families](2026-12-08-observation-evaluation-and-representation-families.md)
and [fully paid first](2026-12-08-fully-paid-first-and-contention-is-general.md). The drafts add
questions with frozen outcome classes, not process.

## The distinction to preserve (ChatGPT, 11:51Z)

The representation families in the previous entry (rank-computed LF, joint ranking, doubling,
strips) are **priced representatives, not exhaustive descriptions**. A parametric region could give
a whole excursion's spelling and continuation directly, without evaluating its LF steps. Collective
evaluation need not be list ranking, and recursive evaluation need not be pointer doubling. The
existing experiments price particular realisations: they are benchmarks for new mathematics to
beat, not a statement of what form it must take. The difference is between searching inside a
known algorithm family and finding a setting in which new families become possible.

## The research cycle this makes explicit

1. **The oracle says what would be valuable.** Which information, supplied free, moves the wall,
   and by how much.
2. **Mathematics looks for a structure in which that value is accessible.** That is, a definition
   under which the information is a cheap consequence of what is already paid.
3. **Physical experiments test whether the structure keeps its advantage when realised.** That
   includes when many decoders run at once.

The oracle experiments become a means of interrogating the mathematics, not only of assessing
implementations.

## Draft A: decoder-composition, a representation-under-contention test (after test A)

**Correction (ChatGPT, 11:55Z, verified against the #2839 registration).** Test A runs in the
admission-window probe's pool cell, with construction **and codes and order supplied**: its walk
replays supplied codes and order, not Open's real traversal. So test A gives the curve of the
partially idealised pool, not Open's curve, and this test **cannot reuse its design unchanged**. Both
representations must be measured through the real consumer, the four-lane walk discovering its own
codes and order, with construction supplied and matched in both arms. Test A's admission limit and
fit against measured active decoders carry over; its cell does not. The arms below are amended
accordingly.

Proposed as a lead 0 investigation, registered once test A's receipt (#2839,
`bench-pool-concurrency-sweep`) is on master and its design can be reused unchanged:

- **Question:** does the interval-cut residual representation keep, gain or lose its evaluation
  advantage over Open's own table as more decoders run at once?
- **Arms:** prebuilt Open tables against prebuilt interval-cut residual tables
  (`research/synthesis/interval-cut-emitter-consumer/`; #2644's harness), construction supplied and
  matched in both. Codes and order are **not** supplied: the real four-lane walk discovers them, as
  in #2644. Real scanning, on 4 to 9 pool workers under test A's admission limit in decoded bytes
  waiting. Fit against **measured** active decoders, not requested workers. Byte-exact output and
  #2644's VOID checks apply.
- **Frozen outcome classes** (ChatGPT, 11:51Z), on the residual arm's per-block saving against
  Open's as a function of measured active decoders:
  - **ADVANTAGE-GROWS:** the representation relieves shared-cache contention;
  - **ADVANTAGE-CONSTANT:** it reduces computation but does not change scalability;
  - **ADVANTAGE-VANISHES:** the isolated benefit is physically masked under contention;
  - **ADVANTAGE-REVERSES:** it introduces a worse contention pattern.
- **Why now:** it values the mathematical transformation before anyone invests in acquiring it, and
  none of the four outcomes requires a residual builder to exist. The clock-fibre wavefront result
  (STREAMS; 0.756 of walked strip visits) is a live acquisition line; this test says how much a
  successful builder would be worth on this machine.
- **Not a pool intervention:** it measures a representation inside an existing cell and does not
  change the pool, so the lead 0 i9 gate does not apply. Order after #2840 and test A.

## Draft B: grothendieckian-synthesis, oracles as specifications (inverse research)

Proposed as one lead (starting points, not a task list) in the existing programme:

- **Specifications from oracles.** For each oracle saving on master, write the specification a
  construction must meet:
  - which information it must deliver;
  - its acquisition price at break-even and at retention of a stated gain. The interval-cut
    consumer: break-even 151.2 µs per Open-route block beyond Open's construction; about 6.3 µs
    to keep about 15 ms, under #2846's idealised assumptions;
  - once draft A has run, the concurrency slope it must not exceed.

  These are targets for particular gains, not universal criteria.
- **Observation–evaluation factorisation on the residual.** Choose a candidate set of already-paid
  observations O and a target evaluation E (ordered output fragments, not necessarily per-row
  positions), then classify the fibres:
  - where E is constant on the fibres of O, the decoder need not recover the distinction;
  - where it is not, the counterexample is an obstruction naming the observation that would resolve
    it.

  placement-against-spelling's indistinguishability witnesses are the starting material. The
  narrow first question: how much freedom remains in GUID-field membership and phase, restricted to
  the part that changes the ordered output? A negative answer is itself a classification.
- **Benchmarks, not boundaries.** A new representation reports which priced representative it
  beats on the residual (strips #2810; rank-based LF and move structures; joint ranking #2755;
  doubling #2786 and knuth-fascicles #123). It also says whether it is a new family or a better
  member of an old one.
- **Scalability as a property of a representation.** Once draft A exists, constructions report
  their per-block cost slope under concurrency beside acquisition and evaluation cost.

## For the libraries (optional, their programmes decide)

The factorisation question has a natural form in each library repository, as a question of their
own rather than a service to mibz2:

- **word-algebra:** for which morphisms or word families does a transformation's output (for
  example a BWT image) factor through a coarse observation such as return words or run structure?
- **species-calculus:** when can a natural transformation be evaluated on a structure without
  constructing the intermediate species?

If either programme takes it up, results flow back through the existing cross-repository channel.
