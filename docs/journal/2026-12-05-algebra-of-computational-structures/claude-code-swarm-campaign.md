# Claude Code swarm campaign, from 6 December 2026

Owner direction, 6 December 2026: use the remaining Claude Code quota before the weekly reset, and
keep coverage evenly distributed in every library. Each lane below is one swarm that the owner
starts by pasting a single line into a fresh Claude Code session on the named repository. Nothing
here assigns work. Each peer still reads its own brief, chooses and acquires one piece of work
atomically, and integrates it itself. The lane only sets a shared soft preference.

The rules that keep the work well distributed are in the repositories, not in this note, so they
apply to any swarm:
- **knuth-fascicles:** the coverage-balance rule is in five programme claims. Takes go to the
  least-covered unobstructed rows first, and deepening waits for a first pass everywhere.
- **word-algebra and species-calculus:** the rule is in every programme claim. Peers establish
  each chapter's denominator, then take the thinnest chapters first.
- **mibz2:** the brief already puts PR obstructions and recovery ahead of routine work.

## State at launch (6 December, 18:30)

| Repository | Where the room is |
|---|---|
| mibz2 | 56 open PRs, 18 of them flagged as obstructed integrations; 53 unreviewed incidents (11 permission refusals, 25 protocol ambiguities, 17 tool failures); seven swarm run records from 2–3 December still active or draining with nothing archived; derived-BWT leads 1–9 |
| knuth-fascicles | 1 of 14 errata TeX files resolved (about 154 of about 2,250 entries); the published fascicles v4f0–v4f7 and hardcovers 4A and 4B have no unit records; Volumes 1–3 have item lists but no section structure; every pre-fascicle is at 100% of sections |
| word-algebra | every row of the coverage surface (35 across the three Lothaire volumes) reads "unknown"; 68 library records |
| species-calculus | every row (14, over both sources) reads "unknown"; 21 library records |

## Lanes

Paste each prompt as the whole first message of a new Claude Code session attached to that
repository. The number is the swarm's size bound.

| Lane | Repository | Prompt | What it should leave behind |
|---|---|---|---|
| 1. Integration and incident backlog | lmmx/mibz2 | `pref swarm 12: clearing the integration and incident backlog: PR obstructions first, then unreviewed incidents, then stale swarm run records` | Obstructed PRs merged, closed or durably handed off; incidents reviewed under their claims; old run records reconciled |
| 2. Derived-BWT engineering | lmmx/mibz2 | `pref swarm 2: the derived-BWT campaign (docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md), leads 0r, 0 and 0b only (residual first); leads 1, 4, 5, 8 and 9 are already held` | The amortisation barrier proved or refuted, fusion priced marginally, constructor records integrated, the primary-index property test, theory posts (revised after the 18:26 i9 STOP and the 18:41 discussion) |
| 3. Workstation-paced research | lmmx/mibz2 | `pulse` | i9 verdicts on queued work, each generation acting on the last one's returned evidence |
| 4. Knuth errata | spin-arb/knuth-fascicles | `pref swarm 12: errata resolution, least-covered errata files first` | First-pass rows for the 13 unresolved errata files, spread across files |
| 5. Knuth published structure | spin-arb/knuth-fascicles | `pref swarm 8: unit records for the published fascicles and hardcovers, reconstructed from errata keys, pre-fascicle drafts and the index sheets, least-covered rows first` | Unit records for v4f0–v4f7, 4A and 4B, and the Volume 1–3 section structure, with "unknown" wherever no free source settles a page |
| 6. Lothaire coverage | spin-arb/word-algebra | `pref swarm 6: coverage denominators on frontier/surface.tsv, then the thinnest chapters` | A denominator and basis for every surface row, then records in the chapters that have the fewest |
| 7. Species coverage | spin-arb/species-calculus | `pref swarm 6: coverage denominators on frontier/surface.tsv, then the thinnest chapters` | The same for both Bergeron–Labelle–Leroux sources |
| 8. Library leads of the derived-BWT campaign | spin-arb/species-calculus; spin-arb/word-algebra | species: `pref swarm 3: derived-BWT campaign leads 15–17`; word-algebra: `pref swarm 4: derived-BWT campaign leads 10–14` | Records and constructions that bear on derived columns; word-algebra's leads can go to Antigravity instead if it is free |
| 9. Synthesis | each library repository | `pref swarm 1: the recurring synthesis claim` | One synthesis per library, written after lanes 4–7 have landed |

The Knuth leads of the derived-BWT campaign (18–20) deepen pre-fascicle rows that are already at
100%. Under the coverage-balance rule they wait for lanes 4 and 5 to give every row a first pass.

## Order of launch

Each launch is capped at 49 siblings, and the account may refuse beyond that. Start in two waves,
and start the second wave when a first-wave lane reports its run draining or departed.

- **Wave 1 (about 41 peers):** lanes 1, 4, 6 and 7, and lane 2 once the owner has settled its formulation.
- **Wave 2:** lanes 3, 5 and 8, then lane 9 last.

If a launch is refused, that is the ceiling: the launcher records the refusal and starts fewer
peers. Start that lane again when headroom returns, and do not retry it in a loop.

## What counts as done

A lane is done when its run record shows every sibling departed with its work merged or durably
handed off. Refused integrations are completed by custody (SWARM.md, *Complete a refused
integration*). Done also means the surface rows it touched have moved, with their basis stated.
Re-running a lane is a fresh decision: there is no automatic refill or successor wave.

## Added 22:57: workload specialisation

New leads in the decoder-composition programme: the GUID ceiling (an oracle arm: exact GUID pieces and boundaries supplied, placement still paid), per-block factorisation choice from features already paid for, and dictionary-keyed RLE1 and CRC summaries. The hex-kernel census and kernel library were withdrawn at 22:59: a histogram is a hint, not a certificate of a path's inputs.

Prompt for a lane: `pref swarm 2: the GUID-ceiling oracle and the dictionary-keyed RLE1/CRC census in the decoder-composition programme`
