# Frozen before the bridge and oracle arms were timed (24 December 2026)

Seen beforehand: the regrouping control alone (A on O/S/C/K, both builds), which prices a boundary
at about 30 ns a run on Wikidata, not the 43-59 ns of #3723's per-block fit.

Cells (kernel:stream), arm A the verbatim `Huff::decode_run`, A:O the baseline:
- A:S, A:C, A:K: the control (src/regroup.rs).
- OR:O: an oracle, not a decoder. Batches run past a run's end and the true reader state there is
  given, so the only costs left are the surplus lookups and one loop exit a run. It bounds from
  below the time of any scheme that overshoots and then recovers the boundary.
- B:O: the bridge. The two tail loops become branch-free saturating steps, four a test.

Exactness (void otherwise): symbols, 256 positions, result, end bit position equal to A's, every block.
Timing: 21 rounds after a warm-up, whole-corpus passes, cells rotated, median paired ratio;
default and JCC-32B builds; Wikidata x4 (431 blocks) and text x4 (52 blocks).
Rules:
- B is KEPT for a production port only at <= 0.970 on Wikidata and <= 1.000 on text in both builds
  (#3723's bar).
- Whole-decode ceiling = (1 - ratio) x Huffman's i9 share (0.112 at 1T, 0.139 at 10T, #3718).
  If A:S's ceiling (every boundary free) is under 2% and OR:O's under 1%, run-boundary work is
  closed as a source of whole-decoder gain above 1%.

## Addendum (after the first table: B:O 1.05 KILL; OR:O 0.966-0.969 Wikidata, 0.942-0.956 text)

Diagnosis only, no new keep rule, because OR leaves about 23 of the 30 ns a run in place:
- OR:S and OD:S: the oracle's own per-symbol cost where there are no boundaries (codegen control).
- OD:O: OR with the given end state made to wait for the computed bit count, as a real recovery must.
- OC:O: OD with each run's batch count given, so the loop exit resolves at once, not at the end of
  the lookup chain. It prices the late-resolving exit, the part neither OR nor OD removes.
Same rounds, builds and corpora.

## Second addendum (after the oracle table: OC:O recovers nearly all that A:S does, OD:O about 3-6%)

The cost is the exit that resolves only when the lookup chain delivers the count. OL:O asks whether
a test one batch early (it knows a batch takes at least 4 symbols) hides it, still with the end
state given and dependent. Diagnosis against OD:O. Also reported: the sum over blocks of each
block's minimum over rounds, since this VM's per-round drift is large.
- If OL:O is not at least 0.02 below OD:O on Wikidata in both builds, early testing is dropped.
- If it is, its whole-decode ceiling is priced as in the first rule before anything is built.
