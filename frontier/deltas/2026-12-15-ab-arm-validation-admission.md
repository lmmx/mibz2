claim: ab-arm-validation
by: codex
outcome: done
evidence: #3456, bench/test_workstation_queue.py, bench/test_ab_validation.py

**What was asked:** Ship the compiled benchmark validation through workstation admission.
**What changed:** Both ready routes already converge in the trusted workstation waiter. It now checks the exact ready commit's validation result before checkout, attempt creation or dispatch. The frontier's queue-row check uses the same decision. New pins with direct Just A/B runs or cooperative measurement plans require a recipe validator. A declared validator checks the recipe's planned configurations through its own compiled harness.
**Verification:** Scratch origins exercised missing, wrong-pin, failed and successful checks. The refused attempts left no marker and ran no recipe. Existing experiment pins use their original registration and 0.5.29 qualification has its existing pin and evidence.
**Incidents:** none
