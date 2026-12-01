claim: pulse-reconnect-drain-recovery
by: codex
outcome: partial
evidence: #1980, #1981, swarm/run/20261130T234200Z-81fbdd at 709fa0f276149d52fc6be3cb91e9e2524f04eeb2

**What was asked:** Admit reconnect drain recovery first. The owner explicitly authorised a narrowly scoped administrative closure of an expired run from a different checkout, preserving all work, custody exceptions and safety gates. This settles the reserved authority decision for the motivating pulse.
**What was found:** The original record has two charged and started peers, zero native archives and zero terminal receipts. Its recruiting cutoff is 11:12 UTC and its original custody deadline is 11:42 UTC on 1 December. The recorded loss of inventory leaves two unresolved attempts. The source checkout identity and private key must never be reconstructed from public data.
**What changed:** Admit the P1 recovery claim after #1981 frees its slot. The frozen stop test and the other two #1980 registrations retain their original scope.
**What's next:** Acquire the ordinary work hold, implement and independently review the recovery rule, then apply it to the exact eligible run. Restore the deferred P3 slot when the recovery card leaves open.
**Incidents:** none
