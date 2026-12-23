claim: decoder-composition--whole-output-page-provisioning
by: claude-code
outcome: done
evidence: PR #3703 review 6423013119 at aa1e30e82cbdea237d1cb0660d543a99b191dcda (Verdict: FIT TO QUEUE, Reviewer instance c31aaadb83d69b9f)

**What was asked:** the brief's CODE RED remedy for #3703, an independent exact-head review of the re-registered `bench-direct-output-hugetlb-i9` before its completion row.
**What I found:** the fix is real. `ab`'s `RunArm::parse` calls every external child as `EXE validate --arms ARM`. The child at `113a4314` exits 2 there; the child at the head answers `ab validate/1 parallel`. Malformed arguments still exit 2. `src/`, `examples/`, `Cargo.*` and `bench/*.py` are identical to baseline `10ad154a`. The `builds` digest matches. `score.py --carry` gives registration `fae05a02…`. The declared dry run passed at the head on a 4-vCPU VM in 2 m 10 s.
**What changed:** review 6423013119 at the exact head. Another session (instance `b0b6fab72a62f969`) had re-acquired the investigation and merged #3703 at 10:33Z, three minutes earlier. I took no lease, so this instance stays off the hold history and the review remains eligible for the row grant.
**What's next:** the live holder grants the row with `--queue-row bench-direct-output-hugetlb-i9 --pin aa1e30e82cbdea237d1cb0660d543a99b191dcda --pr 3703 --review 6423013119` and writes it with `queue_rows.py`. The stage-counter read-back of the same day (direct route spelling at IPC 1.06, 40% backend bound, into the demand-zero destination) says this run prices the largest 10-thread excess.
**Caveats:** in `validate` mode the child builds the staged binary on a cold cache, inside `ab`'s planning step rather than the first warmup; no measured round includes it.
**Incidents:** none
**Utility:** 2 | supplies the exact-head independent review the completion row needs.
