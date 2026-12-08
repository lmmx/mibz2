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
