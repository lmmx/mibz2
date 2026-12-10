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

## Review execution record

- First implementation: 128/128 source/interpreter matches, 64,544 emitted
  visits and 79,868 source reads. `results-v1.json` preserves its output.
  Its uniform comparator retired and swap-removed immediately inside the tick,
  permitting an extra same-tick dispatch. Inspection of T115's subsequently
  pushed `census.cpp` showed that it retires lanes after the complete tick.
  Consequently its 128/128 emission-order difference count is **invalid for
  T115**. Repair 1 changes only the uniform comparator to tick-end retirement;
  the actual-source instrumentation and independent source interpreter are
  unchanged. No corpus work or performance measurement is involved.

- Corrected comparator: **128/128** actual-source/interpreter event traces match;
  **126/128** emission orders differ from the T115 tick-end model. The ring and
  anchor-chain fixtures preserve emission order. Every row is emitted once,
  each fixture's output is exactly `x^m`, and the walk clears all anchor tags.
  Current `results.json` contains counts, first divergences, trace hashes and
  deterministic fixture prefixes. Maximum observed extra source reads: **132**.

## Result: a source-level trace is not a visit trace

T115's current model (`b312b63a0cc816ae83882738d8b195e8da290863`,
`census.cpp:64–91`) correctly declares its startup/tag abstraction. It preserves
anchor selection and end-of-tick refill order, but does not preserve the shipped
walk's complete source-level demand trace or always its emission order.

The distinction has three concrete causes in `src/open/lanes.rs`:

1. `start` emits an anchor immediately, then `hit` reads its successor. A
   one-word segment makes `start` consume another anchor in the same call.
2. `run<K>` first loads **all K edges**, then checks their tags. If any is tagged,
   none of those words is emitted. Non-tagged rows from this aborted batch are
   loaded again after the refill. Otherwise all K edges are read before the first
   of the K words is written; a publication made during that write cannot erase
   an already-issued peer-lane load.
3. The boundary loop probes every active lane with `hit`; a replacement's
   `start` immediately emits its first word before the loop visits the next lane.
   Only after these probes/starts does the next batch run. Its short final
   step-budget check can read edges without emitting them too.

The first shuffled fixture (`random.Random(0)`, m=256, mark=0) witnesses an
emission-order difference at zero-based event 5: the source emits row 80 in
segment 5, while the uniform model emits row 225 in segment 1. That pair's
relative order is reversed. This is a necessary warning for time-of-publication
claims, **not evidence that either row participates in a valid Phi certificate**.
No changed eligible-copy count has been demonstrated here.

### Bound on omitted control reads

For a valid single-cycle walk with A=16 anchors and at most K=4 lanes, extra
source-level edge reads beyond the m emitting reads are at most
`(2K + 1) A = 144`:

- `start`'s immediate successor probe occurs at most A times;
- each outer boundary iteration finishes at least one previously unfinished
  segment, so there are at most A such iterations;
- each contributes at most K `hit` probes and at most K reads from either its
  aborted batch **or** its final budget check. The latter alternatives cannot
  both occur in one `run` call (`hit || ...` short-circuits).

This bounds the number of omitted reads, not the number of changed cache
classifications: inserted reads and a changed emission order can alter reuse.
It also does not justify adding 144 hardware loads to a cost model. Optimisation
can retain values or remove redundant reads; this instrument deliberately makes
source reads observable and therefore changes the compiled program.

### Consequence for T115 and T113

The existing T115 counts remain counts for their declared logical schedule.
Before calling a replay source-faithful, use the executable control interpreter
here or instrument the actual intended skip loop. Record separate events for
edge issue, word completion/publication, probe and segment refill. Decide whether
a certificate available after another lane's edge issue only saves emission or
also prevents that load. Keep that issue/publication rule prospective.

A hardware handoff must use the compiled loop, actual addresses and physical
worker placement. Source-level checks alone cannot resolve out-of-order issue,
compiler transformations, cache state, misses or speed. The four cursors are
inside one worker; treating them as four separate private-L2 domains is wrong.
No production patch or performance verdict follows from this review.

## Reproduction

```sh
source "$HOME/.cargo/env"
RUSTUP_AUTO_INSTALL=0 python3 research/synthesis/open-edge-trace-review/check.py
```

The script reads the checkout's `lanes.rs`, verifies the exact instrumented
expression sites, compiles only a temporary copy, runs 128 deterministic valid
cycles, and writes `results.json`. Its temporary harness supplies one-byte words;
no long-word/slab-boundary claim is made. The output records the complete source
SHA-256 and compiler version; changing either creates a new comparison.

### Tag setup and teardown (review refinement 2)

The first two runs recorded explicit read-expression events during traversal;
`results-v2-read-phase.json` preserves the corrected second result. The final
instrument also records the 16 tag-setting and 16 tag-clearing read-modify-writes
separately. All 128 complete event traces still match, including these 4,096
mutation events. The 79,868 read-expression count and 144-extra-read bound
**exclude these tag mutations**; they are not additional emitted visits.

Tag setup touches anchor lines before any emitted visit. Thus a replay beginning
with an empty edge cache and no tag setup is a deliberately cold logical model,
not the literal initial cache state at entry to the shipped walk. Construction
has also just written the edges; its residual cache state needs a declared
initial-state rule or a measured trace. This review does not infer that state.
