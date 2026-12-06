# Physical u24 transfer screen: VOID, port deferred

**The registered physical screen is VOID.** The identical-u32 control falls
outside its frozen [0.95, 1.05] ratio band in six of twenty cells. There is no
accepted physical transfer gain or production-port decision from this attempt.
No retry, trimming, gate change or re-signaling was performed.

The workstation ran exact pin `953899813ebb0ff71750d8c6656870874d172696` on the
physical i9-10900K from 09:17:25 to 09:31:09 UTC on 3 December 2026 (13m44s).
The one-attempt 25-minute cap was respected. All **1,040 full-output checks**
passed parity: 80 warmups and 960 measured outputs, twelve rounds in all twenty
cells. The complete registered corpus/thread/round/arm set and each rotated arm
position were independently verified, without omitting an observation.

## Immutable evidence and reproduction

- Evidence commit: `b94e57b174514e42f59b8cdaf3e4ef65575e7b6f`.
- Bundle: `segmented-u24-transfer/run-20261203T091730Z.tar.gz`.
- Verified SHA-256: `778b6bfc58373b46717f7b0e7155606d6f2232ae2936eb4b64a69d0d39b03433`.
- Receipt directory: `receipts/bench-segmented-u24-transfer/20261203T091725Z-953899813ebb/`.
- Source pin: `c3e4b65ed1cccba3ecba34ef5eb9b8479f2582fd`.
- Registration SHA-256: `e8b6bfbbf1166d0293503f2bbde9fa78bd29e02e9e9535efcdb39adfead1cbe5`.
- Driver SHA-256: `d2e92b4720206fd8953703c45e81e78403bc7e8bb2114daf63899e9eb8960766`.

The archive's commit, metadata head, clean-worktree marker, physical machine,
pinned Rust 1.99.1 and canonical Wikidata x4 compressed digest agree with the
registration. The archived generator reports pinned text. Replaying the unchanged
`screen.analyse` over the original seed-2378 cell order reproduces the exact
archived failure: `A/A offset exceeds 5%: onebyte/1: 1.130870123921735`.
The exit receipt is 1; the run is complete data with failed validity, not a timeout.

| invalid control cell | u32-aa/u32 paired geometric mean |
|---|---:|
| text, 8T | 1.063522 |
| pattern, 1T | 1.098857 |
| onebyte, 1T | 1.130870 |
| onebyte, 8T | 1.176540 |
| runs, 1T | 0.728659 |
| runs, 8T | 0.848526 |

## Descriptive readback, not validated performance evidence

[All 80 paired contrasts](descriptive.tsv) retain absolute median wall times,
paired ratios and intervals, and absolute/paired peak RSS for every matched,
shipped and A/A cell. They are recomputed from all 960 measured rows with the
same interval implementation solely to inspect the failed attempt. The validity
check remains failed; these numbers receive no GAINS/REGRESSES/TRANSFER verdict.

The failed run contains mixed signals. Descriptively, u24/u32 on Wikidata is
1.0559 [1.0304, 1.0820] at 1T and 0.7060 [0.6920, 0.7203] at 8T. On text it is
1.2318 [1.0300, 1.4730] at 1T and 0.8707 [0.8146, 0.9307] at 8T; the latter cell's
A/A control itself fails. Thus the data do not support an all-count gain even if
one were to ignore the validity failure, which is not permitted.

The shipped Wikidata path is descriptively much faster than either research
pipeline: u24/shipped ratios range from 1.5440 at 1T to 4.1053 at 12T. This retains
the registration's warning that a component comparison cannot justify wholesale
pipeline replacement. Guard comparisons have wide intervals and the failed
short-cell controls above; no guard is waived. Matched u24/u32 peak RSS ratios
range from 0.885 to 1.001 across the twenty cells. RSS remains diagnostic and is
not a reason to override elapsed-time validity or primary-wall concerns.

## Disposition

**Defer a u24 production port and close this bounded screen as completed with a
VOID verdict.** Retain the existing historical obstruction and guard costs. The
expected physical answer did not materialise because the registered control
validity failed; output correctness did transfer for the entire measured grid.
This attempt provides no accepted performance gap closure.

The next useful work is analysis of the short-cell variation and a distinct,
justified protocol repair if another physical investigation is proposed, plus
ordinary consideration of the 1T and shipped-pipeline warnings. The raw record
does not establish whether frequency changes, scheduling or interference caused
the variability. There is no unchanged repeat to chase a pass and no additional
physical attempt authorised by this report. Any future screen must retain this
VOID and receive its own prospective bounded rule under ordinary policy.

The completed queue entry is retired with this readback. The ready tag is
retained as a report-only cleanup candidate: the current signal workflow exposes
only unconditional `clear`, with no expected-pin retirement guard. No hold tag
was set, no running job was interrupted, and no tag was blindly cleared.
