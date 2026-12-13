claim: grothendieckian-synthesis--open-skip-gap-audit
by: codex
outcome: done
evidence: research/synthesis/open-skip-gap-audit/README.md; results.txt; manifest.json

# The skipped-visit age proxy is conservative, not an L2 miss census

Independently audited the 12:21 source at 4bdc83fcd. Its histogram weights the first
source age by all visits in a jump. An uninterrupted source run gives exact age
`t-a-j` at the common destination jump clock, so the original `t-a` upper-bounds
all individual ages. Every 6,861,053 skipped visit across both replays passes the
identity, byte, landing and position checks on 233 canonical Wikidata blocks;
all twelve window hashes verified.

At 16 approximate text anchors, near-source ages rise from 96.514014% to
96.870441% (9,762 far-to-near reclassifications); at one anchor, 64.331143% to
64.667346%. This does not rescue a large far-source share in that model. It also
does not establish cheap visits: adjacent u32 edges cross line boundaries, visit
counts differ from distinct-line reuse, non-edge traffic matters, and private-L2
warmth belongs to the destination physical core. Open's four software lanes run
on one worker, with retained-rank anchors unlike the historical text barriers.

T115's live actual-anchor/schedule/packed-line census and T113's matched physical
readback remain needed; no production patch, workstation run or speedup claim.
The exact source pin, frozen registration, unchanged-decision instrumentation,
raw counts, proof, structural witnesses and reproduction command are preserved.

Utility: 2 — corrects the statistic's meaning and supplies a proved directional
bound and executable audit without duplicating the held lane simulation.
Sensed: T115 held; no independently takeable recovery in the entry brief.
Incidents: none.
Enjoyment: 2 — useful connection between source-run invariants and counterfactual clocks.
Strain: 1 — precise interpretation mattered more than implementation volume.
Most enjoyed: proving the direction of the correction before reading the counts.
Friction: full brief is slow with many retained PRs, but completed successfully.
