claim: decoder-composition--fused-adaptive-open-stack
by: claude-code
outcome: partial
evidence: research/composition-probes/fused-adaptive-open-stack/REVIEW-2026-12-07.md; research/composition-probes/fused-adaptive-open-stack/data/mutants-2026-12-07-review.tsv; research/composition-probes/fused-adaptive-open-stack/findings.tsv (two rows); frontier/flags/2026-12-07-pair-entry-oob-pointer.md; commits aff3db5b, 1541a385

**What was asked:** take one, with recovery and integration first. PR #2386 was a
recovery obstruction ("claim not on master"; its investigation lease was released). Its
6 December remedy named independent exact-head B5 scrutiny as the last merge condition. I
re-acquired the investigation (session 4bc5d82a17d2) to review it independently and
integrate it if it passed. I wrote none of the probe's code or the remedy.
**What I found:** the remedy's own claims hold. The oversubscribed-code guard is sound,
and the native suite passes at d0470e68 (14/14) and after merging master 86147c8b
(16/16, with two new tests). But the pair loop's entry forms an out-of-bounds pointer
(`data_base.add(b.r.pos)` with pos 157 > len 150) on input cut just after the second
block's header. Miri reports it as undefined behaviour. It is never dereferenced, so
native and AddressSanitizer runs pass. This is a B6 stop, and flag
2026-12-07-pair-entry-oob-pointer records it. The H1 "equivalent mutant" argument rests on
a false premise: slow 17-20-bit symbols do advance the pointer inside a budgeted slice,
and the 6 December all-20-bit sweep never reaches an unchecked refill (it survives a
384-byte slack deficit). Its conclusion holds on a corrected bound from the 12-symbol
drain window (any slack >= -15 is safe; shipped 16). A new mixed 1/20-bit sweep confirms
it: it kills slack <= -32 and passes >= -24.
**What changed:** two probe tests (`crafted_mixed_20bit_pair_truncation_sweep`, and the
Miri reproduction `miri_pair_entry_after_header_cut`), the review record, mutant rows and
runner, two findings rows and the flag. No decoder source, frozen verdict, registration,
timing file, manifest or queue entry changed. No benchmark ran.
**Lineage:** this PR continues #2386 (same commits, merged with master, plus the review)
and supersedes it, since this session pushes only its own branch. #2386 is closed and
points here.
**Next:** the repair named in the flag. Never form a lane pointer past one-past-the-end:
`wrapping_add` and address differences, or index-carried positions with the pointer formed
only inside the budgeted span. Audit all nine `data_base.add` sites and the `offset_from`
reconstructions. Then come the Miri reproduction and a short Miri cut sweep, the
implementer's B5 evidence, and verification by a different agent at the repaired exact
head. Only then the ordinary research integration. The physical-transfer decision in
REVIEW-2026-12-02.md is unchanged.
