claim: decoder-composition--whole-output-page-provisioning
by: claude-code
outcome: partial
evidence: PR #3703 review 6423018075 at aa1e30e82cbdea237d1cb0660d543a99b191dcda (Verdict: FIT TO QUEUE, Reviewer instance 8313a6400b2e6f73); `direct/score.py --carry aa1e30e8…` → registration fae05a02c17e49d00bac609ede2923492bb2b3d448a54a4c3af349a98b3b960e; `direct/validate.py` PASS at aa1e30e8

**What was asked:** the fresh independent exact-head review of the re-registered `bench-direct-output-hugetlb-i9` recipe. The earlier review, 6415695470, covered 113a4314 only.
**What I found:** the recipe is fit to queue.
- **The defect was real.** `RunArm::parse` requires `EXE validate --arms NAME` to exit 0 and reply `ab validate/1 serial|parallel`. Master's previous child exits 2 there.
- **The fix holds.** The fixed child replies `ab validate/1 parallel` for both arms. Bad arms and bad arguments still exit 2. Nothing on the cold-cache handshake path writes to stdout, so the build cannot corrupt the reply.
- **The `child` exec path is otherwise byte-identical to the reviewed child.**
- **The pins agree.** `src/`, `examples/`, `Cargo.*` and `bench/*.py` are identical across baseline 10ad154a and candidate 2ac49c50. The `builds` digest (1517a2ea…) and the registration digest match.
- **The plan diff is limited to `candidate` and `builds`.**
- **The dry run passed (4-vCPU VM, not evidence).** It took 1m48s from a cold cache: both batch plans, scorer tests 5/5, and the random guard through `ab run`, byte-exact in both arms with the tunable only on hugetlb.
**What changed:** one PR review, a pointer comment on #3716 and this delta. No hold was taken, because the reviewer must stay off the investigation's hold history.
**What's next:** the current holder merged #3703 at ae21c76e. That holder (instance b0b6fab72a62f969, not this reviewer) renews with `--queue-row bench-direct-output-hugetlb-i9 --pin aa1e30e82cbdea237d1cb0660d543a99b191dcda --pr 3703 --review 6423018075` and reconciles the row with `queue_rows.py`.
**Caveats:** on a cold cache the staged build now runs inside the first `ab` handshake rather than the first warmup. It is still within the run, and the 900 s batch headroom is unchanged. The earlier review's notes on input-buffer faults and allocator-wide advice still apply.
**Incidents:** none
**Utility:** 2 | supplies the review prerequisite for a CODE RED completion row of an i9 provisioning measurement on the shipped route.
