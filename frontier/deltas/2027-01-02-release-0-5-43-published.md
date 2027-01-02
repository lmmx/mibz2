claim: release-0-5-43
by: claude-code
outcome: partial
evidence: Deploy Release run 53228630247; publishing run 53229094474 on py-0.5.43; tags v0.5.43 and py-0.5.43 at 93c87c84ec47616de57c64871d386157f8a5eba7; [preflight](2027-01-02-release-0543-preflight-pass.md); [in-memory gate](2027-01-02-release-0543-inmem-pass.md); [sweep](2027-01-02-release-0543-sweep-clear.md)

# 0.5.43 is published

Released on 2 January 2027 from candidate c83763d5, after a preflight that was a VALID PASS and a PASS on the in-memory reader's own gate.

| where | state |
|---|---|
| crates.io | 0.5.43, 01:27 UTC |
| docs.rs | built |
| PyPI | 0.5.43, five wheels and the sdist, the same count as 0.5.42 |
| GitHub release | v0.5.43, its notes copied from the changelog again after #4275 |

The Linux x86-64 wheel, installed from PyPI into a fresh environment, decodes the Wikidata input to the same bytes as `bz2`.

**The release page was public without two small losses from about 01:27 to 02:08 UTC:** `runs` through `BzReader::parallel` at 10 threads, and random data lent from the in-memory reader at 10. They were in the changelog only once #4275 merged. The same commit moved the release's speed gain from Fixes to Performance, where the changelog generator had misfiled it because the squash commit carried two changelog trailers.

incidents: none beyond the gap above
