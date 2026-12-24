# Check: cylinder-copies (STOP claim) -- FINAL: STOP CONFIRMED (with one correction to the stated obstruction)

Checker: independent adversarial check, build-free. Inputs: rounds/R1/cylinder-copies.md + scripts, BRIEF.md,
map/prices.md. Own scripts/outputs: rounds/R1/checks/cylinder-copies-check/{exec.py,exec_s12.txt,nb.py,nb_s12.txt}.

## What was verified
- Budget: Links -> Output replaced 98.66, bar 8.05, budget 90.61 (map/prices.md s2 line 48). Prices HOP 1.433,
  SROW 1.729 (prices.md s7 copies()), memcpy 1.02, 0.017/B, 3.65 miss, 0.214 seq, 0.2815 SIMD as in sens.py.
- Arithmetic re-done by hand: fixed k=2 D ceiling = 3,933,168 x (2 x 3.162 - 2.453) - 63.1 MB x 0.017 = 14.15 ms (file
  14.15); ANY_t2_k1 ceiling = 10.95M x 3.162 - 0.918M x 2.453 - 102.6 MB x 0.017 = 30.63 (file 30.63). Lane-safe
  fixed-k ceiling 6.79 < 8.05 is decisive (all other charges free). Lean law is generic in f (sound for exactness).
- Exactness: no objection (copy + translation resume reproduces k chase steps for any links; seams/CRC unchanged).

## Changed premise tried 1: execution-ordered sources (escapes C1?)
The file treats C1 (tour-time-ordered cross-lane sources) as unavailable. Copy commands can instead be resolved after
the chase in EXECUTION order (sources executed earlier by any interleaved lane). S12, 12 lanes = 8 consecutive anchor
segments each, static round-robin (exec.py):
  ANY_k1 0.4066 visits/m, EXEC_k1 0.4065; ANY_k4 0.3507, EXEC_k4 0.3507 (same-lane-only 0.281 / 0.242).
=> The C1 COUNT is recoverable without tour-time order; C1 is not the binding obstruction. (Spell-time resolution in
execution order breaks Open's per-page spelling order; not priced, it can only cost more.)

## Changed premise tried 2: what source set is actually implementable (decisive)
ANY counts every earlier visit -- including COPIED rows and any member of the cylinder -- as a source. A copied row is
never touched (that is the saving), so it cannot be registered; a decoder sees only the D-neighbours x-1, x+1 in the
link line it loaded, and a source's log only lists its chased run. Faithful sequential greedy (nb.py, theta 2, k0 1,
S12): copies 35,091, copied visits 0.2669 m (vs ANY 0.4066), bytes 0.3144 n, chased 0.7331 m.
Scaled to C233 (x18.58) and priced with sens.py's own formulas:
  ceiling 19.70 ms; other std 15.73 -> room -4.08 ms; other cheapest 11.86 -> room -0.21 ms
  -- BOTH before any registration cost (log store + link-word overwrite >= 0.214 ns/chased visit = -4.2 ms more).
So the implementable adaptive form fails at zero registration even under the cheapest accounting.

## Minor corrections (do not change the verdict)
- Registration floor can be 2 x 0.214 (offset folded into the per-lane log entry), not 3 x 0.214; under C1/EXEC with
  ANY counts this would put ANY_t2_k4 at ~8.2 ms (at the bar) -- but ANY counts are not implementable (above).
- The stated reopen condition ("lane scheme giving tour-time order") should read: a source-discovery mechanism that
  finds sources among non-neighbour cylinder members and copied rows without touching them, at < ~0.3 ns/visit.

## Verdict
STOP is sound. Decisive counts correct; fixed-k bound rigorous (free-everything lane-safe ceiling < bar). Adaptive
bound is rigorous once the source set is restricted to what a decoder can see; the file's C1 diagnosis is
misattributed (exec order recovers ANY), but the real obstruction (source discovery/registration of copied and
non-adjacent rows) is stronger than the file's.
