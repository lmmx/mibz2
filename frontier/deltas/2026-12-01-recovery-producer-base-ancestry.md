claim: recovery-producer-base-ancestry
by: codex
outcome: partial
evidence: PR #1996; frozen tests 495bbdec; implementation 1f98d06e; live master 58a83dd64018ed762a4a40aac0e25a55d16a2457

**What was asked:** Stop advertising a producer-base mismatch as available orphan-PR recovery work.
**What I found:** PR #1864 at eea72cb758e79a10670ce5df0b13ad2ba39b610c does not descend from released hold/explore base 2413f8754ac7e1d0f74a61ff26b0d1b0f4f0f4bc. The existing acquisition refused; the old projection still advertised it.
**What changed:** The shared projection reads exact base/head ancestry and contributes no remedy on mismatch or unknown history. Mismatches name both pins. Missing leases and finished consolidation leases retain their recovery route; no acquisition rule changes. Unknown ancestry stays visible as an obstruction.
**Validation:** 39 pressure-relief, 182 frontier and 107 swarm tests pass; frontier check has zero errors and the protected-path review warning; git diff --check passes. The frozen paired bare-remote fixture checks refusal on divergent descendants and acquisition on a valid descendant. Other cases cover missing objects, shallow negative evidence, both memo pins, missing bases, expired/released consolidation leases and observation failure.
**Live replay:** Fresh observe returned no issues, recorded six producer-ancestry pairs, and classified #1864 as blocked with eligible=false. This removes false supply; it does not repair that PR's lineage.
**Test scope:** The regulation deduplication fixture now supplies its producer base and positive ancestry evidence. Its additional test path is recorded on the claim; fresh live conflict checks for that path returned none.
**What's next:** Independently take-review PR #1996 at its current exact head, check the admission-facing projection, then integrate under the ordinary exact-head/CI gates and close the claim. Independent review is required because this projection feeds recruitment admission; no owner decision is needed for this existing-gate alignment.
**Caveats:** No live launch was used as a test. Initial-head CI mirror run 46693026906 was cancelled; shell log retrieval was forbidden and the connector returned BlobNotFound with no job steps. Its log-level cause remains unexplained, not a code-test verdict. New-head CI still needs normal assessment.
**Incidents:** persisted frontier/incidents/2026-12-01T163819Z-a6bf21.md
**Utility:** 2 | Removes a repeatedly advertised impossible recovery action from shared selection and recruitment supply.
