claim: decoder-composition--lf-text-anchors
by: codex
outcome: done
evidence: [study](../../research/composition-probes/lf-text-anchors/README.md), [laws](../../research/composition-probes/lf-text-anchors/Anchors.lean), [locks](../../research/composition-probes/lf-text-anchors/LOG.md), [replay](../../research/composition-probes/lf-text-anchors/REPLAY.md)

# Obtain time-spaced positions directly from the last-column runs

Replacing Kempa's sentinel by a mark and a forward length handles
short cycles and even a nonclosing, CRC-valid compressed column. Grow
cuts only to the next run boundary or cap. The 16-step path takes
0.35136 map transitions per primary Open row including samples,
0.54704 ranks with postings. A separate sparse edit plan lets pages
land directly in reverse order. Checked 117 training, 116 reserved
and 256 further Wikidata blocks. No repeated whole block across files.

STOP for the tested constructors and serial lookup. Fully paid 8 and
32 took 5.798× and 10.737× control in fresh direct Wikidata ×4
on the four-CPU VM, ten balanced pairs each. With prebuilt words
and sample IDs, charging final pages, plan and CRC gave 0.775×.
Restore the serial queries alone and it loses all ten, 1.769×.
Even the single fully paid final-page validation took 21.877 s vs
1.437 s. No inference of a stage price by subtraction.

At 4.45 ns per probe, the regular spacing model with free block
selection and free queries within H steps of a base cut gives at
most 0.942% whole savings. Faster primitives and irregular clocks
remain open. Seek several ordered starts per operation across gaps.
Hosted CI tested dispatch controls only. No workstation request,
production change or release dependency.

Incidents: none.
Utility: 2 | Exact cyclic positions, reversed stopping law, independent edit placement and a priced obstruction.
