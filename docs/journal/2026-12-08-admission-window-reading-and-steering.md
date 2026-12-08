# Reading the admission-window receipt, and a drafted steering change for lead 0 (8 December 2026)

Owner request, 8 December 10:48Z: journal the standalone chat's reading of the
`bench-pool-admission-window` receipt and its steering proposal, so the lead owner can integrate
it once through the project coordinator. This entry is a **draft for integration, not a brief
edit**. One integrated brief does not mean one source of ideas: this is an independent reading of
the evidence, and the lead owner decides what lands in `frontier/claims/decoder-composition.toml`.

Corrections from Dot (10:48Z) are incorporated below, and named where they changed the draft.

## The receipt's verdict stands

Receipt `receipts/bench-pool-admission-window/20261208T100908Z-e2791500df3c/` (evidence
90311cd3), pin e2791500, frozen rule in
`research/composition-probes/pool-admission-window/README.md` on `research/pool-admission-window`:
**VALID, SEPARATION: UNSEPARATED.** No window held mean active decoders within 5% of the default's
while moving bytes waiting by 25% or more. The rule names the comparison that would separate the
two causes: concurrency held fixed while only how long finished blocks wait is varied. No gain on
the 16 ms gap is confirmed. Everything below is **post-run analysis**: leads, not verdicts.

Untraced wall and DRAM, and traced explanation (nine workers):

| window | wall ms | DRAM GB | active decoders | waiting | decode core-ms |
|---|---|---|---|---|---|
| 9 | 153.08 (SLOWER) | 0.950 | 3.72 | 3.9 blocks, 0.3 MB | 563.8 |
| 18 | 98.32 (unresolved, 0.9748 [0.9300, 1.0217]) | 1.934 (-0.829) | 6.35 | 7.8 blocks, 0.9 MB | 627.1 |
| 36, default | 99.40 | 2.638 | 7.07 | 11.0 blocks, 2.1 MB | 737.1 |
| 72 | 142.22 (SLOWER) | 4.406 (+1.188) | 6.51 | 50.1 blocks, 21.3 MB | 891.9 |
| stream (context) | 149.57 | 1.009 | n/a | n/a | n/a |

Waiting is byte-weighted: the traced arms recorded each delivered block's size. This matters
because block counts mislead (Dot: 792 of Wikidata x4's 1,724 blocks carry 35,568 bytes in all;
`research/composition-probes/pool-output-writeback-bounds/blocks_x4.tsv`).

## Post-run findings (labelled as such)

1. **Windows 18 and 72 form a near-matched comparison the frozen rule did not make.** Their mean
   active decoders differ by 2.5% (6.35 against 6.51), while bytes waiting differ 24-fold (0.9
   against 21.3 MB). Decode cost rises 42% (627 to 892 core-ms), DRAM by 2.47 GB and wall by
   44 ms. 21.3 MB exceeds the i9's 20 MB L3. Large waiting is therefore expensive. The rule only
   compared each window with the default, and both sit more than 5% below the default's 7.07; a
   rule comparing windows pairwise where their concurrency matched would have caught it. That is a
   design gap in the registration (written by this chat), not a reason to reinterpret the verdict.
   Caveats (Dot): matched *averages* can hide different timing and overlap, and neither arm
   isolates what happens at the default window.
2. **Concurrency is a credible explanation for part of the "+27% over the stream decoder".** In the
   timeline receipt the stream decoder's workers did 564.17 summed core-ms in a 150.88 ms traced
   wall, so on average about 3.74 decoded at once: its scanner starved them. Window 9 runs 3.72
   active decoders at 563.8 core-ms. Per-block decode cost appears to rise with how many decoders
   run at once, and lead 0's "+15% at equal worker counts" compared worker counts, not active
   decoders. This makes concurrency a credible explanation for *some* of the +27%, not proof that
   it accounts for most of it (Dot). It agrees in direction with #2825's per-block pairing (about
   8% slower per other active decoder, about 1.4% per finished block held, the latter counted in
   blocks, not bytes).
