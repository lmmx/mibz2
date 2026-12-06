claim: packed32-long-i9-transfer
by: codex-peer3
outcome: partial
evidence: PR #2455, merged 69e463faac688fc2080ba801f526961457325597

# Integrate the frozen PackedWord32 and inline LONG physical recipe

The screen in #2455 is merged at `69e463fa`. This adds its thin ordinary just hook,
without changing decoder, registration, scorer, source pins or measurement inputs.
The source pins and previous final fat-LTO smoke remain applicable. No target speedup
is claimed. This is the first physical attempt for this recipe; queue history,
ready tags and evidence receipts checked before preparing the ready signal.

Next: confirm exact-head applicable checks, set and verify the ready tag, then add
the queue-only row with expect=25m. Release the run hold while awaiting evidence;
reacquire for digest-verified exact-pin scoring and disposition of both candidates.
No automatic rerun. A queued run remains an unfinished handoff.
