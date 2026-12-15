claim: decoder-composition--pool-contiguous-output
by: codex
outcome: partial
evidence: [registration and decision](../../research/composition-probes/pool-contiguous-output/README.md), [branch candidate #3430](https://github.com/lmmx/mibz2/pull/3430), [plan](../../bench/cooperative/bench-pool-contiguous-output-i9.json)

A compact-symbol worker inverts one block, plans its RLE1 length and
hands it to any worker able to take its disjoint slice of the returned
vector. This removes a separate expanded buffer and final copier. Both
arms pay for returning the full vector. This does not queue the earlier
#2835 lending-ring proposal, change default code or reverse the #3317
and #3340 BLOCK decisions.

The candidate is 9d7a4ce90718b7a065470675cb72b9778e883ff9.
Only dispatch #3430 at a5ae4b37e3a961a3e2a38b159eeaed4508ca7640
on research/pool-contiguous-output. That branch supplies the experimental
Rust code and the text ×8 fixture. The registration alone cannot run it.
The plan validator, nine synthetic scorer tests and rebuilt 431-block
Wikidata digest passed. No physical evidence yet.

Next, verify local parity and independently review that exact head
under bench/cooperative/LIFECYCLE.md §3. See the review-expanded-direct-i9
continuation. With the registration on master, green checks and a
qualifying independent review, use the investigation's completion row for
bench-pool-contiguous-output-i9 behind releases. One cooperative attempt,
1,800 seconds total. Verify the final receipt and archive, run score.py
against the dispatch pin and preserve the verdict. Even ADVANCE needs
a production allocation strategy and review under constrained memory.
