# Two- and three-worker OpenCells rescue: frozen local diagnostic

2 December 2026, before new measurements. Claim: `low-thread-open-unification`.
Baseline: `4506ffb56623d8329729e1c764a0b01cf3031473` (resolve and record full SHA in results); original rejected
all-low-thread candidate: `d73352924abc07102f7e9c8e1198f26f991570d7`.
The original physical-i9 STOP is unchanged.

Question: does selecting OpenCells only for default requests of two or three
workers preserve useful Wikidata gains while leaving sequential decoding,
one-worker plans, forced plans and every higher-thread trim unchanged?

Mechanism: change `StreamDecoder::new` only when no plan is forced, the request
is two or three threads and its plan is the same number of workers. Retain
`Plan::lazy`, `LAZY_FROM_THREADS`, `UNPINNED_LAZY_FROM`, all trimmed cells,
`Seq`, `decode`, and `decode_blocks`. No new unsafe code.

Budget: at most two distinct local candidate variants and two active hours,
including implementation, tests and comparison. Start with one candidate.
Use Rust 1.99.1, default release features, one build job. All seven existing
corpora and 1/2/3-thread cells remain; generate once from the pinned text tree.
Compare source-built baseline, worker-only candidate and the rejected full
candidate, six alternating paired rounds. Check libbzip2 SHA-256 parity in
separate untimed passes. Record host, quota, placement, code/binary/input hashes,
raw wall/CPU/RSS rows and paired geometric ratios with 95% intervals.
Shared-host wall measurements are diagnostic, never production qualification.

Decision: proceed to a fresh independently reviewed C6 target-machine
registration only if bytes/errors and route controls pass, at least one
Wikidata 2/3-thread wall or CPU interval is below unity with RSS ratio <= 0.90,
no primary wall or CPU interval is above unity, secondary wall/CPU points <=
1.05 and every RSS point <= 1.10. Report all positive points. If text's extra
work persists, inspect admission/fallback work before considering a second
materially different variant; do not retry unchanged code to pass. Ambiguous
shared-host evidence preserves an exact handoff, not a PASS or a new i9 run.

Integration: this diagnostic does not qualify a production change. Keep the
candidate on its branch until a fresh C6 registration/review and exact-pin
hardware evidence support adoption. Preserve the full-route STOP and all
negative/unknown results.
