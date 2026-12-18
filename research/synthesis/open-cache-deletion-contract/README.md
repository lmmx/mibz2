# What a skipped Open visit can claim about cache misses

## Frozen question and boundary (10 December 2026)

Can rank adjacency or a baseline skipped-visit miss classification establish
net misses removed by Open's copy skip? Deliver an exact trace-accounting
contract and checked counterexamples, independent of the T115 corpus simulator.
No production edits, corpus speed claim, physical run or new skip policy.
Budget: 45 minutes, one standalone checker, exhaustive traces over three lines
through length six, and explicit packed-address/private-core witnesses.

Sources read at `c8acabb57223ce6cfc0ae3a181d402dcb99fbf19`:

- `docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/retained_skip_gap.cpp`:
  the original statistic bins a whole jump by the first donor rank.
- `docs/journal/2026-12-08-exchange/2026-12-10-paired-jump-chatgpt.md` and
  `2026-12-10-l2-model-claude.md`: that limitation is already accepted; the new
  sequential edge-only model compares complete baseline and candidate traces.
- `src/open/lanes.rs`: four cursors in one worker, rank-sampled anchors,
  four-byte packed edge entries, separate lengths/inline words/long spelling.
- `frontier/atlas/products/2026-12-02-temporal-locality-counterexample.md`:
  prior work proves that equal transition matrices do not determine temporal
  locality. This contribution instead compares deletion and added accesses
  from one paired execution and derives an exact attribution contract.

Decision rule: prove the accounting identity and the model's residency test;
verify independent cache implementations agree on every exhaustive case and
produce the named counterexamples. A counterexample refutes only its stated
cache inference, not the 233-block census or a decoder correctness theorem.
Results and limitations will be appended below after running the checker.

## Result: exact accounting, insufficient locality inference

The checker passed **167,961** exhaustive deletion cases and **1,215** inserted
access cases. Independent recency-list, timestamp and distinct-line definitions
agree. The reproducible record is [results.json](results.json); run
`python3 research/synthesis/open-cache-deletion-contract/check.py` from the root.
This is a constructive obstruction to inferring a cache gain from selected
visits. It neither overturns nor reproduces the journal's 0.8% corpus result.

### 1. A paired accounting identity

Give each baseline memory event a stable ID. Partition baseline events into
skipped S and retained R. Match each R event to its candidate event; candidate
order may differ. Let I be new candidate events (probes, publication, copying,
fix-up, or anything else). Record binary miss indicators b(e) in the baseline
and c(e) in the candidate, from independent cache executions with declared
initial states. Then, exactly,

    baseline misses - candidate misses
      = sum_S b(e) + sum_R [b(e) - c(e)] - sum_I c(e).

Proof: expand the two totals over their disjoint partitions and subtract.
There is no stochastic, locality or monotonicity assumption. It remains true
with reordered retained events or a different initial state, though those
changes then contribute to the retained term and cannot be attributed solely
to deletion. The checker covers ordered subsequences and insertions.

The first term is **baseline misses at selected visits**. The second is the
change at every retained event; it can have either sign. The third charges new
accesses. Therefore selected misses do not in general equal net misses saved.
Keep new accesses tagged by probe, publication and repair, but their direct
miss counts are not independent costs: their evictions also enter the retained
term. A paired control is needed for a marginal phase cost. Misses are not
cycles; dependency overlap, instructions and memory traffic still need pricing.

### 2. Residency needs a cache domain and exact line identity

In a demand-only W-way LRU model with fixed set mapping, an access to line l
hits iff it has a preceding touch **on this physical core** and fewer than W
distinct other lines mapping to l's set were touched on that core since the
latest such touch. Proof: those and only those distinct lines move ahead of l
in that set's LRU stack; the W-th evicts it. Reads on another core do not move
l in this private stack. SMT threads on the same physical core and all four
Open cursors in one worker do share that stack in the model.

A 4,096-line fully associative model uses distinct global lines, not visits.
For a 1,024-set, four-way model, even four intervening lines can evict if they
map to one set. Conversely 4,097 repeated visits to one other line need not
evict. Prefetch, coherence, real replacement, initial construction state and
other data accesses are outside this demand model unless explicitly supplied.

For a four-byte packed edge at rank r and four-byte-aligned base address A,
its line is `floor((A + 4*r)/64)`. Consecutive ranks share a line except when
the second begins a line. Exactly one of sixteen consecutive pairs crosses a
boundary, with its residue determined by A. A corpus need not visit residues
uniformly. Rank adjacency without actual base alignment is insufficient even
to establish equal line identity, and equal line identity establishes no
residency without the preceding trace on the destination's cache domain.

### 3. Checked witnesses

- **Deleting a hit can lose a later hit.** Four-way, 1,024-set LRU; the distinct
  packed ranks `[0,16384,32768,49152,1,65536,2]` touch lines
  `[0,1024,2048,3072,0,4096,0]`, all in set zero. Delete rank 1, which is a
  baseline hit and shares its donor rank 0's line. Baseline has five misses;
  candidate has six. Deleting the refresh makes line zero older than all four
  competitors when rank 2 arrives. This is a cache-trace witness, not a claim
  that Open's two-or-more-visit certificate selects this particular deletion.
- **A selected first touch can move.** The trace `[A,A]` has one miss. Deleting
  its first event selects one miss but saves zero: the remaining A now misses.
- **New probe traffic has interference.** In a one-way model, inserting B
  between `[A,A]` adds one direct miss and turns the final A into another miss.
  Charging only the probe's own miss understates the total by one.
- **A real copy certificate does not imply hits.** A single-cycle labelled
  permutation on 81,922 ranks starts
  `[0,16384,32768,49152,65536,81920,1,16385,32769]`. Complete it with every
  remaining rank in order and close the cycle. All words are the byte x.
  The already-walked source path `[0,16384]` and destination `[1,16385]` have
  equal words and consecutive successors; their exits are 32768 and 32769.
  Copying two source bytes and jumping is exact. In the four-way model both
  omitted destination visits miss despite sharing the source lines, because
  the four intervening same-set lines evict them. The prefix has nine baseline
  versus six candidate misses: two selected misses plus one improved retained
  visit. This is a valid labelled-permutation witness, **not** a proved
  BWT/Open-realizable corpus case or a full-cycle saving.
- **A remote-core read is no private-L2 warmup.** Reading A on core zero then
  core one misses twice; reading it twice on core zero misses once. Shared LLC
  locality may change latency, but is a different measurement.

### Consequence for T115 and T113

The 12:34 sequential model already does the right net comparison by replaying
both traces. Its limitations are representation, schedule and omitted memory
accesses, not the subtraction. The T115 extension should preserve that paired
comparison alongside per-visit classification, split same/cross segment, and
report the retained-event term so selected misses cannot be mistaken for net
savings. Dictionary, output, probes, publications and repair must enter the
same cache trace if their cache interactions are being claimed. Cross-segment
is not synonymous with cross-core: Open's four lanes share one worker.

These counterexamples leave both a gain and a loss possible. They refute a
universal "copies skip only hits" inference from adjacency, but do not reopen
T113, establish expensive-copy prevalence, or qualify production work. The
matched target-machine readback and full paid accounting remain necessary.
