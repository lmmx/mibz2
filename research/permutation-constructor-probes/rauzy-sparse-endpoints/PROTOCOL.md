# Sparse endpoints: frozen comparison

2026-12-08, before candidate measurements. Investigation
`permutation-constructor-golf--rauzy-sparse-endpoints`.

Replace only the two dense row-indexed endpoint arrays of #2898 with a safe,
fixed-capacity open-address table, using backward-shift deletion. Keep the
scheduler and waiter representation unchanged. The source is #2898
`cf4f1e83b840c42bca090fcd63150dde575bfc9b`, with the independent live labelled
constructor at `de7f0debc9a076c0a39d8dd4890ffcba3c1428c7` used for grammar,
marked-row transport and actual byte emission. Its correctness is provisional;
compare every result with an independent stable-LF oracle. Closest prior:
#2898 uses two `(n+1)`-element u32 arrays and does not price storage alternatives.
The sparse candidate changes endpoint storage only. Packed waiters and the
labelled constructor are held independently and are not modified here.

Check every event (including coincidence row, participants, free/paid bit,
landing and tick), final grammar/marker state and exact output against dense.
Exhaust all binary columns through length 9 and every marker; include multicycle,
constant and periodic columns, random guards and invalid arguments. Run checked-in
text/pattern/runs and random/records corpora. No corpus fitting. Dense and sparse
use the same order of initial endpoints and all scheduler decisions. No unsafe.

Before timing, finish exactness. Then run 5 alternating dense/sparse C+E pairs
per real block (at most 20 blocks per corpus), lane width 8; charge discovery,
indexes, scheduler, grammar, marker and actual byte emission. Compare median
C+E and exact endpoint allocated capacity, and separate-process peak RSS.
A useful memory tradeoff requires at least 25% fewer endpoint bytes and no more
than 10% C+E slowdown on the pooled real cases. Otherwise record a scoped
negative result; do not equate a slower sparse hash with impossibility of sparse
geometry. Budget: one implementation and one distinct justified refinement,
90 minutes wall; no workstation run, production edit or package change.

Implementation note before timing: both compared backends seed the worklist by
ascending cumulative run ends, identical to the dense source's n-row scan order.
This removes an unnecessary full-domain lookup scan from both sides. The pinned
original source is retained in `src/baseline.rs` as a test-only consumer comparator.
Endpoint capacity is exact Vec backing storage, not RSS; terminal live capacity
is explicitly not peak (the initial producer name `peak_capacity` is incorrect).

## Refinement 2: capacity-routed endpoint backend (before its data)

The initial arm is frozen NO GAIN: data/summary.txt, pooled time 1.641601,
endpoint capacity 1.058090. It must not be rerun to change that outcome.
It saves endpoint memory only on the low-run-count pattern fixture; hash-table
slack exceeds dense storage on the other four corpus families. This justifies
one distinct capacity route within the original one-refinement budget: after the
already-paid run scan, choose Sparse if and only if
`8 * next_power_of_two(max(4, 2*r)) <= 3*(n+1)` per endpoint index, otherwise Dense.
That is exactly a 25% backing-storage reduction threshold; no observed timing,
corpus identity or decoded future information participates. Dispatch once around
construction, never per lookup. Dense and sparse generic kernels stay frozen.

Preserve initial results. Check exact grammar/bytes on the same cases, then use
separate data-v2, five alternating dense/auto pairs on the same 42 blocks and
separate-process RSS. The original pooled >=25% endpoint reduction and <=10% C+E
slowdown rule remains. This is a memory-throughput tradeoff on these fixtures,
not adoption or qualification on Wikidata (unavailable). No more variants in
this contribution; no target-machine spending.
