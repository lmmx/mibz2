claim: decoder-composition--u10-one-thread-port
by: claude-code
outcome: partial
evidence: research/composition-probes/u10-one-thread-port/README.md; research/composition-probes/u10-one-thread-port/data/table.md; research/composition-probes/u10-one-thread-port/PHYSICAL.md; ready-pin branch bench/u10-one-thread-port at d478e888

The smallest port of U10's one-thread advantage, routing each block to shipped `OpenCells` or
shipped `Cells` before the open kernel touches it (`R_rec_sym`: `OpenCells` iff its record share
is in `OpenCells`' admission range and its symbols are under 32% of the bound), executes 0.914x
`Cells`' instructions on Wikidata under the same driver, exactly `Cells`' on text and 1.054x on
the one runs block, with 0.61x `Cells`' peak RSS on Wikidata. All six arms are byte-exact on
three corpora. The full `OpenCells` route lost text/1 on the i9 because `OpenCells` sends the
blocks it refuses to `Segmented` where `Cells` tries its own induction; the symbol rule keeps
every text block off the open kernel. It qualified under a protocol frozen before counts. A
one-thread i9 panel (three cooperative recipes, five same-binary `ab` arms, frozen rule and
scorer) is registered at `d478e888`. Next action: one independent C6 review of that registration
at its exact head, a PR for its CI, ready tags and queue rows, then the readback.
