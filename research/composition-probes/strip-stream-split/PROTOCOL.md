# Separating strip events from retained runs

Exploratory VM construction study. Source b3770017298f3418def43242cd04c4d6223c5206
(tree src 9747fed2cff1fe6110ac5ec6b416f1c0be1de68d).
Question: can the live compact-symbol front emit the thick strips in their final
coordinates and thin events in retained coordinates, dispensing with joining
127-row continuations, per-record mark translation, injection scan and width
branches in the queue builder? Keep production Slot8/OutQ16 and OSF consumers.
No grant of strip positions, order, lengths or exact output size.

Use the whole-output screen at c4c9d7e69441f0af8e40f92f492a43cf1074b561,
research/inverse-floor/dec15. Match the four-worker compact pool with two
copiers, resident pinned bench/wikidata.json x4, fresh contiguous owned output,
default allocator, plus a separate public four-thread reference. Include all
discovery, construction, verification, allocation, fallback, placement and a
full ordered LE64 sum. Report API and consumed time separately. This forced
pool measurement requires chain success in both arms. Test errors on the
ordinary decoder path and by direct block differential. Any wrong output,
changed error or unsafe access disqualifies an implementation. No production
or workstation decision from VM screens.

Through 20:00 UTC on Dec 15 at most 40 development variants, up to 12 shuffled
rounds each plus component diagnostics (at most 40 rounds per diagnostic).
Use the same native Rust 1.90.0 flags and single active child, retain all
observations. Track scratch growth and separate RSS where useful. Pursue
a lower median or cheaper paid phase with an identifiable remaining tax.
Drop a losing variant without a distinct repair. For a chosen finalist use
a fresh 40 paired rounds, geometric candidate/control time ratios with
two-sided 95% paired log t intervals. Advance to a workstation proposal
if consumed point <=0.97 with upper <1 and API point <1, exact guards
clean and additional memory explained. Report unresolved intervals and
losses. No unchanged retry. No new spend, default change or duplicate queue.

## Compiler transfer, before 1.99.1 timing

The installed 1.90.0 reproduces the earlier VM environment. A disassembly
check found poor rank-store lowering there. The newly installed workstation
compiler 1.99.1 already optimises the isolated case. Require the finalist
test above on 1.99.1, including the ordinary shipping store in the control.
All 1.90.0 rows stay development evidence only. Use CPU-native and one
codegen unit in both matched arms. Component diagnostics grant scanned
symbols, warm reused buffers and accepted blocks. Alternate order on CPU 2,
use median of paired ratios and charge both front and construction together.
They cannot select a transfer by themselves.
