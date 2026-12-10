# Pre-commit strict range loop

Claim: decoder-composition--open-strict-phase-loop
Frozen 2026-12-10 before implementation or measurements. Base 58992a30071d5aa6b70c1efeaa6f23e150aa5a69, unchanged production Open. Rust 1.99.1, release fat LTO, one codegen unit, debug info 2 for attribution. No production, root build, or queue edit.

Implement a separate non-inlined Narrow nonspiral strict loop, admitting before the first cut only when a second distinct loser is strict and a whole-phase room certificate holds. Preserve the generic scalar branches and ordinary join exactly. Keep links in original order until a suffix splice; materialize before tie/reversal/full-turn handoff. Preserve rule births, handle IDs, widths, completion-before-room ordering, malformed behavior, and Wide/spiral fallbacks. No new unsafe Rust.

First comparison is scalar versus minimal range loop with ordinary joins. Only after its result, and if budget remains and evidence justifies it, separately compare prepared fixed-operand joins. The stopped tie rewrites (#2982/#2989) are not rerun. Source schedule: 09:04 phase journal, its newer curried-join reply, and merged #2988 real-trace census. The latter earns this paid prototype, not a speed claim.

Finite budget: 100 minutes wall for implementation, exactness, generated-work readback and handoff; one primary build/profile per baseline and minimal loop plus one correctness/code-generation repair when a concrete cause is found. At most one additional hoist build/profile, priced incrementally. Require full real 12-window byte/CRC parity, real Narrow and forced Wide/tight LF arrows and spelling, exhaustive Open tests and malformed/guard tests. Instrument an audit-only build to compare every join operand/result/rule fingerprint. Run the journal model checker. Preserve input, source, compiler, binary and raw profile pins.

Exploratory decision: minimal loop passes the generated-work screen only with fewer total constructor instructions and no increase in data writes, counting the separate strict-loop callee and caller together. Report reads and dynamic explicit stack references separately. Otherwise record scoped STOP and a concrete cause/next lever if available. No layout sweep. Timing, if recorded locally, is diagnostic only. Any paired i9 PRL comparison needs the normal independent B5/LF-arrow and frozen recipe gates before requesting a ready signal; this screen grants no adoption or queue authority.

## Minimal result and one repair (09:38 UTC)

Minimal scalar-join arm: Ir 706,206,580 versus 667,566,002 (+5.79%); Dr 129,894,943 versus 123,817,607; Dw 79,761,579 versus 85,217,494 (-6.40%). The scoped minimal arm fails its screen. Real byte/CRC parity passes; arrow/rule tests are still running. The compiler materializes six-register-save strict callees with 88-byte stack frames, while explicit stack reads rise from 64,430,288 to 69,667,472. These are observed total changes, not isolated causal attribution.

Use the one allowed code-generation repair to mirror the pre-commit direction gates instead of selecting a five-value runtime tuple and branching again inside it. Each side calls its static strict loop directly; admission conditions and loop are identical. The generic scalar branches remain unchanged. This tests a concrete avoidable entry-dispatch cost and retains every minimal result. No layout sweep or threshold tuning.

## Separate fixed-winner increment (09:42 UTC)

The minimal arm passes 52 Open tests, 2 guard-corpus tests, 14 malformed/decoder tests, all 431 real LF-arrow/spelling audits and exact join/rule fingerprint 2b6ebb0987026251. Price the one optional prepared-winner arm against that minimal arm (original entry gate, not the mirrored repair). Decode fixed handle/id/exact length once; lazily cache its short payload with an Option, retaining zero-byte literals. Same per-loser birth order, four-word encoding, top and tagged handle. Both full baseline comparison and incremental hoisted/minimal totals will be reported even on failure. No further variant or threshold sweep.
