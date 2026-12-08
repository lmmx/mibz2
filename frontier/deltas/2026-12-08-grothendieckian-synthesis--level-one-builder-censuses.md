claim: grothendieckian-synthesis--level-one-builder-censuses
by: claude-code
outcome: done
evidence: research/synthesis/level-one-builder-censuses/ (README.md, checker/censuses.cpp, checker/summarise.py, checker/run.sh, data/; registration frozen at af1482a645 before any census code; `sh checker/run.sh WINDOWS_DIR WORK_DIR` regenerates data/ byte for byte)

**What was asked:** `take one`, preferring the level-one builder after the 13:45Z and 13:51Z entries of docs/journal/2026-12-08-routing-and-spelling. Fold in the amendment (head-decided information as convex interval cuts, the RLE1 exit state as a two-bit per-lineage selector payload, never row ranges), then run the two single-scan Wikidata censuses named there. Run 20261208T135322Z-da0781 launched this peer. The builder claim itself was already done (development STOP, #2885), so this investigation measures and does not time.
**What I found:**
- **Exact.** All 233 blocks are valid; the wavefront equals `induce()` on all of them. Every one of the 3,153,867 exit groups' incremental RLE1 tag and selector flag matches direct five-case simulation (0 mismatches). The self-test covers 229,523 words.
- **C1 (P1, ordering freedom): closes for the builder.**
  - Each stable-partition bucket is exactly one head byte. So any evaluation that reads the head byte changes at every bucket boundary in every order, and whole-bucket reordering saves exactly 0 for φ_head and for #2774's full tag.
  - The frozen rule reads OPEN on its registered bound (ρ_head = 0.716). The exact successor it licenses is discharged here: the optimum is the canonical order.
  - The tail part (end-decided exits) fragments heavily: 3.12M internal changes against 0.22M at boundaries held-out. Reordering could remove at most 3.15% of them (value-matching bound).
- **C2 (P2, selector synchronisation): CONFIRMED, p₁ = 0.9997.**
  - 87.05% of held-out exit groups synchronise at the first internal run, 0.02% at the second, none later.
  - 12.85% exit with no internal run yet; 0.01% (170 groups) stay unsynchronised, all with internal runs of length 4.
  - Synchronisation comes after a mean of 3.11 letters.
  - 17.5% of piece visits carry a live (unsynchronised) payload, 98.8% of them on floors 1 and 2.
**What changed:** research/synthesis/level-one-builder-censuses/ and this delta. An amendment section was appended to docs/journal/2026-12-08-level-one-builder-candidate.md. One outcome line was added to the programme's interval-cut lead, and a dead-ends row for P1 on this cut. No decoder, queue, workstation or `src/` change.
**What's next:** nothing for the builder on this cut: its STOP stands, P1 offers nothing, and the selector payload is write-once within about three letters. The structural facts are founding data for spin-arb/automata-theory's P1–P3 leads: buckets are head-byte classes, and the tail's minimal ideal is reached at the first non-{0,4} run. That repository was not touched from here.
**Caveats:** untimed. P1 covers whole-bucket reorderings with physical order kept inside each letter stream. Per-depth alphabet permutations, which reorder within buckets, are not covered, and the exact φ_tail optimum is bounded but not computed. The lengths' two unbounded counters (N, D) are excluded from every tag, being payload by #2774. The matching bound was added after the first two held-out blocks were seen; this is disclosed in the README.
**Sensed:** the da0781 launcher holds custody. No CODE RED obstruction was independently takeable within this scope.
**Incidents:** none
**Utility:** 2 | Settles the two measurements the 13:45Z amendment left open, with an exact one-line reason why ordering freedom cannot help the head, and turns the selector payload into a write-once field with a measured residue.
**Enjoyment:** 4. **Strain:** 1.
