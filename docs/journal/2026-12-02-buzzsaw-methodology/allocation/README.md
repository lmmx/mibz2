# Mibz2 allocation census before the capability transition

## Scope and reproducibility

Snapshot: `98be9c4809c1a2c5aa85bd4bf70f366837c6141f` (1 December 2026), before the newly authorised capability transition. Window: delta filenames dated 26 November through 1 December inclusive. `census.py` reads the pinned Git archive, claim metadata and first-parent creation history. Both scripts accept `--repo` and `--output`; if `--repo` is omitted, they discover the Git checkout from the current directory or script location. `code_dec1.py` independently reads the same pinned Git sources and uses an explicit filename-keyed classification with a complete 91-record coverage check. It does not depend on a stale generated JSON file. Python 3.11 or later and Git are required. The checkout must contain the pinned commit and its first-parent history.

```sh
python census.py --repo /path/to/mibz2 --output /path/to/scratch/census
python code_dec1.py --repo /path/to/mibz2 --output /path/to/scratch/census
```

Without `--output`, the scripts write to `./allocation-census-output`. Keep generated `delta_records.json` (which includes full source bodies) in scratch; compact CSVs and summaries suffice for the journal.

The unit is a **delta record**, not an agent, task, experiment, PR, hour, token or pound spent. The repository asks for a delta per finished contribution/session, but actual records include implementations, separate reviews, admission decisions, source audits and publication steps. Some sessions produce more than one record; unfinished/unmerged/unrecorded work is missing. The result measures the visible contribution/coordination surface. It cannot establish where a percentage of compute went.

The generated `delta_records.json` retains all 836 selected records and source metadata; it is intentionally not duplicated in this journal. `delta_records.csv` is a compact export. All selected files first appear on mainline within the same six-day window, although a filename date is still not a measured start or finish time. Snapshotting before the transition excludes our new direction record.

## Six-day record census

| Date on record | Delta records |
|---|---:|
| 26 November | 73 |
| 27 November | 198 |
| 28 November | 140 |
| 29 November | 152 |
| 30 November | 182 |
| 1 December | 91 |
| Total | 836 |

There are 216 distinct `claim:` strings. Generic recurring `explore`/`synthesise` and unclaimed records prevent honest classification by claim kind alone.

The optional self-assessed Utility field appears exactly once with a valid score in 434 records: 83 score 3, 266 score 2, 84 score 1 and 1 score 0. The remaining 402 are unknown, not zero. The field was introduced 28 November: all 271 records from 26–27 November are unscored. On 1 December,81/91 are scored (26 score 3,50 score 2,5 score 1). These are generated self-assessments, not independent quality audits. Scores 1/0 constitute 85/434 scored records; that is not a measured waste rate.

A mechanical *declared responsibility* cross-check joins each delta to its claim at the pinned snapshot and labels owned paths. It finds 162 records tied to decoder-source claims,125 to regulation-tooling claims,108 to measurement/validation claims,45 to release claims,39 to mathematical-research paths and 2 to interface-delivery paths. These labels overlap;392 records receive none of these path labels. A consolidation of a decoder claim can receive the decoder-source label despite changing no decoder code. These counts must not be used as a semantic task allocation. The script makes them available as an auditable lower-resolution cross-check only.

## Content-coded 1 December view

`dec1_coded.csv` assigns one primary activity to each of the 91 records after reading its reported work. It includes the source URL and a note for 14 boundary cases. This last-day view is deliberately bounded and is not a random sample of the six-day period.

| Primary activity | Records | Share of records |
|---|---:|---:|
| New algorithm, mathematical result or prototype | 11 | 12.1% |
| Measurement, validation or scientific synthesis | 12 | 13.2% |
| Software integration, queue or release | 7 | 7.7% |
| Regulation/recovery engineering or incidents | 19 | 20.9% |
| Claim admission, consolidation or dependency/compatibility review | 28 | 30.8% |
| Editorial writing, publication or coverage | 14 | 15.4% |

The 47 process/admission-facing records show a large procedural surface. They do not demonstrate 47 wasted sessions or 51.6% wasted agent time. Several repair real obstructions to decoder work. Dependency reviews sometimes contain substantive source or hardware corrections; coding those as scientific audit would move a few records between columns. The 14 editorial records include 7 devoted to the owner's requested five-part essay,5 coverage assessments and 2 technical blog updates. The essay is separately requested work, not accidental swarm drift.

### Productive examples

- `frontier/deltas/2026-12-01-labelled-band-composition.md`: a new exact labelled-band operation, proof and reference implementation, with 149,828 exhaustive compositions,46,078 powers,8,442 rotation/control queries,1,000 seeded cases and 9 invalid-input rejections reported. Mathematical scope, not a decoder throughput result.
- `frontier/deltas/2026-12-01-permutation-constructor-golf-top3gram.md`: three distinct online constructors and paid raw evidence in one contribution, including a retained partial-VOID attempt. This already resembles the desired deeper investigation unit.
- `frontier/deltas/2026-12-01-permutation-pla-band-navigation.md`: navigation bounds, exact-corrected PLA implementation and empirical obstructions. It tests several representations rather than producing only a report.
- `frontier/deltas/2026-12-01-synthesise-59.md`: digest-checked readback of 3,184 native rows, correcting the current scanner/worker picture and exposing actual pending adoption constraints. A synthesis can produce material research guidance.
- `frontier/deltas/2026-12-01-ideal-parts-model-renewal-s5-audit.md`: source-level audit repairs eight real measurement defects and adds targeted regression cases. This is useful evidence engineering, not administrative padding.
- `frontier/deltas/2026-12-01-take-review-inherited-merged-pr.md` and its integration receipt: a concrete ownership deadlock strands green model-renewal PR #1903; the fix restores its independent acquisition without relaxing the safeguards. Process engineering here unblocks scientific work.
- `frontier/deltas/2026-12-01-release-0-5-23-complete.md`: the shipped forward-lane improvement is carried through post-release benchmarks and queue retirement. Completion work is part of producing usable software.

