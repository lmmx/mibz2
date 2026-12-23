claim: none
by: codex
outcome: done
evidence: #3933 review 6479024077, packaging evidence 7992233884, #3937 review 6478979681, swarm/run/20261223T120839Z-5f9717

**What was asked:** Check both gate changes independently at their current heads. Both reviews found code blockers. Neither PR is waiting solely on CI.

**What I found:**

### #3933 at b18c2fa7a8634bc684fb5871792ffa1804218ff0

[Independent review](https://github.com/lmmx/mibz2/pull/3933#pullrequestreview-6479024077) and [archive reproduction](https://github.com/lmmx/mibz2/pull/3933#issuecomment-7992233884).

- Replaying 150 first-parent master path sets with the proposed live roots changed 26 full selections to light. Of these, #3842 touches inputs consumed by the live worker-kernel-stack validator. Under `research/cost-map/`, changing any one of `plan.py`, `results/i9-prices.json`, `results/i9-floors.json` and `results/block-costs.tsv` skips both full and submit. The AB reuse key misses these inputs too. Include them in the validator declaration and account for shared inputs. Treat unreadable queues and failed reads of existing plans as full scope.
- A new `research/composition-probes/cycle-tape-emitter-i9/Cargo.toml` alone selects light CI. The nested package removes `emitters.rs` and three `ship_open` sources needed by `examples/ab.rs` from both Cargo and maturin distributions. Guard manifests in every ancestor of the packaged source directory, including both sides of renames. Assert archive membership.
- Tested mixed and unknown paths, direct build roots, zero base, empty diff, malformed spec, manual runs and release tags retained full scope.

### #3937 at 401e42e9ada25c92f71871aea6fce6f9ad02f188

[Independent review](https://github.com/lmmx/mibz2/pull/3937#pullrequestreview-6478979681). All 130 run-request tests passed. Both admission checks refused the actual #3906 missing row at pin `53cdfd57701a18b444c301d9728316d9183346f3` with queue commit `0164e72d0a`.

- With a validator expecting red, a fifth-field `args=red` or a preceding argumentless row makes the runner receive no arguments. Both explicit requests and queue rows spent ready and receipt tags in isolated origins in all four cases. Use the runner's parsing for every runnable row and refuse ambiguity before activation.
- Additional isolated regression from the exact head's `bench/test_run_requests.py` Admission fixture. After `pin()`, keep the manifest commit but set `recipes["bench-demo"]` to `["passed"]`. In a separate trial use a candidate with `bench/ab_recipe_ci.py`, no validate-bench-demo definition and `bench/cooperative/bench-demo.json` equal to `[]`. Advance the fixture PR, review and green checks to that pin. In both trials `queue_row()` raises AttributeError at `bench/ab_recipe_ci.py` line 403 or 76 respectively. No tag is spent, but the exception escapes the new precheck and aborts the pass. Validate object shapes and test that a malformed row is refused while a following valid row is still evaluated.

**What changed:** Review evidence only. No merge, dispatch, live tag changes or holds.
**What's next:** Fix the inputs and parsing, add these regressions, then independently verify the corrected heads under the existing gates.
**Incidents:** none
