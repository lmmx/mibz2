# Frozen bootstrap comparison — 8 December 2026

Claim: permutation-constructor-golf--rauzy-endpoint-bootstrap.

Reference: #2927, exact source 0ca2ebf958c25d2d22cdefc32ad289240b5e8157.
Closest operations: its row-sized initial readiness scan and repeated heap pushes;
#2897 right-to-left free sweeps and #2914 landing wake rule. #2926 changes waiter
storage, #2928 endpoint storage. Neither is composed here. All old STOPs remain.

Question: replace initialization work, preserving the subsequent exact g2 schedule.
Arm scan uses the preserved ascending row scan and note/push. Arm endpoints lists
live top ends, sorts when necessary after the fixed sweep, evaluates each once,
and constructs the paid heap in bulk. Free stacks and waiter insertion order must
match scan exactly. Compare zero-sweep and one fixed right-to-left row sweep,
with the *same sweep code* in both arms. No optimization of sweep execution,
readiness notification, endpoint storage or waiter storage belongs to this study.
One sweep visits every row descending and performs only currently free moves.

Contract: same nonempty column, arbitrary valid primary and lane count; exact
inverse-BWT bytes, periodic and multicycle cases; same invalid-input errors.
Bootstrap arms must additionally agree in complete issue trace, grammar, marker,
period and steps for the same sweep count. Geometry, consumer and wake rule stay
unchanged. Charge endpoint collection, sorting, heap construction, allocations,
sweep, run extraction, remaining scheduler, grammar and emission, including product
destruction. Acquisition/MTF and independent Plain oracle are reported separately.

Budget: 90 minutes implementation/repair, at most 15 CPU-minutes local tests and
screens. Exhaustive binary columns through 10 and ternary through 7, every primary,
lanes 1 and 8; deterministic guards. Timing: five alternating rounds on checked-in
text/runs/pattern; random and records are held-out guards. No input tuning. Report
per-family median paired sum(C+E) ratio. A supported local benefit requires all
five family medians <=0.95 and no per-family repeat ratio >1.05. Otherwise record
no established gain; control max/min >1.15 makes that family's timing inconclusive.
No repeated unchanged screen. Secondary sweep comparison cannot rescue a failed
zero-sweep verdict; report independently. Capacity must include transient bootstrap
vector at its peak, plus separate process peak RSS. VM diagnostic only; no i9 or
production claim, queue work, unsafe, root dependency or default changes.

Pre-data instrumentation clarification: bootstrap capacity traversal is enabled
only by the separate `memory` CLI argument (fifth argument overall). Paired timing
leaves it disabled in both arms, retaining the reference's existing terminal
capacity accounting. The memory run reports initial metadata plus the transient
endpoint and heap-vector storage together; separate-child VmHWM covers physical
peak across construction and emission. Its timing is not used for speed verdicts.
