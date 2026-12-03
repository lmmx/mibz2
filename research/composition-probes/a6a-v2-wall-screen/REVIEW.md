# Independent review of the sole A6a V2 physical screen

Review source: `bench/a6a-v2-screen` at
`3e4ebdb5ca2986dd9bdf6d0f2e825032e280ab49`, 3 December 2026.
The reviewed recipe is `bench-a6a-v2-screen`, owned by `a6a-v2-i9-screen`.
This reviewer changes no implementation, queue row, ready signal or decoder.

## Duplication disposition

The ordinary run acquired its expanded scope at 00:17:57 UTC. This investigation
acquired a separate programme hold at 00:18:06 UTC with an equivalent question
but a different mechanism name. The duplicate implementation is withdrawn,
disabled and preserved only at `79dfbb54f966e6177a35dd4c39546840e8f54fc9`
on `bench/a6a-v2-wall-screen`; no PR or workstation run exists for that draft.
Its local smoke stopped during baseline compilation, before parity/timing.
There is one forward physical experiment, the ordinary run above.

## Checks and scope

- Independently ran all seven screen tests and 26 release-preflight tests: pass.
- Exact source pair is candidate `6908d990ae94ec0648a7902d3aacd31633771e2e`
  / baseline `59065a5b73c5406e8c035a0e6b5136df929b39c8`. Root dependency graphs
  do not link the #2404 research-MTF repair. #2398 remains outside this work.
- Separate exact-source builds, pinned text generation, independent libbzip2
  size/SHA-256 at every cell, timed hash/length checks and decoded wall time are
  implemented. Requested counts and shipped dispatch are disclosed. All 20 cells
  and eight pairs are required, including all primary scaling cells and guards.
- A further text/12 candidate wall ratio 1.005 (constant paired fixture) correctly
  yields REGRESSES despite other primary wins. Missing cells and shared wrong
  hashes cannot create a transfer verdict. Guard and RSS policies are retained.
- The 20-minute process-group timeout and corrected stdout/stderr restoration
  preserve one incomplete bundle without an automatic rerun. Expected duration
  is 10–15 minutes, with 160 seconds of settling; source/input preparation and
  parity are part of the budget. Actual physical completion remains unknown.
- `ab` uses AB, BA, BA, AB rotation, not permanently strict alternation. The
  authoritative registration correctly names this balance.

## Required targeted correction, before data

At the reviewed head, `release_preflight.judge_runs` validates rows and paired
metrics but does not inspect the per-decode machine-condition fields. The screen
adds coverage and output checks, yet still inherits that omission. The existing
`--max-busy` measurement is before the timed child and cannot reject interference
that begins during decoding.

Reproduction from the exact checkout (`PYTHONPATH=bench python3`):

```python
import a6a_v2_screen as screen
from test_a6a_v2_screen import fixture
for field, value in (("others_busy", 19.0), ("steal_pct", 25.0),
                     ("throttled_ms", 900.0)):
    rows, refs = fixture()
    for row in rows:
        row[field] = value
    result = screen.judge(rows, refs)
    print(field, result["valid"], result["verdict"])
```

All three printed `True TRANSFERS`. Freeze a proportionate explicit contamination
rule prospectively, validate the available occupancy/steal/throttling facts
(including missing/nonfinite facts), and add counterexamples before readiness.
Retain affected rows; do not select a favorable subset or retry unchanged.
This is evidence validity, not a stricter speed target or a new statistical test.

No physical timing was collected by this review. It is not adoption approval,
and queued readiness remains owed by the ordinary run holder.

## Exact-head resolution

The sole screen's author corrected this before physical data at
`2297850eaae62a8b5f2dd4482576d7299d5b40c6` (PR #2417). The registration and judge
now require finite nonnegative `others_busy <= 1.5`, `steal_pct <= 1.0`, and
`throttled_ms == 0` on every physical row; missing/nonfinite/contaminated facts
make the whole screen VOID. Smoke is explicitly outside the target rules.

Independent recheck at this exact head: all ten screen tests pass. Repeated all
three original contamination counterexamples: each now VOID. Removing the entire
text/12 cell also yields VOID; a supported 0.5% text/12 harm remains REGRESSES.
The reused preflight code is unchanged since the 26-test passing review above.
The implementation's local smoke receipt is explicitly non-evidentiary; this
review did not independently rerun its costly builds or claim target timings.

**Method/code disposition: PROCEED with this one diagnostic recipe** once its
exact-head integration checks and ordinary queue ownership permit. There is no
remaining objection from this review. Freeze the actual green reviewed head as
the ready pin and retain the exact bundle readback continuation. This disposition
is not target transfer, production acceptance, an override of #2405 admission,
or permission to bypass another holder's queue reservation.

## Final recipe preservation check

Final reviewed recipe head: `df5608c24a6eae300f07c24b71a89df0f0918086`.
The intervening changes preserve prior attempts when either Python or the shell
wrapper rejects reuse. Review of `dadb52d0` identified that the wrapper's EXIT
trap could still copy a new console into an existing attempt; the final wrapper
refuses existing output before logger/trap setup and reserves its single timestamp
console with noclobber. The regression test executes the extracted real shell
with a fixed date and confirms old outcome/console preservation and no new bundle.

Independently ran all 12 final screen tests: pass. The exact diff from the prior
review changes only output acquisition/preservation and its tests, without moving
source pins, workloads, timing, validity limits or decision rules. **PROCEED applies
to `df5608c24a6eae300f07c24b71a89df0f0918086`** subject to green exact-head checks
and ordinary queue ownership; physical evidence and its readback remain pending.
