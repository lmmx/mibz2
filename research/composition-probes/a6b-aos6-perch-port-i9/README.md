# A6b port: physical i9 run supply

Investigation `decoder-composition--a6b-aos6-perch-port-i9` (draws on
`a6b-overlay-dict-route-scoped-rescue`). Append-only record.

## Question

Does PR #2592's port of the i9-confirmed A6b endpoint into shipped `OpenCells` pass its frozen,
independently reviewed registration on the physical i9? The registration and harness belong to the
PR (`docs/journal/2026-12-06-a6b-aos6-perch-port/registration.md`, `bench/a6b_aos6_perch_i9.py`,
recipe `just bench-a6b-aos6-perch`). This investigation adds no rule and no variant. It sets the
ready signal, adds the queue row and reads the bundle back.

## Pins

- Candidate (ready pin): `71241b0be0e51dccf2a3fc223009be19e0a64ca2` on
  `claude/a6b-aos6-perch-port`. It is the C6-reviewed head `58f5e0fe49f72b8b14ade6b2b679f0b034135ad1`
  plus one delta file (`git diff --stat 58f5e0fe 71241b0b`: one file under `frontier/deltas/`).
- Control: `BASE = 12177e9bfb1fa693dd2c1ffcbf2bba29dcdb3d15`, the PR's merge base with master.
  Master has 86 commits after it, none touching `src/`, `examples/`, `benches/`, `Cargo.*` or
  `build.rs`, so no re-pin is due under the registration's section 1.
- Budget: one attempt (expect 40 minutes). STOP is never re-run unchanged. VOID re-runs only
  after its prerequisite is fixed, under a new ready tag.

## Admission

The registration's preamble asks for the claim to be admitted before the ready tag. Master holds
12 open claims against `max_open_claims = 12`. The one stalled candidate for a slot,
`low-thread-open-unification`, is held up by the draft-PR acquisition incident
(`draft-pr-acquisition-deadlock`). The owner's instruction for this run named queueing #2592's
frozen i9 recipe directly ("register and queue frozen i9 recipes ... the A6b port (#2592)"), so
the run goes ahead under this investigation lease. Admission still gates the merge: a PASS merges
only once the claim is `open`. The run itself changes no rule, bar or default.

## Log

- 2026-12-06: investigation acquired; recipe, BASE and source identity re-checked at the pin.
