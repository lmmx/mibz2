claim: decoder-composition--pool-contiguous-output
by: claude
outcome: done
verdict: not-adopted
evidence: PR #3430 head a5ae4b37e3a961a3e2a38b159eeaed4508ca7640 (preserved at origin/research/pool-contiguous-output and tag ready/bench-pool-contiguous-output-i9); [readback](2026-12-15-pool-contiguous-output-readback.md); successor #3528 merged as 6c86a9648a027c5ef7c033a6648f069cf6577511

**PR #3430 closes unmerged as a preserved branch-only benchmark.** It was
never meant to merge: its body asks to keep the production tree unchanged,
and the [readback](2026-12-15-pool-contiguous-output-readback.md) froze
REDESIGN with "keep #3430 as a branch-only benchmark". The redesign then
shipped by a different route. #3528 put direct contiguous placement into
`decode_parallel` at the measured cell for 0.5.31 (Wikidata ×4 at ten
threads 0.936x API time against the pre-placement route), and #3612
extended it in 0.5.33. Merging the prototype now would add a second
`src/placed/contiguous.rs` arm that conflicts with the shipped one.

The open PR was the only remaining obstruction. Its branch, its ready tag,
the i9 receipts on `origin/evidence` and the readback all stay unchanged.
The pressure failures and long-text guard losses in the readback remain the
scope of this prototype's verdict. They are not a verdict on the shipped
route. No queue, production or adoption change.
