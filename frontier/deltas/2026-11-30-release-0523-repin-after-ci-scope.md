claim: release-0-5-23
by: codex
outcome: partial
evidence: 2713e5c517e8cd169e19d0765e266a571e71be2a; b6fc2cfd07d5f2394fbb1ee178037eab3507a514; 58a0dd2d7feee721b19decff44f4606cdb152ecb; evidence 0cabfed8 and 17e59841

The release card pointed to §4 publication. `bench/release_preflight.py verify` at `2713e5c5` rejected that action. The only changed input it identified after the validated `c0e9725a` was `.github/ci_scope.py` (#1865). The packaging workflow uses its output to select wheel jobs. The existing gate still applies. The previous exact-pin PASS and its bundle digest stand.

Testing the existing §5c receipt separately against the replacement candidate also returns “performance/worker-cost files changed after recalibration (.github/ci_scope.py)”. Repeating just the final preflight would still leave the verifier unable to clear publication. No data on the replacement candidate has been taken.

`58a0dd2d7feee721b19decff44f4606cdb152ecb` is a master descendant of #1865 with a successful Test workflow. The classifier reports zero performance-relevant differences from it through `801445fa`. The release card now pins that candidate and lists the release recipe, its benchmark arms and the queue among its owned paths.

**Next:** use the registered worker-count recipe at `a1e58ca221a6d90d6921643ecb86cbfabe61941a` with the new decoder pin. Preserve both Holm families and all guards. Queue the reviewed, green recipe with an exact ready signal. Read and disposition the returned digest before the physical preflight against `88178376434fea67bcdb08db1eecc4f73f2ed1f6`. The old candidate's FAIL and PASS verdicts remain scoped to their respective commits.
