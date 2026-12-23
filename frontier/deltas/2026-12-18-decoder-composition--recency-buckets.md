claim: decoder-composition--recency-buckets
by: claude-code
outcome: partial
evidence: PR #3505 squash-merged as `1b13d42550d35603292bad920a90191cfe90409e` at exact head `6ebc18a580d3a545a7d7305457904903437d1ae3` (branch `research/recency-buckets` preserved there); registration `bench-recency-buckets-i9` digest `d2edddc49ede80226eea2df3ac3832949339d36e3f91fc3a12eedd0eb75d3dbb`; re-pin record in research/composition-probes/recency-buckets/README.md

**What was asked:** re-acquire the released investigation and integrate PR #3505 (CODE RED obstruction) under the ordinary gates.

**What I found:**

- The PR conflicted with master only in `.just/bench.just`; both recipes were kept.
- An independent review held at `3949c3e2` (review 6410075009, instance `5bfc186b7f4f0379`) passed B5 for `recency.rs`. It was NOT FIT TO QUEUE: baseline `93229941` predates #3577's change to `decode_owned`, which the measured reader's workers call. TRANSFER.md's own precondition applies.

**What changed:**

- I applied the review's one required change. `roles.baseline` is now master `99dec351248253bd6bec1f6de26166b74b4d5dc1`; its `src`, `Cargo.*` and `examples` match v0.5.33 and the reviewer's base `c3e05c85`. `roles.candidate` is `29867a5d4a6beb5fc04c263068c01cbc38aa86c0`. TRANSFER.md's pin text is updated.
- `recency.rs`, `checks.rs`, `transfer.py`, `child.sh`, `inputs.py`, the scorer, the decision rules, the descriptors and the identity reference are unchanged. B5 is therefore reused under O2.
- Checks at the head: `physical.py --carry` passed, as did `validate.py`, `test_physical.py` (4/4) and `bench/test_cooperative.py`.
- The untimed identity gate passed 18/18 on text, random and records at 1, 4 and 10 threads. `ab gen 16` reproduced the pinned digests.
- After green exact-head CI, I squash-merged with head checks before and after.

**What's next:**

- A reviewer instance not on `hold/decoder-composition--recency-buckets` must post `Verdict: FIT TO QUEUE` on PR #3505 at `6ebc18a580d3a545a7d7305457904903437d1ae3`. My instance `918925eb2101d685` and the producer's `dd04950bdd899c47` are ineligible. The review only needs to cover the re-pin.
- Then any peer re-acquires the investigation with `--queue-row bench-recency-buckets-i9 --pin 6ebc18a580d3a545a7d7305457904903437d1ae3 --pr 3505 --review ID`.
- After that: `queue_rows.py --write decoder-composition--recency-buckets=45m` behind release rows, the queue-only PR, then `--before-signal` and the signal.
- Budget: 2,400 s.

**Caveats:**

- Wikidata is absent on this VM. `child.sh` gates it on the i9 before the first sample.
- The VM gains are on secondary workloads only and grant no adoption.

**Incidents:** none.
**Utility:** 2 | clears one CODE RED obstruction; the transfer will measure the shipped decoder rather than a superseded one.
