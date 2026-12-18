# Consuming each block where it was decoded: the VM stage (18 December 2026)

*Claim `consume-in-worker-cache`; exploratory record (no `src/` change on master). Record:
[research/explorations/consume-in-worker-cache/](../../research/explorations/consume-in-worker-cache/README.md).*

The 18 December screens ([projected ideas](2026-12-18-projected-ideas/README.md), idea c1) agreed
that much of what remains after the kernels is where the output goes. This entry tests the
concrete form of that idea. A consumer runs on the worker that decoded a block, through a
research-only hook in the worker loop, so that no whole-output destination ever exists. It is
compared with `decode_parallel` followed by the same consumer, on one thread or on W.

**Three consumers, three kinds of seam.**

- The hash, CRC-32C, combines across blocks with a GF(2) shift.
- The newline index needs each block's base offset.
- The JSON tokeniser is stateful across seams. A block's entry state (inside a string or not;
  escaped or not) is unknown on the worker, so the worker accumulates both string assumptions at
  once and records the one byte whose escape the entry escape would flip. The fold in stream order
  then picks the right half. That keeps the tokeniser exact without retaining the block's bytes.

Every deliverable matched a sequential reference over libbzip2's output on every arm. Malformed
streams gave exactly the shipped error.

**Result on the VM (4 workers, Wikidata ×4).** cb/baseline was 0.67 for the hash, 0.73 for the
newline index and 0.72–0.79 for the tokeniser across the two builds, against a kill floor of
0.915. No cell regressed. The frozen prediction was 0.88 / 0.89 / 0.93, with the tokeniser
expected to be null.

**The attribution corrects the idea's framing.**

- **The win is the absent destination, not cache residence.** The arm with the hook and no
  consumer already runs at 0.71–0.73 of `decode_parallel`. The fresh 839 MB output costs about
  211k minor faults and 0.43 s of system CPU per decode on this VM.
- **The lent reader matches the in-worker consumer for cheap consumers.** It consumes each block
  on the calling thread after hand-over, with no destination, and comes within a few percent of
  `cb` for the hash and the newline index.
- **Placement matters only for an expensive consumer.** At 4 workers the tokeniser on the calling
  thread is 1.15× the baseline, while spread over the workers it is 0.72×. At 1 worker the calling
  thread is the idle core and wins (0.66).

So the design question for a production route is where a consumer can run without a destination
and without serialising, rather than how to stay in a worker's cache. Cachegrind agrees that
instructions barely move: the destination copy is 0.24 Ir per output byte.

**What the VM cannot say, and what happened next.** The i9's 7-10 worker L3 regime would have
decided the claim. Its direct contiguous route also provisions pages differently from this VM's
4 KiB faults under THP `madvise`, so the destination may cost less there. Before an i9 run, the
owner's amendment of the same day (#3679) merged this claim, with the reused worker arena and
fill-free construction, into one flagship, `worker-resident-decode`. That claim builds the three
parts together in the real decoder behind a feature. This record and its handoff delta are its
input: the consumers, their seam folds, the exactness drivers, and the attribution above, which
tells it to keep the lent reader as the control separating destination cost from cache residence.
