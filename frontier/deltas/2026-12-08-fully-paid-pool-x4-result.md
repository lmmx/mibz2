claim: decoder-composition--fully-paid-pool-x4
by: claude-code
outcome: done
evidence: evidence branch fully-paid-pool-x4/run-20261208T120602Z.tar.gz sha256 c0bc19e83908cccbd9e04caff6675bb3e0fc626bd34e16a0bd1c73a2181e3460 (evidence bd7f650c), pin d36ed797 with Test and Miri green before the ready tag; the frozen scorer re-run from the bundle reproduces outcome.txt; research/composition-probes/fully-paid-pool-x4/findings.tsv

**What was asked:** the owner's journal of 8 December (section 8): the matched fully paid performance of the pooled, lent architecture on Wikidata x4, construction and traversal information restored, beside the partially idealised cells and the shipped control.
**What I found:** VALID: pin POOL-FASTER, NO-CROSSING; v0.5.24 POOL-FASTER, NO-CROSSING. Fully real and lent, the pool runs 159.82 ms against the stream decoder's 162.65 ms on the pin (0.9830 [0.9758, 0.9902]) and 151.92 against 157.53 ms on v0.5.24 (0.9645 [0.9616, 0.9675]), with about 1.1 GB more DRAM a decode. Restoring construction and codes and order costs the pool 60.7 ms (PCa0nL 98.74 to PRL 159.82 ms, 1.6107 [1.5874, 1.6344]); on the stream decoder restoring scanning, construction and codes and order costs 83.5 ms (SCa0nL 79.26 to RL 162.65 ms). The shipped default (v0.5.24 through Read) runs at 160.01 ms; lending saves 6.1 ms of it. The best fully real cell, v0.5.24's lent pool at 5.52 GB/s, is 68 ms from 83.88 ms; no arm with real construction crosses in any round.
**What changed:** this result on research/fully-paid-pool-x4 (findings.tsv, README result) and on master (README and findings), the decoder-composition outcome line; the queue row removed.
**What's next:** the ready tag ready/bench-fully-paid-pool-x4 can be retired. For lead 0: the pool's 16 ms gap is conditional on about 60 ms of supplied work, so pool contention work alone cannot reach 10 GB/s; construction and the codes and order are the larger seam on the real decoder.
**Caveats:** the pin's root crate predates v0.5.24's guarded A6a V2 output stage (RL/SHL 1.0339, PRL/PSHL 1.0536); the pool runs at its shipped defaults (nine workers, window 36). One attempt.
**Incidents:** none
