# Missing throttling time can masquerade as measured zero

The current `ab` collector returns `Some((count, 0))` when `nr_throttled`
exists but the time field is absent, malformed or overflows. This is separate
from #2437's observed **null** values: that archive remains **VOID**, and its
missing raw `cpu.stat` prevents attribution to a particular read/parser failure.

`reproduce.py` compiles the exact `throttled()` body from `examples/ab.rs`,
redirecting only filesystem reads into temporary fixtures. Its SHA-256 is
`ad8767c7f87f21de302c666a4c71763f27f2ca440fa35f466f3f0d840668ce83`,
identical at master `6b4bcdfa` and the A6a candidate `6908d990`.
The ten cases and Rust 1.90.0 toolchain are retained in `collector-results.json`.

Four fixtures expose false zero: missing v2 time, malformed v2 time, overflowing
v2 time, and missing v1 time. Replacing `t.unwrap_or(0)` with `t?` rejects all
four while preserving complete v1 nanosecond conversion, v2 microseconds and
actual measured zero. Missing count, missing file and an alternate mount point
remain unavailable. The last case demonstrates the collector's fixed mount
assumption; it does not establish that the physical host used another mount.

## Consequences for future physical screens

The existing effective-quota reader already does the hard distinction correctly:
`facts::cpu_quota` resolves membership/mounts and walks every readable ancestor,
distinguishing unlimited, limited and unknown. `ab env --facts/1` records the
hierarchy and levels. The older `ab env` scalar `cpu_quota:null` is weaker and
must not be used as an interchangeable proof in a new contract.

An unlimited effective CPU bandwidth quota is not a measurement of throttling
elapsed time. It also says nothing about thermal or frequency throttling. A
prospective screen may explicitly choose quota eligibility with unavailable
bandwidth counters, but it must freeze and independently review that different
rule before new data. It must keep known nonzero counters, occupancy, steal,
clock, parity and memory gates. That choice cannot repair an old finite-zero
registration or authorize a rerun.

`preflight.py` is an executable prospective guard for the **existing finite-zero
contract**: require structured effective unlimited quota, declared counter
availability and both finite-zero counters from an untimed validation row. It
rejects missing, unknown, legacy or contradictory evidence. It is a research
prototype, not automatically installed in any recipe; callers still authenticate
collector/input pins and enforce the other machine/run constraints. Apply the
strict collector fix before relying on its availability bit or numeric output.

The authenticated #2437 archive's saved environment reports unavailable
throttling before the timed batch. `archive-receipt.json` verifies its digest,
records 320/320 null time values and preserves VOID. Replaying only the field
shapes through the prospective guard rejects the host before a timed batch;
this is no reclassification of those measured rows. Six tests cover complete
zero, unavailable counters, nonfinite/nonzero/boolean values, absent rows,
unknown or legacy quota and incomplete hierarchy evidence.

## Smallest production dependency

Admit `ab-throttle-counter-completeness` through the ordinary claim mechanism:
extract or directly tighten the existing parser so **both** fields must parse,
with Rust regressions for the four counterexamples and unchanged v1/v2 units.
This changes benchmark observation only, not decoding or frozen scorers. There
is no reason to incur a new physical run for this deterministic parser repair.
Subsequent recipe authors can adopt the preflight under their existing ownership
and independently reviewed prospective registration; no blanket scorer changes.

The ten-case compiled probe and six preflight tests pass. No queue, source
recipe, historical result, decoder default, physical run or spending changed.

Reproduce:

```sh
python3 research/explorations/prospective-throttle-evidence/reproduce.py
python3 -m unittest discover -s research/explorations/prospective-throttle-evidence
```
