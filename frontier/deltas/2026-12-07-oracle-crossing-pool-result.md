claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: evidence branch oracle-crossing-pool/run-20261207T092804Z.tar.gz (sha256 b664d4cc…9175a, pin 465dd75a, 7 December 09:28Z; ready-tagged before Test and Miri finished on the owner's instruction, void if either fails at the pin); research/composition-probes/oracle-crossing-composition/pool/findings.tsv; the frozen scorer reproduces outcome.txt

**What was asked:** does the existing whole-block pool recover the restored scanning cost in the faithful lending cell, with discovery, chain verification and the last block inside the clock?
**What I found:** VALID, POOL-HELPS, no crossing. The pool runs at 99.97 ms (0 of 12; 98.4 to 114.9 ms), against 150.41 ms for the serial real scanner (0.666 [0.640, 0.694]) and 78.53 ms with scanning supplied (1.295 [1.262, 1.328]): it recovers 70% of the 71.9 ms restored scanning cost and misses 83.88 ms by 16.1 ms. The optimistic screen said 73.08 ms per core; the measured gap of about 27 ms is what discovery, verification, the straggler, core allocation and contention cost together, unseparated. The clearest new fact is memory traffic: the pool moves 2.63 GB per decode, 1.65 GB more than the serial scanner [1.52, 1.79] and 1.41 GB more than scanning supplied. The finder's candidates were exactly the 1,724 blocks in every round.
**What changed:** findings.tsv and this delta.
**What's next:** find where the pool's extra 1.4 to 1.65 GB per decode comes from (nine whole-block decoders' symbol buffers, output buffers and construction scratch live at once are the candidates; unmeasured) and what of the 27 ms gap is waiting rather than work; a pool that moved no more bytes than the stream decoder would be the next test, not more cores.
**Caveats:** an oracle cell (construction and codes and order supplied); the pool's allocation of cores differs from the stream decoder's (nine block decoders and the delivering thread against eight workers, a scanner and the consumer), so what helped is the pooled design as a whole.

**Void (7 December 09:55):** Test failed at this pin (pre-commit taplo formatting check on Cargo.toml; the rust tests passed), so under the ready-tag waiver this result is void as evidence and kept only as a lead; the eight-against-nine run re-pinned to a3583f43 re-measures it.