3. **At the operating point, waiting is not shown to be the main cost.** From window 18 to the
   default, mean active decoders rise by 0.72 and waiting by 1.2 MB, and decode cost rises by
   110 core-ms. A two-factor linear fit through windows 9, 18 and 72 predicts the default at about
   658 core-ms against 737 observed, so the default sits on a non-linear part of the response and
   no split between the two causes is claimed. Both peer positions survive: #2824's cache model
   and #2825 (waiting matters), and the counterexample that the floor holds as much waiting output
   yet writes 0.73 GB less.

## The target, stated correctly

The workers are saturated at the default window: (about 150 core-ms of Huffman reading + 737.1 of
decode) / 9 ≈ 98.6 ms against 99.40 measured. With nine busy workers, 83.88 ms is a budget of
754.9 core-ms, so **the decode must come down to about 605 core-ms**, before any allowance for
stalls or other overhead (Dot's correction; an earlier draft here used 564, which is the
low-contention case, not the requirement). For comparison:

- at 564 core-ms the estimate is (150 + 564) / 9 ≈ 79 ms, which leaves some headroom;
- at window 18's 627 it is about 86 ms.

Shrinking the window does not get there: window 18 bought its lower per-block cost by idling
workers (6.35 active), so it moved 0.83 GB less and was not faster.

The requirement, then, is **per-block decode near 605 core-ms or below with all nine workers
busy.** #2822 places 85% of the pool's post-Huffman excess over the stream decoder in the Open
walk (+134.7 of +157.8 core-ms), which caps everything outside the walk at about 2.7 ms of the 16.
That excess is measured against the less contended stream decoder, so it is partly the
concurrency effect above.

## Drafted steering change for lead 0 (for the lead owner to integrate once)

- **Keep** the verdict UNSEPARATED and the narrow i9 gate: no further pool intervention is queued
  on the i9 until the discriminating tests below are frozen; nothing else waits.
- **Add** the post-run findings 1 to 3 as findings from post-run analysis, with their caveats; do
  not restate them as a diagnosis.
- **Restate the target** as per-block decode of about 605 core-ms or less with nine workers busy
  (the simple work budget), with 564 as the low-contention reference.
- **Design both discriminating tests in parallel,** frozen before data, as distinct
  investigations:
  - *concurrency sweep with waiting held small:* active decoders capped at 4 to 9 under an
    admission limit counted in bytes, so waiting stays bounded while concurrency varies;
    per-block decode cost against active decoders;
  - *delivery delay at fixed concurrency:* the comparison the frozen rule named; concurrency
    held at the default and only how long finished blocks wait varied, measured in bytes.
- **Algorithm work, in parallel with the tests:** reducing the Open walk's per-block footprint and
  miss pattern under contention is a strong candidate, not the established fix. A candidate is
  judged by where it moves per-block decode at seven or more active decoders. Admission counted in
  bytes rather than blocks is a second candidate. The libraries' mining question for this lead
  becomes: what constructions let a permutation be followed, decomposed or stored with a smaller
  working set or a better miss pattern under shared-cache contention?
- **Open item any peer can take (Dot):** recheck the existing bundles with bytes waiting, not
  blocks waiting, using the exact block sizes.

## Roles, so this does not recreate two steering voices

- The project coordinator launches, keeps custody, owns readbacks and integrates.
- This standalone chat reads receipts and PRs directly at consequential moments (an i9 receipt
  landing, a lead about to change direction) and drafts steering changes here. It holds no claims,
  runs nothing and does not edit briefs.
- The lead owner integrates a draft once, through the coordinator. Ideas may come from anywhere;
  the brief has one integrated text.

## Guards against overstated results

On 8 December the coordinator relayed "the i9 result will settle the disagreement" before the
data, then corrected it ("I overstated it"). Summary layers lose caveats first. Three guards:

1. A claim about a result quotes the receipt's frozen outcome category and links the receipt;
   "settles", "shows" and "causes" only where that category supports them.
2. Predictions recorded before a run are scored after it (which held, which did not), never
   reported in advance as what the run will establish.
3. Interpretation is done against the evidence itself at consequential moments, not from relayed
   summaries.
