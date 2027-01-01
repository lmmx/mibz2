# Bounded admission for the chunk-indexed stream

**Status** — B clears the frozen VM screen. Independent review is pending.
There is no registration, queue entry, physical attempt, adoption or release.
Leave #4233 unmerged at 3296d63a88043ac4aedf594cb8c2106e698264b1.
Its LOSS and #4238 stand. FORECAST.md records the prior digest and verified
evidence archive. No change to the separate model investigation. upigz 0.1.6
already had the first slot at lmmx/upigz f581972aa1fb8c1d33f657c8923ade52dc36a888.

**What changed** — Two distinct designs compared to d7bb847493d5968cefe5a9c166fd4d39fd197601.
A (2d115ea53b9035d9ac089b92d7780d069eb27fb2, forecast 88095dc00)
gave four owners to sustained short compressed spans. It missed both x1
layouts and lost on text and its last byte. Retired. B (forecast 98e26fb91)
uses two to four fixed scratch owners by BZh level on four or more adjacent
sub-4096-bit span hints. It reserves the caller on a block-sized ready backlog
for wide jobs. The only source delta from 3eaa17ed17aa89d7811fdbe40ef11064ca636e23
is src/stream_composed.rs. Review inherited code as well. No file identity,
input length or benchmark flag is consulted by the policy.

**What was measured** — MEASUREMENTS.md links the six-width, ten-shape
sweep and archived stock scaling. At 2 / 4 / 9 owners on the 44 blocks,
.234 / .198 / .086 GB/s, 7.46 / 16.87 / 83.22 ms per job, 12.17 / 24.21 /
53.67 MiB retained private scratch. The counted 431.2 MB of logical traffic
moved at 2.58 / 2.18 / .95 GB/s. No VM DRAM counters. Nine oversubscribes.
The smaller periodic and mixed jobs improve from two to four owners.

B, 12 paired rounds per file, thread budget and layout. All 876 output
checks exact including diagnostics. At 4T x1 D/J .853/.876 and pooled .864
[.752,.993], x4 .921 [.866,.981]. Long periodic .861 [.741,1.001], CPU .581,
median child peak RSS 32.68 → 20.60 MiB. Short periodic .977 [.778,1.227].
Text wall 1.197 [.982,1.460], last byte 1.205 [.986,1.474], CPU 1.272
[1.063,1.522]. This is a real concern. Also check random, records and
onebyte at 2T. No resolved secondary wall or last-byte breach. No equivalence
claim. The VM is not the physical gate. See vm-b/paired.txt, gates.txt,
hwm.txt and provenance.txt. 735 sequential comparisons exact including 579
malformed. 226 differential cases included 18 drops and 19 prefix-compatible
discrepancies when the source failed. Five diagnosed corrupt data first.
Review this caveat before any registration. See vm-b/differential-*.txt.

**Exact next action** — An independent participant should resume
decoder-composition--span-admission--review at the pinned #4245 branch head,
acquire and verify the investigation, compare src/ to both pins above, check
owner progress, mixed levels, source errors, safety and cancellation, audit
the forecast and raw D/J results, and give a substantive verdict on that
head and the unregistered review-copy.json. Regenerate tables with
python3 -B and gates.py, vm_b.py, hwm.py vm-b, sweep.py and overlap.py
as described in README.md. Check the prospective scorer with draft.py.
The review copy SHA256 is 83146c123cb8fd05fb42cd8b426fd622f4e4f6e91fc526851d21df5c0c4d946d.
The raw B paired.jsonl SHA256 is 4ddca278e0b8627c2f46214d5ee1e96f3fff71c9c34e5e3530d4d674292c4ace.

Only after favourable independent review, reverify the pin and unspent
budget, then register that exact plan once as bench/cooperative/bench-span-admission-i9.json.
Use the comparative-development lane with its exact registration-head
review and CI, check live queue, tags and evidence, then one i9 attempt
(two 1200-second batches, nine inputs, D/J, 2T/10T, 60 rounds, all original
guards including peak RSS). Read the returned bundle with the frozen scorer.
No retry, changed threshold, release, production merge or reuse of the old
review. An objection stops registration until resolved. Keep this handoff
independent of the critical-path model. CHECKPOINT.md records the 60-minute
decision. No further arm is proposed.
