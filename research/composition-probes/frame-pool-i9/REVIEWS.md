# Independent reviews of this recipe

Five reviewers, none of them its author, each worked on one part of the recipe at `24a1d05c24b` in a separate copy, and says what it did not check. Their findings, what each ran and what each did not are kept whole in
[`waves/frame-pool-i9-review-24a1d05c.json`](../fresh-output-pay-once/waves/frame-pool-i9-review-24a1d05c.json). A change lapses a review, so the commit that is queued has a review of its own, on the pull request.

| part | verdict | what it ran |
|---|---|---|
| `lazy`: #3987's port | pass after fixes | 355 library tests; 3,412 comparisons with the base on whole files at 1 to 10 workers, once with every unwritten byte poisoned; 2,790 damaged or truncated streams; 756 comparisons with the zeroed allocations made to fail; Miri end to end under both aliasing models |
| `unsafe`: the frame pool's unsafe code (B5) | pass | every changed `unsafe` function read against its obligation; `front` fuzzed against the base's own between unmapped pages and canaries (143,000 accepted lends equal, no stray write); stale frames filled with 0xFF through 2,016 decodes; 165 panics with frames on loan; Miri with the AVX2 kernels running; 23 injected faults |
| `pool`: ownership, output, limits | pass after fixes | output, damage, address-space limits, repeated calls, peak memory |
| `machine`: probe, runner, gate, scorer, CI | one blocker, fixed | a second scorer written from the text alone agreed with this one on 6,000 synthetic runs but for the reading of one mean; 76 faults injected into the scripts; the run killed at several points; CI's own validation in a clean clone |
| `frozen`: the text against the proposal | pass after fixes | every number and rule compared line by line; each entry of the decision table |

No reviewer found a wrong output, a memory fault, or a number in the forecast that differs from the frozen one.

## What was changed for them

- **Validation could not pass in CI,** where there is no `corpora/wikidata.bz2`. `validate` now says which two files it could not check and tests the protocol without them. A run still needs all nine.
- **Nothing tied a time to the program that produced it.** Every record now carries the executable's SHA-256, and the scorer refuses one that is not its arm's, or two arms with one build.
- **The peak-memory guard could not see the smallest files:** `getrusage`'s peak was the runner's. The probe now reads `VmHWM`.
- **A run cut short by hand could still be scored.** The runner writes a last record and the scorer requires it.
- **#3987's free list grew** with every block of about 32 to 64 Ki rows (amendment 3).
- **The tests left limits unpinned:** 38 of 76 injected faults survived them. There are now cases just either side of each limit, and the registered schedule itself is run with its processes replaced.
- **The text** had dropped the proposal's conditions and its rule against a second attempt, called the two-part `frames` arm by one of its parts, did not say that `lazy-pages` shares A2's mechanism too, and added a prediction that was not frozen. All are put right in `REGISTRATION.md`.

## Left for an adoption, not needed for this run

- The epoch bound in `front` now protects memory and no library test reaches it. Add one with more than 975 frames and 983,040 thin ranks.
- Two pool tests never put codes in frames, though their comments say so. Use an input that does, and assert it.
- Three safety comments still describe the state before frames.
- Under an address-space limit the smallest decode that completes needs about one slab more (4.6 MB for one worker), and below that the process aborts where the base does not.
- In a process that decodes small files again and again the slab comes from recycled heap and is filled, so peak memory can be a quarter higher. This run makes one call a process and cannot see it.

## The commit that was queued: `58b4ce5b`

Four more reviewers, none of them the author, took this exact commit: the code, the scripts, the text, and one that checked the other three and decided. The decision was **fit to queue**, with nothing to change in the commit. It is review 6521639938 on #4139, and every return is in [`waves/frame-pool-i9-final-review-58b4ce5b.json`](../fresh-output-pay-once/waves/frame-pool-i9-final-review-58b4ce5b.json). Later commits on this branch are records only: the run is of `58b4ce5b`.

To keep in mind when the result is read:

- The peak-memory guard on `random` has a chance of its own, about 0.4 to 1%, on top of the 12 to 15% registered for a neutral arm failing a guard.
- The scorer also compares peak memory between the two arms on x1 and h06. The text does not say so plainly. It can only make `FRAMES` harder to reach.
- A probe killed by a signal ends the run without a verdict. Read that as `INVALID`.
- The fill each arm drops, 171 and 158 MB in the registration, was counted on another basis than A2's 134 MB. A second count gives about 165 and 145.
- On files made only of blocks under 64 Ki rows, `lazy-pages` holds up to about 7% more memory than the base. It does not grow, and no registered input is of that kind.
