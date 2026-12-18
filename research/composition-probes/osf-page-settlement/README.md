# Can the last page determine the next output address?

`decoder-composition--osf-page-settlement` · i9 mechanism diagnostic.
[Plan](../../../bench/cooperative/bench-osf-page-settlement-i9.json).
No change to production. No adoption decision.

## What would change a decision

The current whole-block pool spells a pre-RLE1 block of length n, finds
its runs, makes room for the largest positive prefix excursion and moves
bytes from the first edit onwards. Many zero counts each delete one byte.
Deleting just one byte can still require relocating the whole suffix.
Suppose the next command instead writes where it **will** belong. How much
is that worth with real order and spelling? And does the saving survive
finding the edit sites ourselves?

This differs from [choosing an output origin](../../../docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md)
and [staged fusion](../fused-l1-tour-rle1-crc-inline3-flat/). It uses the
shipped OSF tape. There is no staging slab and no new test per short word.
We defer choosing the next **write address**. This avoids keeping the
raw output for a second placement pass. The [count-candidate route](../count-candidate-route/)
earns row positions before traversal. This experiment never needs to
name the BWT rows of edits.

On [a development overlay](https://github.com/lmmx/mibz2/tree/b6d0cc8222e0d696ac0adbb08aab89043c6dad47/research/inverse-floor/dec15),
settling every page reduced logical RLE1 copy lengths from 236,392,962 B
to 8,194,655 B over Wikidata ×1. Grouping to 8 KiB kept 19,461,925 B,
with 22,405 checks instead of 112,300. These totals exclude allocator
copies, wide stores and CRC reads. They are not memory-controller traffic.
On a four-CPU-quota VM the first page-by-page paid version showed no
convincing time saving. On nine concurrent i9 workers I expect less
contention when corrections precede cache eviction. My prediction is that
local placement beats whole when given edit sites. Repeated scanning of
short ranges and calibration of the next destination may erase the win in
the earned arm. If the conditional comparison also fails, avoid building
a faster index merely to enable this placement.

## Exact machine

[stage.py](stage.py) extracts the committed sources into target/. The
stock build changes only the example. The four other arms share a single
build with the [overlay](instrument.patch), [cursor](cursor.rs) and
[speller](live.rs). All use the same [reader and consumer](driver.rs).

| Arm | Placement | RLE1 start positions |
|---|---|---|
| stock | unmodified library | found at block end |
| base | ordinary within overlay | found at block end |
| whole | ordinary within overlay | supplied |
| local | settled between groups of pages | supplied |
| earn | settled between groups of pages | found on newly written bytes |

Only a successful 96-anchor OSF tour in the owned run-record route can
specialise. It has already proved its retained cycle coverage. The grant
covers 233 blocks per copy. Other cases run the ordinary algorithms.
Order, scanning, entropy, MTF, construction, tour, dictionary reads,
spelling, expansion, block and stream CRC, materialisation and ordered
consumption are real. First touch and any resizing on decode are timed.
The word selects the dictionary width and inline value, sometimes the long
pool, and the width advances the next address. The group correction
changes that address before the next bulk loop. Other blocks need no
prefix agreement with this one. The ordered reader can still wait for it.

### Seam invariant

From a token boundary, take all complete edits greedily, consuming each
quartet and count together. For r available raw bytes, every start strictly
before r−4 has a real count. Nothing inside a consumed token can start
another. Settle through the maximum of zero, r−4 and the end of the last
consumed token. The suffix retained in place has at most four original
bytes. A quartet missing its count at an intermediate boundary is carried.
At the true end, replay it through stock for the exact error.

A complete edit with count x changes length by x−1. Let H be the largest
prefix sum of these changes including the empty prefix. Shift the region
from the first edit to the current head forward by H. After any edit the
destination head is no farther than the next source, so forward repair
cannot destroy unread bytes. The untouched tail ends at its new head.
CRC advances through the committed portion only. Trigger on existing page
ends once at least 8,192 bytes are available, and at EOF. A long word
can exceed this threshold.

While pages in the output tail are live, the existing page overshoot check
and long-word evacuation still apply. If moving upwards could touch the
tail, postpone the **whole** edit group with its CRC and hints unchanged.
This exception can leave more than four bytes pending. The next check
rediscovers them. After evacuation the nominal limit is destination plus
unwritten raw length. A positive excursion requiring more than 2n nominal
bytes declines. The output includes the ordinary INLINE guard.

The marked cycle can be short even when it contains every retained rank.
A mismatch in raw coverage, a clamp, excessive growth or a terminal parse
error requests **fresh inversion from retained Runs**, on the disabled path.
Never fall back on links clobbered by evacuation. Until this point no loan
has been published. The instrumented off-cycle fixture forces this case.
Status is scoped to the worker thread for one owned block. There is no new
unsafe code. A failed loan still reaches the original reader and error path.

### Cost and reach of the grant

[grant.rs](grant.rs) records the true starts in a separate ordinary
decode during build. Each entry has four LE32 fields (CRC, raw size,
primary, count) followed by LE32 raw offsets. Total 233×16 + 12,026×4 =
51,832 B. All four identical copies share that same file. The loader
builds a BTreeMap with boxed arrays before the resident-input interval.
Both conditional arms pay actual key lookup, position reads, letter and
count reads from their own spelling, corrections, fills and CRC. No bytes
of output or precomputed checksum are substituted. The header key is
safe here solely because the exact compressed input is pinned and repeated
keys have identical starts. Never apply this oracle to other streams.
Neither stock, base nor earn loads this index in the decoder. Setup and
the wrapper's digest checks are outside child timing.

## Frozen physical comparison

Use candidate `a5076863c64228c7716e3cdb619c1512d7751ac8`, baseline
`86e362be6c03e2755550e0acd2a2b4d5ae0e87af`, both src tree
`9747fed2cff1fe6110ac5ec6b416f1c0be1de68d`. Cold staging in the first
discarded warmup, manifest checked before each child. The wrapper and
corpus are SHA-pinned in the plan. Generated starts digest
`c2b9a0ea6ae4e69eaae406a9f8d622d4143c5b9fec1327f6d9c8407aa130c5ad`.
Wikidata ×4 SHA-256
`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`
is constructed from the pinned file in each process before reader creation.
Use the unpinned i9-10900K, 10 requested threads, actual public pool dispatch
required (9 workers, 36 slots), no private worker override.

Every child requires 838,800,784 output bytes. All loans go through the
standard ab streaming hash (`0bb184f44d120804`). Primary elapsed clock
is `api_s` from resident input through construction, full consumption, EOF
and reader destruction. Also report child wall including file loading, ×4
preparation and any grant deserialisation, CPU and peak RSS. A disposable
VM rehearsal forced three workers and matched every arm's length and
hash. No VM timing enters this decision.

Two cooperative batches of ten globally rotated/reversed rounds, one
discarded round per batch, 30 s settlement per batch, normal 2 s ab
settling, 100 ms prespin. Stop at 600 s per batch, 1,200 s overall. No
outlier filtering. Invalid hash, dispatch, failed child, changed pins or
machine regime, incomplete grid, accounting or timing violations void the
comparison. Never score partial evidence.

Use paired geometric mean ratios and pointwise 95% t intervals on log
ratios across twenty rounds via bench/coop_decoder.py. No familywise
claim. An improvement here means ratio ≤0.98 and upper endpoint <1. A
lower endpoint >0.98 excludes the chosen 2% development target. These
are research choices. Print all ratios, including base/stock for
instrumentation, earn/local for discovery and
(earn/base)/(local/whole) for multiplicative interaction. No additive
time attribution. Apply these cases in order.

1. If earn improves against both base and stock, preserve for transfer.
   A credible child-wall regression against either (lower endpoint >1)
   gives WALL-CONFLICT. Otherwise a median paired earn/stock peak RSS
   ratio >1.10 gives MEMORY-CONFLICT. Investigate those costs before any
   transfer. Otherwise DEVELOP-PAID warrants a separate guarded candidate.
2. If local improves against both whole and base and earn/base excludes
   2%, PLACEMENT-WITH-HINTS directs the next effort to earning the grant.
3. If earn/base and local/whole both exclude 2%, RETIRE-PLACEMENT for
   this grouping and architecture.
4. Otherwise UNRESOLVED. Preserve smaller effects and uncertainty. No
   unchanged rerun. No verdict authorises production adoption.

## Reproduce and recover

From the pin with the corpus at `corpora/wikidata.bz2`, use a fresh
target subdirectory. The sample command uses the local machine for the
correctness check. Only a reviewed and green pin on the workstation can
supply physical evidence.

```sh
p=research/composition-probes/osf-page-settlement
python3 "$p/stage.py" target/check-pages probe
(
  cd target/check-pages
  cargo test --release --locked --lib
  cargo run --release --locked --example grant -- ../../corpora/wikidata.bz2 starts
  sha256sum starts
)
python3 -B "$p/test_score.py"
python3 -B "$p/score.py" --carry "$(git rev-parse HEAD)"
```

The corpus check compares every byte with libbzip2 on ×1, verifies the
per-loan fold (×4 gives 2207528678264994632), compares the base and earned
error and output prefixes for damaged block CRC, stream CRC and truncation.
The unit overlay exercises every binary string through length 13 at
every split and bytewise, growth around the threshold, a live tape
collision, the large-growth bound and an actual short marked cycle.
VM rustc 1.90, 253 passed, six ignored under taskset -c 0-3. The
workstation uses the repository toolchain.

Only after review, exact CI and ownership use the completion row and
`ready/bench-osf-page-settlement-i9` under the cooperative lifecycle.
Check release priority. On the evidence branch read receipts for the
exact ready SHA, verify start, roles, final completeness and successful
end, archive commit/path and SHA-256. Extract in a fresh directory and
run `python3 -B "$p/score.py" BUNDLE READY_SHA` from the pin. Record
the scored decision even if adverse. See bench/cooperative/LIFECYCLE.md.
