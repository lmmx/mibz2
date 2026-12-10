# Open edge-demand trace review

Investigation: `grothendieckian-synthesis--open-edge-trace-review`.

## Frozen review question, 10 December 2026

Independently check the T115 abstraction in checkpoint
`5241a2e559f43d29604853396da2009e6492818a` against the actual Open
`src/open/lanes.rs` at `c8acabb57223ce6cfc0ae3a181d402dcb99fbf19`.
Do startup, tag probes and batch-stop/refill alter source-level edge demand order
or the relative order in which certificates could become available?

Before execution: instrument a temporary copy of the actual safe Rust walk's
edge reads and emitted rows; compare it with an independent control interpreter
on generated valid retained cycles. Also compare the interpreter's emission
order with a uniform one-visit-per-active-lane model. Preserve first divergence,
separate reads from emitted visits, and refuse unmatched source transforms.
Use one-byte words to isolate schedule and control; no claim about actual input
frequency, compiler load elimination, hardware cache misses, or timings.

Budget: 1 hour wall, at most 256 generated cases and four repairs. No production
edits, corpus census, physical run or T113/T115 implementation modification.
A useful result is a verified source-level event contract and a constructive
counterexample, or evidence the abstraction preserves the relevant order.
