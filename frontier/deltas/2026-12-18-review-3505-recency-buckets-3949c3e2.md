claim: decoder-composition--review-3505-recency-buckets-3949c3e2
by: claude-code
outcome: done
evidence: PR #3505 exact-head review 6410075009 at `3949c3e2b9e6b366e2dc81356873011e03c73bb4` (`Verdict: NOT FIT TO QUEUE`; Reviewer instance `5bfc186b7f4f0379`; investigation hold history instance `dd04950bdd899c47` only); registration `bench-recency-buckets-i9` digest `c4f1941d63743183909bf839edfef480089079b234c60514e3fe78cee238cb8c`; test and commands in research/composition-probes/review-3505-recency-buckets-3949c3e2/

I did an independent adversarial B5, exact-head fitness and scientific-contract review of PR #3505's dense-MTF recency buckets, without touching its branch or hold.

**B5: PASS for `recency.rs`.**

- All `unsafe` is AVX2 register intrinsics and by-value integer-vector transmutes, plus one `set_len` after a closure whose spare-capacity borrow has ended.
- Every index is masked or checked. The end, base and pack-origin invariants hold on their own: no end passes rank 255, `base` never underflows and the pack stays within 512 bytes.
- `fill` exposes only `[0, n)` on every exit.
- Malformed `pos256` lists are refused, not panicked on.

**Fresh tests, run on the PR's own transfer onto a merge with master `c3e05c85`:**

- A 200,000-case differential against a list-MTF reference matched result, error kind, prefix and counts. A further 60,000 cases passed with debug assertions and overflow checks.
- Miri with strict provenance and AVX2 passed.
- The full library suite passed: 300 passed, 7 ignored.
- `validate.py` and `test_physical.py` passed.
- `physical.py --carry` passed at the head.

**Verdict: NOT FIT TO QUEUE.** One blocker: TRANSFER.md's frozen *"A new faster decoder on master requires comparison before expenditure"* is triggered.

The carry pins `src` to `93229941`, which is pre-0.5.31. Since then #3577 (0.5.32) changed `decode_owned`, which the streaming `BzReader::parallel` workers call, and that reader is exactly what `ab child mibz2` measures. #3612 (0.5.33) followed. So the Wikidata and text guard cells, which carry the disclosed 1T text 1.057 [0.997, 1.120] warning, would be measured on superseded code.

**Next action** (whoever re-acquires `decoder-composition--recency-buckets`):

1. Rebase onto master.
2. Re-pin `roles.baseline` to a master commit carrying 0.5.33 `src` (or later), and `roles.candidate` to the rebased commit.
3. Re-run the untimed identity gate and `physical.py --carry`, which gives a new digest.
4. Obtain a fresh exact-head fitness review. The B5 pass carries over if `recency.rs` and `checks.rs` are byte-identical (RULES O2).

The `.just/bench.just` merge conflict is an append only.

incidents: none
Utility: 3 | Saves 2,400 s of i9 time that would have measured the primary guard cells on a superseded decoder, and leaves a reusable B5 pass, so a re-pinned head needs only a short fitness review.
