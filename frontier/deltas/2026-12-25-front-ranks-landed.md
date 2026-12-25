claim: decoder-composition--program-retained-ranks
by: claude-code
outcome: done
evidence: #3940 merged as 903076de8bbb68f50264fbe9b61f6616b14ce2b5; i9 ACCEPT at 21115bc3 (origin/evidence 645819c3, front-ranks-adopt/run-20261225T004239Z); EPYC 9V45 test FIXED (Actions run 51763957522, research/random-placement-zen5 at 842b605717ceeb980645e110b4583b14f3f16a31); reviews 6498257690, 6505639656 and 6506432661

# The front that writes Open's first pass is on by default, without slowing the decoders that never use it

**What landed.** `front-ranks` in `decode_parallel`'s fresh whole-output route. On the i9 at 10 threads Wikidata takes 0.95 to 0.96 of the time and 100 kB blocks 0.80 ([readback](2026-12-25-front-ranks-adopt-readback.md)).

**What nearly landed with it.** CI's bench had `random` 6.5% to 7.5% slower at 2 threads on an EPYC 9V45, in three runs. The front kept its data in `runs::Runs`, which every decoder's scratch holds: 4 KiB more each, and other code in the streaming workers. With the data in the one decoder that uses it, `random` and `records` at 1 and 2 threads are within 1% of master on that CPU, in two jobs, by a rule committed first.

**What I got wrong.** I recommended accepting the loss, on the grounds that the hot functions were identical and no instruction was added. The owner had been asked and had not answered; the question was withdrawn once the loss was gone. No exception was used.

**Not known.** Why CI saw more than the test's 2.8%, and which of the two changes cost the time. The i9 has not run the merged commit, nor this front together with #3992.

**For the next change to a shared struct:** compare type sizes and every function of the two builds, not only the hot ones. A changed `Runs`, `Scratch` or `Kernel` reaches every route.

**Left to do.** The finished queue row `bench-front-ranks-adopt-i9` in `bench/workstation-queue.txt`, whose file `stream-dispatch-i9-queue` holds. Its holder may retire it with their own: ACCEPT at 21115bc3.

incidents: I merged #3940 while another pull request's preview was deploying. My check printed that and did not stop on it. The preview went live a minute and a half later, so nothing was lost.
