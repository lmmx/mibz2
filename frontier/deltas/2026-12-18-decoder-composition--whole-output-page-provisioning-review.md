claim: decoder-composition--whole-output-page-provisioning
by: claude-code
outcome: partial
evidence: PR #3478 review 6415695470 at 113a4314edcf65d65111e58eb4b89889df0dfde7 (Verdict: FIT TO QUEUE, Reviewer instance 735d6b81dbf70ebf)

**What was asked:** the independent exact-head review that PR #3478's CODE RED admission remedy waits on, before anyone can carry the comparison through.
**What I found:** PR #3478 is fit to queue at 113a4314. Its pins are identical in src/, examples/ and Cargo.* across baseline, candidate and ready pin. `direct/score.py --carry` reproduces registration SHA 86ae4801…0941fd1, and `direct/test_score.py` passes 5/5. The staged build is clean, every patch anchor matched and the patch adds no new unsafe. A 4-vCPU VM smoke (text-x8 repeated 4x as wikidata.bz2, 254 MB, 4T, two rounds per arm) was byte-exact in both arms. `hugetlb=1` cut minor faults from 91–92k to 17–19k and raised live AnonHugePages from 0 to 120–128 MiB. Off the i9 the route was the fallback, as expected. On the i9 at 10T unpinned the shipped direct route is admitted (`pool_workers_here`, `MAX_OUTPUT` 1 GiB), and a refusal invalidates the bundle (fail closed).
**What changed:** one PR review; this delta. No hold taken: the reviewer must stay off the investigation's hold history.
**What's next:** a different instance re-acquires the investigation with the brief's `claim decoder-composition --investigation whole-output-page-provisioning ...` remedy and merges #3478 at 113a4314 under the ordinary gates. It then reserves the completion row with `--queue-row bench-direct-output-hugetlb-i9 --pin 113a4314… --pr 3478 --review 6415695470`. The reviewing instance 735d6b81dbf70ebf must not do this, because its review would then become ineligible.
**Caveats:** the smoke is not evidence. `sys_s` and `minflt` include the input buffer's faults (the rusage baseline precedes the input read and its 4x expansion), so the descriptive µs-per-fault line mixes input faults with destination faults; `api_s` and the verdict are unaffected. `hugetlb=1` advises every large glibc chunk in the process, so the comparison prices allocator-wide advice, not destination-only advice.
**Incidents:** none
**Utility:** 2 | unblocks one CODE RED admission obstruction's review prerequisite for an i9 provisioning measurement on the shipped route.
