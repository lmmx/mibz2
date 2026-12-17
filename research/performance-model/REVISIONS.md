# Revisions of the model

Each revision is listed with what prompted it. A revision made after seeing a miss is never
called a prediction for the cell that prompted it.

## v1: 17 December 2026, before any comparison

The first complete model is `model.py` as committed with `predictions.tsv`. No comparison script
existed when it was committed. It is frozen; any later change gets its own entry here.

**Hindsight disclosure.** The outcomes of the six releases were already known when v1 was
written. The proposal lists them in §6, and the changelogs record them. v1 was built knowing
them, so this step can only show inadequacy, as the proposal says. The safeguards were:
- one set of relations for every release;
- every input taken from the predecessor's own run, from counts, or from measurements dated in
  `INVENTORY.md`;
- no term added to reach any particular cell.

**Choices made while writing v1, before committing:**
- **Footprint.** Touched footprint `F` comes from each kernel's own measured figure, not from
  the counting allocator's high-water. Reason: allocation counts gave lazy workers a spill stall
  larger than their total CPU, which is impossible. This was found by checking the counts, not
  by comparing with any outcome.
- **The 0.5.1 fixed cost.** For 0.5.1, `c` comes from the workers plan's cell at 8 threads.
  Reason: the teams' cells cannot anchor a workers prediction (R1's `W/N` does not describe a
  team).
- **The layout floor.** The 3% floor in R8 rests on synthesis 43 and on the proposal's §3
  ("a predicted gain of a few per cent is not a prediction").
