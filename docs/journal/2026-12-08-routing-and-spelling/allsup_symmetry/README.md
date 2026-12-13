# Pair symmetry and paired returns: exact constructions from Allsup's thesis

Two research bundles produced on 10 December in a separate chat working from J. D. Allsup, *On groups and initial segments in nonstandard models of Peano Arithmetic* (PhD thesis, Birmingham, 2007), and Allsup & Kaye, *Normal subgroups of nonstandard symmetric and alternating groups* (Arch. Math. Logic 46, 2007). The discussion that produced them is recorded in [the lead note](../../2026-12-08-exchange/nonstandard-pa-groups-leads.md). Neither bundle contains thesis text; both cite it by proposition and page.

- [`pair_transport/`](pair_transport/README.md): the first experiment, a reconstruction of a lost original. It builds a pairing involution from the run strips (Prop. 5.3.8's closure of an exceptional set under an involution), repairs LF to the closest permutation commuting with it, and decodes from first returns on the correction support.
- [`pair_transport/followup/`](pair_transport/followup/README.md): the later construction. Interrupted pairs, shared pair interiors, absorbed singleton paths, records of at most four parts, and a three-byte routing of both exits of a pair. It also gives the field-dependent minimum-rank results (Prop. 6.2.2, §6.4) in [`fields.md`](pair_transport/followup/fields.md). It is byte-identical to the separately supplied `paired-returns.zip`.
- [`reproduction/`](reproduction/results.txt): the mibz2 rerun of both bundles on the six admitted columns. It also has the same-scope Callgrind count of shipped Open on those columns and the patch that produced it.

The bundles are vendored unmodified. They are reference code, built for correctness and counting, not speed.

## Independent verification and cost comparison

* [Reproduce all six blocks](CHECKS.md) with [expected hashes and counts](expected.csv). A separate singleton replay recovers 576,242 elimination steps at depth three.
* [Read the proofs](proofs.md) for the blockwise interrupted-pair identity, both rank minima and the displacement theorem.
* [Compare actual readers](COST.md) with pinned four-lane Open. Phase-by-phase Callgrind profiles separate construction, dependent lookups, grammar expansion, simulated misses and peak working memory.

## Dependent rounds and pairing on retained ranks

* [Four-lane replay and construction dependencies](rounds/README.md) check all four depths against the six Rust graphs and test two ways to share input scans.
* [Retained-row hybrid](rounds/hybrid/README.md) passes the lookup threshold but exceeds the construction budget even without weighted contraction. [Four counterexamples](rounds/projection/README.md) distinguish catalogue paths from disjoint pairs.

## Locality and linear recurrence

* [A further reading of Chapters 4–7](reread/README.md) tests changing the addresses while keeping every visit. It compares the cost of building three layouts, gives a fixed-tile obstruction and computes the shortest common binary recurrence of the six emitted streams.
* [Two-visit windows](reread/twohop/README.md) keep 40.91% of the eight-visit fill saving. Constructing the compact addresses consumes the saving on every block.

## Endpoint induction

* [T118 on pinned Rust](induction/README.md) separates elimination from list setup and spelling, checks repeated-winner rotations and measures five builds on the six admitted columns and all 233 large Wikidata blocks.
* [Single-use rule absorption](induction/absorb/README.md) checks which records can stay unwritten from birth, separating one pending value from later last uses and changes to the node encoding.

## Building the shorter walk directly

* [Shared run continuations and route packets](leap/README.md) gives two alternative constructors, a guard for decoding complete phrases straight to output, four 233-block checks and the next falsifiers.
* [Mixed-winner cuts and two-ended output](horizon/README.md) proves the scalar cut floor, tests independent suffix decisions and checks a smaller delimiter constructor that writes decoded bytes and validates CRC from both ends.
