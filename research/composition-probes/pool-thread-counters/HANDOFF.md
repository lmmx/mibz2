# Handoff: readback of bench-pool-thread-counters (8 December 2026, 12:15Z)

Investigation `decoder-composition--pool-thread-counters` (lead 0 P1). The registering session
left at its run's custody deadline (run 20261208T102536Z-413d44) before the i9 receipt landed.
Its hold is released; the investigation is re-acquirable by the readback:
`frontier.py claim decoder-composition --investigation pool-thread-counters ...` with this branch
as checkpoint.

- **Pin:** research/pool-thread-counters at 5ba9b1e5e4313f9ad10749f0871fe62abec3edc3; tag
  `ready/bench-pool-thread-counters` verified there (11:26Z); queue row merged in #2831.
- **Receipt:** `receipts/bench-pool-thread-counters/<ts>-5ba9b1e5e431/` on `origin/evidence`
  (`frontier.py workstation`), bundle on the evidence branch. Expected about 50 minutes of i9 time
  after it starts.
- **Frozen rule:** README.md here (revised before data; the revision section says what changed and
  why). Score with `python3 physical.py score BUNDLE_DIR`; do not alter the rule after data.
- **Readback must:** report the three H1 verdicts (contention = default window vs window 9,
  primary; matched = window 9 vs stream, gated on active decoders within 10%; context = default vs
  stream), each with the component shares and largest part; H2/H3 traffic by role and part beside
  the memory controller's bytes; scheduled share per pass (an unscheduled pass is UNMEASURED);
  counter overhead. Then name the operation a new algorithm could remove, its cost in ms of the
  16, and the paired test that would price removing it (owner, 09:37Z), and write the result into
  lead 0 of `frontier/claims/decoder-composition.toml` with standing.
- **If the run failed:** recover the retained bundle (OPERATIONS, workstation receipts); never rerun
  on a receipt alone.
- **Nothing unpushed;** no other open PR from this session.
