# Why was discovery slower on the caller?

26 December. The [barrier calculation](BARRIER.md) found that in all
six historical 0.5.33 first calls the scan bracket on the caller took
longer than the nine others' mean. Excluding launch, it contributed a
floor of 1.16 or 1.32 ms per place in *excess of* mean active scan
time. The [second clock](CONTEXT.md) left little room for absence
over the whole discovery bracket. Follow those facts into per-role
events. No new workstation run. No use of the old kernel as a time
price for the current one.

## Search and scope

`frontier.py evidence` at `a60552acc` covered `stripe imbalance`,
`caller stripe`, `stripe skew`, `scan imbalance`, `find_blocks_scalar`,
`probe density`, `scanner stripe`, `first stripe`, `slowest stripe`,
`caller scan`, `topdown` and `stage-counters-i9`. The
[earlier readback](../../explorations/stage-counters-i9/README.md)
covers the whole scan, including the SMT scale problem. The
[release review](../../../docs/journal/2026-12-21-release-0535-b5/settle-v6-magic-avx2.md)
covers the change from a two-byte scalar filter to the three-byte
vector filter. Leave other scan routes and stopped arrangements
alone. This is a diagnosis of the barrier that both current arms
retain. No plan to build a fourth intervention.

## Frozen comparisons, before extracting the role events

1. Reopen the original i9 instrument at `3c8918fa`, with the same
   provenance, input, role, lifetime, reference and counters checks.
   For each `magic_scan` report the caller and nine others divided
   by nine, using exact summed counters before division. Recover the
   six first times of [the bound](barrier.txt). Also check the 36
   later repetitions separately. Those also scan before dropping
   their output. No attribution through the intervening dump.
2. Split each **core pass** caller-to-peer elapsed ratio into the
   product of retired instruction count, cycles per retired
   instruction, inverse clock rate (enabled ns per cycle) and the
   elapsed/enabled ratio, each relative to the same peer mean.
   Require positive counters, no multiplexing, same aggregate elapsed
   and clock sums, exact multiplication up to floating point error.
   Keep branch and miss counts as controls. Use log contributions
   only on positive ratios. Classify only ratios of at least 1.10
   as a substantial excess. Call a factor dominant if it accounts
   for more than half of that log excess, reporting ties or multiple
   qualifying factors. Never attribute this arithmetic to a specific
   kind of memory traffic. Predict both layouts' first main/peer
   instruction count ratios in [0.90, 1.10], cycles per instruction
   ratios >1.2 and dominant, clock ratios within 10% and wait ratios
   within 1%. Expect at least 8 of the 12 later core passes to have
   a substantial caller excess. Report the distribution, no clip.
3. Independently use the paired **slot passes** without any formula
   requiring events from simultaneous runs. On A compare raw retired
   slots, fetch bubbles and total slots by role, on B issued slots,
   recovery and total slots. Keep `THREAD_ANY` separate from core
   cycles. Check the published event encodings, any-thread bit and
   factors. Using the *conditional* idle-sibling convention in the
   readback, total slots = 4 × raw total cycles. Show retired and
   fetch fractions on A, issued and recovery fractions on B. Retain
   each residual separately, no level-2 split, no adding clocks.
   Expect both first-call A retired and B issued caller-to-peer counts
   within 15% in both layouts, with lower percentages of slots used
   by the caller. Expect at least half the total A slot excess to
   remain after retired and fetch, at least half on B after issued
   and recovery. If total excess is nonpositive, record a miss.
4. Count the **content** of the intervals at ten stripes on Wikidata
   ×4, ×1, held 256 and the long distinct prefix. Include 1 and 8
   stripe sensitivities, 20 requested aliases ten on the fixture.
   Use an independent safe reader of the actual 64 KiB probes, both
   filter definitions, partial tails and overlap. Match every
   accepted magic and bit position with the earlier signed block
   records. Each scan starts at the same equal-width division,
   irrespective of team reuse. Include scalar positive windows,
   slow confirms and full magic matches, vector positive windows,
   true three-byte matches, scalar tail probes and repeated probes
   at piece boundaries. Expect first stripe scalar positive probe
   count within 15% of the other nine's average on ×4, vector slow
   confirms within 25%, total vector slow confirms below half of
   scalar ones. Predict under 0.05% duplicate probes on the current
   scan at all widths and inputs. Report any miss or disagreement
   before drawing conclusions. No change to kernels or use of
   existing block coordinates by the scanner.

A role difference can reflect code placement, OS scheduling, kernel
work, startup, siblings, data, caches or other effects. An equal
source loop and similar instruction count cannot separate those
explanations. Compare content across the two source pins, never
infer current time skew from the old data.
