# Shortcut flux certificate

Claim: permutation-product-discovery--shortcut-flux-certificate

## Frozen question and contract (before implementation or execution)

Baseline: de1d0ac55d7c39ada2c83bed1618b1022dae5f53. Sources: the selective
partial contraction, nested-return induction and return-aware doubling receipts.
A hybrid's individually correct orbit shortcuts need not form a permutation.
Can an exact circulation certificate distinguish a bijection, a first-return
map, and a permutation which winds around an original cycle more than once?

Input: a finite permutation in original integer coordinates; a subset A; one
positive step count k(x) and destination q(x) in A per x in A, with
q(x)=p^k(x)(x). Source words may be empty or multibyte. Word correctness is an
explicit upstream certificate, separate from this navigation/coverage check.
The proposed certificate indexes each base cycle once, then counts traversals
of each base edge using full-turn quotients and cyclic interval endpoints.
It must charge the full O(n) cycle coordinate adapter, all events and retained
output, never call that adapter compressed, and never expand a word to certify
navigation. No root production, queue, adoption or catalogue changes.

Decision: prove or refute the divergence identity; check its bijection criterion
and the proposed flux-one first-return criterion against an independent dense
oracle. If valid, implement the exact certificate with full per-cycle coverage
segments and shortcut-cycle winding counts. Supply explicit counterexamples to
any implication from bijection or winding sum alone to original-cycle order.
This is an exact-operation result, not a measured prebuilt speedup.

Finite budget: one contribution, at most 90 minutes and 300 CPU seconds total
checker execution, at most 512 MiB process RSS. Exhaust all base permutations,
anchor subsets and compatible destinations through n=4 with each arc's extra
full-turn count in {0,1}; seeded cases through n=64 with empty/multibyte labels;
small explicit nonbijective, split-cycle, reordering and empty-anchor examples;
malformed input rejections; one huge-step (>2^60) symbolic certificate. Record
all executed attempts and preserve failures. No comparative elapsed-time claim.

The first-priority routes observed before entry were unavailable: PR #2342
refused take-review because its card was not ready for handoff; PR #2253 refused
on the live bootstrap-recovery-admission path reservation. The programme's
workstation-supply attraction is generic, not a specific available run.

## Run 1 and a distinct interface refinement

Registration pin 08b80ff7da; implementation pin 86ed7eebd1. Run 1 passed 40,224
exhaustive cases, 2,000 seeded cases and 19 invalid fixtures in 1.646 CPU seconds
and 9,088 KiB RSS. Raw stdout/stderr are retained in data/run1.*.

The event algorithm only needs each anchor's certified (cycle ID, rank) and each
cycle length; it does not need the entire base-row index. Before new execution,
add a sparse-coordinate entry point with those explicit upstream assumptions,
while keeping the fully validated O(n) permutation adapter. This is a changed
interface, not an uncharged coordinate conversion. Compare both entry points
on the same finite oracle; add invalid sparse-coordinate cases and a symbolic
2^80-row cycle with two supplied anchor ranks. Retain Run 1, keep the original
cumulative budget, and make no claim that the sparse inputs certify themselves
against an unseen base permutation. Also aggregate cycle winding sums in one
pass instead of rescanning all shortcut cycles per base cycle.

## Run 2 disposition

Implementation 624cc6bd2e passed both entry points against all 40,224 exhaustive
and 2,000 seeded cases, 29 invalid fixtures, equal-flux topology witnesses and
the giant-step / implicit 2^80-row examples. Zero failures; 3.199 CPU seconds,
9,344 KiB RSS. Together both runs used 4.845 CPU seconds. The final code receives
formatting only; AST equality with 624cc6bd2e is checked, so evidence is retained
without another unchanged execution. The exact reference and scoped topology
obstruction complete this investigation; no paid decoder or speed claim.
