# derived-move-branchless — append-only investigation record

Registration frozen at `6d1905af64aac8884dd7371ca11693978d4c9a65` (`registration.md`).

## 1. Implementation (pre-timing)

- Crate copied from `derived-column-routing` at `be83dcec`; controls (`packed_edges`,
  `derived_select_rle_u8`, `ctrl_open_fwd_4lane`) unchanged. New arms in `src/move_arms.rs`.
  The wavelet-matrix and reverse-LF arms remain compiled and synthetic-checked but are not in
  the timed set (they are not controls for this question).
- **Deviation, recorded before any timing:** the first balancer split once per band per pass
  with a 64-pass cap. On the held-out blocks pure `d = 1` balancing (which the balancing theorem
  guarantees terminates) hit that cap: cascades propagate one hop per pass. Replaced by a
  worklist balancer (band images partition `[0, k)`, so a new start re-queues at most one band).
  The `p64` non-constructibility bound becomes `> 4·B_0` splits instead of 64 passes. Neither
  arm hit it.
- Smoke run (1 repeat, not evidence): exactness 210/210 synthetic, 812/812 held-out decodes, and
  the exhaustive per-row move check on every block passed.
