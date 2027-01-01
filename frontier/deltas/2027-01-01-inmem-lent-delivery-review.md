claim: decoder-composition--inmem-lent-delivery
by: claude-code
outcome: partial
evidence: research/inmem-lent-delivery at a2b337e89de8d6e5b496460cbd305e611b955219; repair c72a380fc1b729752381177ad07a28d549843c32; research/composition-probes/inmem-lent-delivery/README.md, review/ and i9/

# The in-memory pool with the joined front end: not as pushed, and one i9 run once repaired

**What was asked:** whether a2b337e8 is correct, and well enough evidenced to earn one i9 run.

**What I found:** two faults that 0.5.42 does not have. An input that panics while the scan's stripes are merged hangs the reader. Blocks that the rank route declines each leave a buffer behind, so memory follows the file's length: 601 MB against 29 MB after 800 blocks of short JSON records. The branch's "flat" memory on Wikidata x4 measured the loading of the input. Its `Read` forecast is the model's own misfit, and its 1.34 on two blocks is not reproduced (0.91, 0.93).

**What changed:** both faults are repaired in c72a380f, each with a test that fails on a2b337e8. The gain stays: at 4 VM threads Wikidata takes 0.86 of 0.5.42's time and x4 0.85 to 0.86, in both layouts.

**What's next:** an independent review of `bench-inmem-lent-delivery-i9` at the pull request's head, then one attempt, queued after upigz's 0.1.6 qualification (owner, 1 January 2027). The forecast for x4 is 8.4 to 9.0 GB/s.

**Caveats:** no i9 sample exists. The failed-spawn path was read, not provoked.

**Incidents:** none
