# Level-one builder censuses: floor fragmentation under reordering, and selector synchronisation

- **Investigation:** `grothendieckian-synthesis--level-one-builder-censuses`
- **Mechanism:** `level-one-floor-fragmentation-and-selector-sync-census`
- **Base:** `origin/master` `744e87bda5` (8 December 2026).
- **Run:** swarm run `20261208T135322Z-da0781` (one peer; builder payload and censuses).
- **Draws on (provenance only):** `research/synthesis/clock-fibre-wavefront/` (the `fixed:GF:1:4`
  wavefront, its checker and its block preparation), `research/synthesis/cut-cocycle-decoder/`
  (#2774: the RLE1 five-case normal form `(b, m mod 5, A, B; N, D)`),
  `docs/journal/2026-12-08-routing-and-spelling/README.md` 13:45Z and 13:51Z (P1 bucket-order
  formula, P2 exit selectors and their keep/swap/copy law), and
  `research/synthesis/interval-cut-wavefront-builder/` (the builder's STOP, which this does not
  reopen).

---

## Frozen registration (written before any census code was run)

### 1. Questions

The 13:45Z entry leaves two measurements for whoever owns the level-one builder, and amends the
builder's representation: head-decided information is carried as convex interval cuts, the RLE1
exit state as a two-bit per-lineage selector payload, never as row ranges. The builder claim
`interval-cut-wavefront-builder` is already done (development STOP, r = 6.93), so this
investigation does not time a builder. It measures the two structural quantities that decide
whether the amendment's two levers (ordering freedom, P1; selector payload, P2) are worth carrying
into any later builder, on the real `fixed:GF:1:4` wavefront.

- **C1 (P1).** On each floor the wavefront scans, the pieces are a concatenation of buckets (the
  stable partition's letter classes), each internally in canonical row order. For an evaluation
  φ of a piece's history, G = 1 + Σᵢgᵢ + (boundary changes), where gᵢ counts value changes inside
  bucket i and cannot be removed by reordering whole buckets, and the boundary term is at most
  m − 1. How large is the removable term against Σgᵢ?
- **C2 (P2).** Under prepending, a lineage's exit selectors are fixed once a run of length
  ≢ 0, 4 (mod 5) becomes internal. What is the distribution of synchronisation depth (internal
  runs, counted from the tail, up to and including the first such run), and what share of the
  wavefront's piece visits still carries a live (unsynchronised) two-bit payload?

### 2. Material and objects

- The 233 admitted Open-route blocks of the pinned Wikidata corpus (`bench/wikidata.json`,
  windows from the `bench-data` branch), prepared by the clock-fibre pipeline
  (`assembly_open_prepare.py`, `prep.cpp`): 116 held-out (decisive) and 117 training (reported).
- The base `B1:GF:1:4` = `[gf₁, gf₄)` of `bucket_grid`, exactly the clock-fibre census's B1.
- The wavefront of `clock-fibre-wavefront/checker/fibres.cpp`, re-implemented in the census checker
  with a history tree; its groups must equal `induce()` on every block (the clock-fibre gate),
  or the block is void.
- **Histories.** A piece on floor d has a history of d + 1 bytes in text order; its first byte
  (the head) is the newest, acquired by prepending. Bytes are the block's RLE1-encoded bytes.
- **Evaluations (finite tags; the two unbounded length counters N, D are payload by #2774 and
  excluded):**
  - φ_full = (head byte b, head-run length m mod 5, tail byte, the five entering cases' exit
    phases) — #2774's tag `(b, m mod 5, A, B)` with the tail byte made explicit;
  - φ_head = (b, m mod 5): the head-decided part, the part the amendment carries as cuts;
  - φ_tail = (tail byte, five exit phases): the end-decided part, carried as payload.
- **C1 counts per floor:** pieces, m (non-empty buckets), Σgᵢ, B_can (boundary changes in the
  canonical bucket order) for each φ. G_can = 1 + Σgᵢ + B_can (when the floor is non-empty).
  B_can is an upper bound on what any bucket reordering can save on that floor; the exact
  optimum is not computed.
- **C2 per exit group** (one lineage endpoint; weighted by groups and by rows): runs k of the
  return word; category single-run (k = 1), no internal run (k = 2), synchronised at depth j,
  or unsynchronised with k ≥ 3 (every internal run ≡ 0 or 4 mod 5); letters acquired at the
  synchronisation point. **Per piece visit:** state single-run, broken-unsynchronised or
  synchronised.

### 3. Exactness gates

- Self-test: incremental exit phases (prepend law) against direct five-case RLE1 simulation, and
  the selector rule (keep at 0, swap at 4, copy at 1 to 3) against "all five exit phases equal",
  on all words over three letters up to length 9 and on random words.
- On real blocks: the wavefront's groups equal `induce()` (group count, strip visits, tokens,
  residual LF); every exit group's incremental tag equals direct simulation of its whole return
  word; and its synchronisation flag equals "five exit phases equal". Any mismatch voids the block.

### 4. Decision rules (frozen)

Held-out totals decide; training is reported beside.

- **C1.** Let ρ_φ = ΣB_can / (ΣB_can + Σgᵢ) over all held-out floors: the largest fraction of
  equal-value-run boundaries any whole-bucket reordering could remove. For φ_head (the information
  the amendment keeps as geometry):
  - ρ < 0.10: **CLOSE** the ordering-freedom lead for the level-one builder (internal changes
    dominate);
  - ρ ≥ 0.25: **OPEN** an exact per-floor optimisation census (subset DP or SCS) as a successor;
  - otherwise **MARGINAL**.
  ρ for φ_full and φ_tail is reported, not decisive (the amendment takes the tail out of geometry).
- **C2.** Among held-out exit groups with at least one internal run, let p₁ be the share
  synchronised at depth 1. **CONFIRMED** (13:45Z's expectation) if p₁ ≥ 0.90; otherwise
  **REFUTED**, with the distribution. Also reported: the share of held-out piece visits in the
  broken-unsynchronised state (the live two-bit payload), and the unsynchronised residue's run
  lengths.

### 5. Budget

One session; untimed censuses on this host (C++17 and Python's standard library). No decoder,
production path, queue or workstation change.

<!-- RESULTS BELOW -->

## Results

Reproduce: `sh checker/run.sh WINDOWS_DIR WORK_DIR` with `WINDOWS_DIR` the `bench-data` branch's
`windows/wikidata-20261019` (plus `bench/wikidata.json`); it regenerates `data/` byte for byte
(`data/SHA256SUMS`; 431 CRC-checked blocks, corpus `82f65ace…9915`, 233 admitted).

**Order of work, disclosed.** The registration was pushed at `af1482a645` before any census code.
The checker was then written, self-tested, and run on the first two held-out blocks. That run
showed that the registered bound B_can is unattainable for every evaluation that reads the head
byte (below), so a tighter **value-matching bound** u was added (`matching_bound`, with its own
brute-force self-test) before the full census. The frozen rules are applied unchanged; u is an
addition, reported beside them.

### Exactness

- Self-test (`data/selftest.txt`): 229,523 words (all ternary words to length 9 and 200,000
  random words with runs). Incremental exit phases against direct five-case simulation: 0
  mismatches. Selector synchronisation against "all five exit phases equal": 0. Depth against the
  internal runs read directly: 0. Matching bound below the best order (20,000 brute-forced floors
  of up to six buckets): 0.
- Real blocks: all 233 valid. The wavefront's groups equal `induce()` on every block (0
  mismatches). Every one of the 3,153,867 exit groups' incremental tag and synchronisation flag
  equals direct simulation of its whole return word (0 mismatches). Held-out totals reproduce the
  clock-fibre census: W = 6,707,182 piece visits.

### C1: whole-bucket reordering cannot help the head-decided part (`data/summary.txt`)

**A structural fact first.** On floor d + 1, the stable partition's bucket c holds exactly the
pieces whose newest letter is c, so every history in a bucket has head byte c, and distinct buckets
have distinct head bytes. Any evaluation that determines the head byte (φ_head, φ_full) therefore
changes value at **every** bucket boundary, in **every** order. Its boundary term is m − 1 whatever
π is, and reordering saves exactly zero. The census confirms it: the matching bound u is 0 for
φ_head and φ_full on every floor.

Held-out sums over 15,026 floors (Σ(m − 1) = 241,964; median m = 13, maximum 76):

| evaluation | internal Σgᵢ | canonical boundary changes | registered ρ | value-matching bound | removable at most |
|---|---:|---:|---:|---:|---:|
| φ_full (#2774's tag) | 3,121,718 | 241,964 | 0.072 | 0 | **0** |
| φ_head = (b, m mod 5) | 96,109 | 241,964 | 0.716 | 0 | **0** |
| φ_tail = (tail byte, exits) | 3,116,918 | 224,888 | 0.067 | 122,330 | 105,254 (3.15% of G − 1) |

Training is the same to two figures (ρ_head 0.721; φ_tail at most 3.12% removable).

- **Frozen rule, applied as written:** ρ_head = 0.716 ≥ 0.25, so **OPEN** an exact per-floor
  optimisation census as a successor.
- **That successor is discharged here.** The exact per-floor optimum for φ_head is the canonical
  order, by the structural fact above, so the licensed census would find zero savings.
  ρ_head is large only because the head part is nearly convex inside buckets (96k internal
  changes over 6.7M pieces); its boundary changes are irreducible, not removable.
- **The tail part** is what fragments: about one change for every two adjacent pieces. Internal
  changes outnumber boundary changes 14 to 1, and no whole-bucket order can save more than 3.15%.
  On floors with at least 1,000 pieces, the ratio is 41 to 1. This is the geometric side of 13:45Z's
  amendment: the tail cannot live in row geometry.

**Reading: the ordering-freedom lead (P1) closes for the level-one builder.** For the information
the amendment keeps as geometry, the canonical order is already optimal. For the information it
moves to payload, reordering is worth at most about 3%. Not covered: per-depth alphabet
permutations that give up physical order inside letter streams (13:45Z's last P1 bullet), which
reorder within buckets too, and the exact optimum for φ_tail, which is bounded but not computed.

### C2: the selectors synchronise at the first internal run

Held-out, 1,546,491 exit groups (25.5M rows):

| category at exit | groups | rows |
|---|---:|---:|
| single run (no break, no selectors) | 1,094 (0.07%) | 6.64M (26.0%) |
| two runs, no internal run yet (selectors still the identity) | 198,699 (12.85%) | 5.29M (20.8%) |
| synchronised at depth 1 | 1,346,291 (87.05%) | 13.56M (53.2%) |
| synchronised at depth 2 | 237 (0.02%) | 478 |
| synchronised at depth 3 or more | 0 | 0 |
| unsynchronised with internal runs | 170 (0.01%) | 1,539 |

- **Frozen rule:** among groups with at least one internal run, p₁ = **0.9997 ≥ 0.90: CONFIRMED.**
  Training gives 0.9997 too.
- The unsynchronised residue is exactly what 13:45Z predicted: every one of its internal runs has
  length 4 (170 runs, all of length 4; none of length 5, 9 or 10). No lineage needs more than two
  internal runs to synchronise.
- Synchronisation happens after a mean of **3.11** letters (the tail run, one internal run, and the
  letter that closes it).
- **Live payload.** Of the wavefront's 6.71M piece visits, 81.2% are already synchronised, 17.5% are
  broken but not yet synchronised (98.8% of those on floors 1 and 2; from floor 3 on, 13,687 of
  4.53M visits), and 1.4% are still a
  single run. The two-bit payload therefore stops changing almost at once: it is a write-once
  field per lineage, set within about three letters of birth.

### Consequence for the builder's representation (the 13:45Z amendment, folded in)

- **Head-decided information as convex interval cuts.** C1 shows the canonical stable-partition
  order is already optimal for it. Nothing is gained by reordering buckets, and the builder needs
  no ordering machinery for P1.
- **The RLE1 exit state as a two-bit per-lineage selector payload.** C2 shows it is fixed within
  about three letters of a lineage's start, after its first internal run, for 99.97% of lineages
  that have one. A builder can set it when the tail run ends and the next run closes, then copy it
  unchanged. Only 0.01% of lineages carry the swap state to exit.
- **Never as row ranges.** C1's tail column puts a number on this: as geometry the tail costs
  about 3.1M value changes held-out, against 0.1M for the head.

None of this changes the builder claim's STOP (`interval-cut-wavefront-builder`, r = 6.93). That
verdict was bound by instruction work per piece and by the full-spelled level-2 table. The selector
payload removes no piece visit, and P1 offers no saving to spend.

No decoder, queue, workstation or `src/` change was made.
