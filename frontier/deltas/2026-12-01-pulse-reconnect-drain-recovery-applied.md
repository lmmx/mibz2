claim: pulse-reconnect-drain-recovery
by: codex
outcome: done
evidence: #1980, #1982, #1987, reviewed head 27d31266a571e25d7006b604cf4c1068fa738690, merge cee4e8fc980c5f102cc584d1aefddbdff49a9b3b, run 3492b562daa8192a851fe7295b217f7b58566086

**What was asked:** Apply the reviewed cross-checkout administrative closure to expired pulse 20261130T234200Z-81fbdd and verify operational relief.
**What changed:** At 11:42:15 UTC on 1 December, after the original 11:42:00 custody deadline, the integrated controller stopped the pulse. The run CAS appended exactly one child of the granted revision 709fa0f276149d52fc6be3cb91e9e2524f04eeb2. The grant was read from master 256b7ecfb87139ed47ad8c0e87506f034faa216a.
**Operational readback:** Zero unfinished recruiters. The existing registry at 91a74693da8c8e27e0b790b9c7df4844d48d1e51 retains a historical pointer to the stopped run until a later authorised start prunes it. A duplicate close returned 3492b562 without a second write. Across the operation, only the target run ref changed on origin.
**Custody:** Two charged attempts, two recorded starts, zero native archives, zero verified terminal retirements. Attempts 1 and 2 remain unresolved. Both original deadlines, all budget and count fields, both peer bindings and the generation ledger match the pre-closure record. The two legacy unarchived and blocked counts were retained. Native headroom remains unknown. A read-only admission predicate check still refused unresolved custody and unknown capacity.
**Review and tests:** Independent admission and implementation reservations were released on origin. The independent implementation reviewer replayed the original nine commits against a local bare remote. All 393 frontier-family tests passed locally. The unrelated moonshot lockfile failure reproduced on master and the release subsequently updated its lock in #1990.
**What's next:** Future recruitment needs its own owner command, qualified lifecycle, verified independent custody and fresh measured capacity. The exceptions remain in the run ledger. There was no successor launch.
**Incidents:** none
