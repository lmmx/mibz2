claim: release-0538-text-8t-i9-queue
by: claude-code
outcome: done
evidence: origin/evidence 845c80897aaa64da7bdb23de2cb22492a3bfccc5 (bench-release-0538-text-8t-i9/20261225T194518Z-e9d50b7c8395-batch-0007.tar.gz, sha256 e02fcf3b513c619e5d791c261f242e461d45cac351824cbd6ff6f263daaf4739) at e9d50b7c83950945a1988aec545027c550e9f789, exit 0

# 0.5.38: text at eight threads, measured again: 0.9975 [0.9942, 1.0007], CLEARED

`bench-release-0538-text-8t-i9`, 25 December 2026, i9-10900K, 640 paired rounds of `BzReader::parallel` over `text` at eight threads: candidate 1167b7d6 against v0.5.37. By the rule frozen before the data the result is **CLEARED**: with this cell in place of the preflight's, no primary cell is slower beyond noise. It is the one recheck Louis allowed, and there is no third run.

| | wall, candidate over base | CPU | median, candidate | median, base |
|---|---|---|---|---|
| preflight, 12 rounds | 1.0310 [1.0010, 1.0619] | 1.031 | 20.35 ms | 19.75 ms |
| this run, 640 rounds | 0.9975 [0.9942, 1.0007] | 0.998 | 19.70 ms | 19.80 ms |

By batch of 80 rounds the ratio is 0.995, 0.999, 0.999, 0.999, 0.988, 1.002, 1.002 and 0.996.

**Checks.** The eight bundles' SHA-256 match their receipts and sidecars. The registered files match `registered.sha256`, and `score.py`, rerun offline, gives the verdict. No batch overran. All 1,280 decodes succeeded with one output hash.

**What it does not change.** The preflight's VALID FAIL stays as recorded. Publication rests on the owner's recorded choice (`docs/journal/decisions.md`, RELEASING section 3.5), not on this run being a pass of the gate.

**What it does not cover.** A real loss of about 1% would also have cleared; the interval here excludes a loss above 0.1%. The other cells were not measured again.

incidents: none
