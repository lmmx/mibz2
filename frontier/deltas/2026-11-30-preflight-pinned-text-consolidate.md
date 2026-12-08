claim: preflight-pinned-text
by: codex
outcome: done
evidence: d82e1a34 release-preflight/20261130T141350Z.tar.gz; 0cabfed8 release-preflight/20261130T183121Z.tar.gz; bench/release_preflight.py; tests/common/mod.rs

**What was asked:** Determine whether the release preflight needs an explicit fetch as well as access to the repository while generating its text fixture.
**What changed:** Narrowed the existing idea to test for the exact corpus tree before fetching it and to cover an exported build from a depth-one checkout. The recipe already attempts to fetch release tags.
**Evidence:** Both bundles report the `ls-tree` fallback. The first produced 15,927,870 plain bytes and compressed digest `686796ce…`, the second 15,979,872 and `37551cb2…`. A tagless depth-one clone and a separate empty directory reproduced both prerequisites. From the empty directory, `git ls-tree -z --full-tree 88178376434fea67bcdb08db1eecc4f73f2ed1f6 src/` exited 128. Setting `GIT_DIR` to the shallow clone still exited 128. After fetching that commit at depth one, the same command exited 0 with 37 entries.
**Next:** Between releases, implement the generator environment and source reporting, then run the existing frozen stop test with independent review. This check exercised Git object lookup only.
**Incidents:** persisted frontier/incidents/2026-11-30T185800Z-9b4c2e.md (same PR #1864 recovery refusal).
**Addresses:** 2026-11-30-synthesise-54.md
**Retain obligations:** f60ebe2a2a3b | Both paired runs used working-tree text. The narrowed implementation can check the pin before deciding whether the generator needs a fetch.
