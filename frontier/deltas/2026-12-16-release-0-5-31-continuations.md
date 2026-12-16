claim: release-0-5-31
by: claude
outcome: partial
evidence: [published](2026-12-16-release-0-5-31-published.md), [in-memory record](../../bench/release-in-memory/2026-12-16-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.31/cells.json)

# 0.5.31 continuations

**Post-release runs.** The in-memory run is recorded (#3552). It times the streaming public readers, so on Wikidata x4 at 10 threads it shows wall within 0.5% of the plain reader and CPU about 2.3% lower for the lent variants; it is not a decode_parallel comparison. `bench-release-scaling` and `bench-release-decode-parallel` at v0.5.31 (ready tags at 020a96d397ab since about 05:09Z) had no start receipt as of 07:36Z, with the i9 runner silent since 05:30Z. The release card's `needs_louis` asks for the runner. The workstation report's scaling "readback" line is the in-memory bundle matching by pin and is not a scaling result. When the two runs land, the next owner records them under bench/release-scaling and bench/release-decode-parallel, reads Wikidata x4 first against 0.5.30, adds the scaling sentence to the CHANGELOG and checks the History views (RELEASING section 5). The direct x4 comparison of the shipped release is open until then; the evidence for it today is the physical screen in the published delta.

**Downstream.** lmmx/wikidata-pq reshape/Cargo.toml still depends on mibz2 0.5.7 (last bump #237) and its bumps go through that repository's i9 submit rule. No bump was opened, because 0.5.31 changes the decoder only at the i9 cell and the submit needs the workstation the queue is waiting on. Bump after the runner returns.

**Next candidates, Wikidata x4 first.** #3502 and #3491 (worker and spelling compositions that must keep their gains on the direct route), then #3478 (allocator provisioning) and #3497, #3498, #3499, #3501 and #3503. Each needs its own physical admission at x4 on the i9, and a VM-only result never promotes. #3527 and #3530 stay preserved and unfunded.
