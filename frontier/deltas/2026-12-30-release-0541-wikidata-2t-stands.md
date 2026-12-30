claim: release-0541-wikidata-2t-i9-queue
by: claude-code
outcome: done
verdict: stands
evidence: origin/evidence 7ad7b8aed444a06e4abf13a27671a7362d0801cb (bench-release-0541-wikidata-2t-i9/20261230T115953Z-b3edc8b80629-batch-0007.tar.gz, sha256 434266d35bee1b8a449977f5fa59e6714eeef425495b42b7e6f32e5dc5d7def8) at b3edc8b8062906efb129d9e48baea200387130c5, exit 0

# 0.5.41: Wikidata at two threads, measured again: 1.0036 [1.0011, 1.0061], STANDS

`bench-release-0541-wikidata-2t-i9`, 30 December 2026, i9-10900K, 640 paired rounds of `BzReader::parallel` over Wikidata at two threads: candidate 4e16f514 against v0.5.40. By the rule frozen in #4178 a Wikidata loss beyond noise stands, however small. **0.5.41 stays held and nothing was published.** There is no further run of this cell.

| | wall, candidate over base | median, candidate | median, base |
|---|---|---|---|
| preflight, 12 rounds | 1.0214 [1.0027, 1.0404] | | |
| this run, 640 rounds | 1.0036 [1.0011, 1.0061] | 118.6 ms | 118.4 ms |

CPU time is 1.0044 [1.0031, 1.0057]. By batch of 80 rounds the wall ratio is 0.996, 1.002, 1.004, 1.007, 1.006, 1.008, 1.001 and 1.005. By run order it is 1.0047 with the candidate first and 1.0025 with it second.

**Reading.** The loss is real but much smaller than the preflight's estimate. The preflight's lead that the candidate loses only when it runs second is not repeated here. Twelve of the candidate's 640 runs used over 5% more CPU time than its median, and none of the base's did. Callgrind counts fewer instructions for the candidate on this input, so the cause is not extra instructions and is not known.

**Checks.** The eight bundles' SHA-256 match their receipts and sidecars, and no batch overran. The registered files match `registered.sha256`. `score.py`, rerun offline, prints STANDS. All 1,280 decodes succeeded with the preflight's output hash. The gate code of #4180, passed by its review before this result was read, refuses the release for the same reason.

**Limits.** Both binaries were rebuilt for this run, so their code layout may differ from the preflight's. The candidate's is c3281528...; the archive does not record the base binary's hash, only the commit it was built from.

**Next.** RELEASING section 3.5: repair or revert through the normal frontier, then qualify the resulting candidate afresh. Which of these, or a hold, is with Louis. Master carries #4171, so any later release that includes it meets the same cell.

incidents: the first queue row (#4179) pinned a commit that CI had not validated and was refused; #4178 corrected it before anything ran.
