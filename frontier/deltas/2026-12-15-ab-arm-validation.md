claim: ab-arm-validation
by: codex
outcome: partial
evidence: 6245adca3ec9, c5d05102e5d0, examples/ab.rs, bench/test_ab_validation.py

**What was asked:** Reject invalid A/B configurations before timing and require compiled-plan validation through CI and workstation admission.
**What I found:** The earlier 0.5.29 recalibration pin asked for oce and dp arms absent from the harness it built. The later recipe pin already carries its own correction and retains both attempts.
**What changed:** An initial preflight abort preceded the typed dispatcher and shared parser. Test runs the existing pipeline-levers recipe's complete untimed plan with its Release executable. Frontier queue-row admission checks the Test result at the recipe pin. Tests cover late unsupported arms, alternate builds, and retained scientific failure records.
**What's next:** Carry the same exact-pin result check into the common ready writer once the existing queued-workstation-signals hold permits touching that path.
**Caveats:** The admission check applies to recipes declaring a validate-bench entry. Previously registered pins and release evidence are unaffected.
**Incidents:** none