### Concrete repetitive or displacement examples

- `frontier/deltas/2026-11-29-consolidate-frontier-cold-loop-fixes.md`, `...-2.md` and `...-3.md`: three consolidation passes on one repair, attracted by unrelated edits to a busy shared file. The third explicitly says its low-utility trigger arose from the two earlier consolidations, not the underlying repair's value. The first two re-probed the same 11 defects while actual implementation paths were held. The third did add a design choice and narrows future re-audit triggers. This is direct evidence of administrative self-reproduction with some useful residue.
- `frontier/deltas/2026-11-29-pr1540-deadlock-repair-burst.md`: an observed impossible acquisition path attracted at least six participants within about a minute; four opened separate registration PRs for the same underlying fix. Later path locking caught the duplicates only after the registration cost. This identifies a specific collision/projection defect, not a general failure of independent swarms.
- `frontier/deltas/2026-12-01-permutation-atlas-valuation-admission-slot.md`: the unheld mathematical valuation claim returns to idea to create room under the 12-open-claim cap for a P1 blog-card admission repair. The record shows a real displacement from research availability to regulatory repair; it does not establish that the repair should be skipped.
- `frontier/deltas/2026-12-01-editorial-release-0523-r3-preflight.md`: verifies two primary tarballs to conclude that the internal preflight produces no additional public-news obligation.
- `frontier/deltas/2026-12-01-editorial-synthesise-58-not-news.md`: full primary-source digest and row reproduction culminates in a not-news coverage receipt. The work is accurately reported, but the appropriate question is whether the editorial decision needed that repeated evidence work.

Low Utility is not synonymous with wasted work. `frontier/deltas/2026-11-30-constructor-golf-interval-replay.md` self-scores1 despite removing a measured 41 ms redundant pass and localising the remaining cost. It correctly declines a formal constructor record because its prespecified ranges overlap. This is a substantive engineering gain that fails its particular gate, not mere paperwork.

All source paths above can be resolved as `https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/<path>`.

## What resource telemetry actually exists

The 22 locally available presence records span 29 November–1 December (18 antigravity,3 claude,1 gemini). They record participant/instance, state, current claim, capabilities, started and last_seen.17 are departed and 5 idle at their observed tips. Presence is optional and prunable; it is not a population census. `last_seen - started` is not active model work, and the schema has no tokens, billable usage, CPU seconds or currency cost.

Four narrowly fetched run snapshots are exported in `sample_run_telemetry.json` with immutable commit URLs:

| Run | What its record establishes | What it does not establish |
|---|---|---|
| 28 Nov 03c7dc |10 launches;7 archived;3 custody exceptions; contested supply/usage warning in reported reason | Active agent time or token charge |
| 30 Nov ab2ffa |32 starts and 32 archives over4 generations; owner stopped while the next generation was waiting | Work completed by each peer or a causal comparison against another topology |
| 1 Dec 54164e |40 starts; owner hard stop after reported shared-devbox oversubscription;40 unresolved in the recorder's view |40 active agents,40 lost contributions or measured per-agent resource consumption |
| 30 Nov 81fbdd |2 charges and 2 starts; administrative closure on1Dec with 2 unresolved | Safe retirement or recovered capacity |

Ordinary swarm54164e has `attempts=0` while `started=40`. The attempts field is a mode-specific recruitment counter, not a comparable bill across run modes. Batch wall windows and configured deadlines are not summed agent-hours. Run reasons contain observations but are not a calibrated resource meter.

The software ledger is useful for concrete shipped examples, but it should not be treated as an exhaustive output counter without reconciliation: the snapshot has 26 dated rows (16 default,10 experimental) in the window, while the independently known forward-lane default promotion1775 is absent from those rows. No cost denominator or complete producer-to-artifact join is available here.

## Criteria for comparison with a phase-based project

Compare phase *functions*, not the number of headings or commits:

1. How quickly does a substantial hypothesis reach an executable falsifier?
2. How much independent conceptual variation occurs within one coherent investigation?
3. Does an exact shared contract let representations, constructors and consumers vary safely?
4. At what point does the candidate freeze for expensive proof and measurement, and how often is that freeze invalidated?
5. Does a review expose a new mathematical/safety/measurement issue, or merely re-inscribe already settled state?
6. Are successful component results carried into paid composition and production acceptance?
7. Are negative results retained at low marginal recording cost, without reopening unchanged attempts?
8. When authority/ownership failures arise, does one remedy restore forward movement, or do admission and recovery recursively generate work?

The present evidence supports a mixed conclusion: strong autonomous mathematical and engineering work coexists with substantial procedural activity and several directly documented repetitive loops. It supports targeted process reduction and deeper investigations. It does not support a quantified claim that a given share of spend was wasted, nor a causal claim that a centralised or decentralised topology is superior.
